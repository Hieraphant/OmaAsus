#include "execution.h"
#include "profiles.h"

#include <QSettings>
#include <QTimer>
#include <algorithm>
#include <utility>

Execution::Execution(Profiles *book, FeedHandle *simulator, const QString &directory)
    : book(book), simulation(simulator != nullptr),
      options(!simulation || directory.isEmpty() ? QString() : directory + "/simulation.ini"),
      device(simulator)
{
    if (!simulation)
        return;
    if (!options.isEmpty()) {
        QSettings settings(options, QSettings::IniFormat);
        atStart = settings.value("startup", false).toBool();
        onEvent = settings.value("automatic", false).toBool();
    }
    connect(book, &Profiles::activated, this, [this] { profile("Activate"); });
    connect(book, &Profiles::fanSaved, this, [this](const QString &group) {
        enqueue({group, plan({{group, this->book->current().value(group)}}), true});
    });
    connect(book, &Profiles::changed, this, &Execution::changed);
    connect(book, &Profiles::removed, this, [this](int) {
        // A deleted profile index must never address its successor.
        queue.clear();
        last = {};
        emit changed();
    });
}

QVariantMap Execution::observe(const QVariantMap &snapshot)
{
    if (!simulation)
        return snapshot;
    device.observe(snapshot);
    if (!started && snapshot.contains("cpu.tctl")) {
        started = true;
        if (atStart)
            profile("Startup");
    }
    return device.view();
}

void Execution::setScenario(int index)
{
    if (!simulation || index < 0 || index >= scenarios().size())
        return;
    device.setFault(index);
    emit deviceChanged();
    emit changed();
}

void Execution::saveOptions()
{
    if (!options.isEmpty()) {
        QSettings settings(options, QSettings::IniFormat);
        settings.setValue("startup", atStart);
        settings.setValue("automatic", onEvent);
        settings.sync();
        if (settings.status() != QSettings::NoError) {
            atStart = onEvent = false;
            last = {"Automation preferences could not be saved"};
        }
    }
    emit changed();
}

void Execution::setStartup(bool value)
{
    if (simulation) {
        atStart = value;
        saveOptions();
    }
}

void Execution::setAutomatic(bool value)
{
    if (simulation) {
        onEvent = value;
        saveOptions();
    }
}

void Execution::eventTrigger(bool charger)
{
    if (simulation && onEvent)
        profile(charger ? "Charger" : "Resume");
}

QList<Request> Execution::plan(const QVariantMap &groups) const
{
    QList<Request> result;
    for (const auto &[group, fields] : groups.asKeyValueRange()) {
        auto values = fields.toMap();
        if (values.isEmpty())
            continue;
        if (group.startsWith("fan.")) {
            result.append({group, "table", values});
            continue;
        }
        if (group == "keyboard") {
            if (values.contains("brightness"))
                result.append({group, "brightness", values.take("brightness")});
            if (!values.isEmpty())
                result.append({group, "animation", values});
            continue;
        }
        // The shared executor owns ordering and all fan dependencies.
        // Display the write-only behavior before the individual limits.
        if (group == "power" && values.contains("behavior"))
            result.append({group, "behavior", values.take("behavior")});
        for (const auto &[key, value] : values.asKeyValueRange())
            result.append({group, key, value});
    }
    return result;
}

void Execution::profile(const QString &reason)
{
    enqueue({reason + " · " + book->names().at(book->active()), plan(book->current()), true});
}

void Execution::apply(const QString &group)
{
    if (!QStringList{"cpu", "power", "0000:03:00.0", "0000:78:00.0"}.contains(group))
        return;
    const auto fields = (group == "cpu" ? book->pending() : book->drafts()).value(group).toMap();
    if (group == "power")
        for (auto i = fields.cbegin(); i != fields.cend(); ++i)
            if (!Profiles::validRequest(group, i.key(), i.value()))
                return;
    Batch batch{"Apply", plan({{group, fields}})};
    if (group == "cpu")
        batch.cpuEdits = fields;
    enqueue(batch);
}

void Execution::light(const QString &key, int value)
{
    if (!Profiles::validRequest("keyboard", key, value))
        return;
    book->edit("keyboard", key, value);
    auto fields = book->drafts().value("keyboard").toMap();
    if (key == "brightness")
        fields = {{"brightness", value}};
    else
        fields.remove("brightness");
    enqueue({"Keyboard", plan({{"keyboard", fields}})});
}

void Execution::overdrive(int value)
{
    enqueue({"Overdrive", {{"platform", "panel_od", value}}});
}

void Execution::os(int mode)
{
    const QStringList modes{"Power saver", "Balanced", "Performance"};
    if (simulation && mode >= 0 && mode < modes.size()) {
        manualOS = device.execute({{"os", "mode", mode}}, Operation::PowerMode).first().reason;
        emit changed();
    }
}

void Execution::confirm(int start, int target)
{
    if (simulation && !restart() && !busy())
        enqueue({"GPU Mode", {{"firmware", "pair", QVariantList{start, target}}}});
}

void Execution::simulateRestart()
{
    if (simulation && restart() && !busy())
        enqueue({"Restart", {{"firmware", "restart", QVariantList{-1, -1}}}});
}

void Execution::enqueue(Batch batch)
{
    if (!simulation)
        return;
    batch.profile = book->active();
    queue.enqueue(batch);
    if (queue.size() == 1)
        schedule();
    emit changed();
}

void Execution::schedule()
{
    QTimer::singleShot(140, this, &Execution::finish);
}

void Execution::finish()
{
    if (queue.isEmpty())
        return;
    emit aboutToExecute();
    auto batch = queue.dequeue();
    if (batch.profile == book->active()) {
        const auto current = batch.saved ? plan(book->current()) : QList<Request>{};
        QList<Request> requests;
        for (const auto &r : std::as_const(batch.requests)) {
            if (batch.saved && std::none_of(current.cbegin(), current.cend(), [&](const auto &v) {
                    return r.group == v.group && r.key == v.key && r.value == v.value;
                }))
                continue; // Cleared or superseded while queued.
            requests.append(r);
        }
        // H009 derives authorization from origin. Only explicit edits and
        // their own Retry may retain the explicit native CPU action.
        const auto kind = !batch.saved ? Operation::Apply
            : batch.label == "Retry" ? Operation::Retry : Operation::Profile;
        const auto outcomes = device.execute(requests, kind);
        for (int i = 0; i < requests.size(); ++i)
            batch.completed.append({requests.at(i), outcomes.at(i)});
        last = batch;
        if (!batch.cpuEdits.isEmpty()) {
            QVariantMap accepted;
            for (const auto &entry : std::as_const(batch.completed))
                if (entry.outcome.status == Outcome::Verified)
                    accepted.insert(entry.request.key, entry.request.value);
            book->appliedCpu(batch.cpuEdits, accepted);
        }
        emit deviceChanged();
    }
    if (!queue.isEmpty())
        schedule();
    emit changed();
}

QList<Request> Execution::remaining() const
{
    QList<Request> remaining;
    if (last.profile != book->active() || busy())
        return remaining;
    const auto saved = last.saved ? plan(book->current()) : QList<Request>{};
    for (const auto &[r, outcome] : last.completed) {
        if (!outcome.retryable() || r.group == "firmware"
            || (r.group == "power" && (r.key == "behavior" || r.key == "prochot")))
            continue; // A firmware retry needs a new pair check and explicit confirmation.
        if (last.saved) {
            for (const auto &fresh : saved)
                if (fresh.group == r.group && fresh.key == r.key)
                    remaining.append(fresh);
        } else if (r.group == "platform") {
            remaining.append(r);
        } else if (r.group == "keyboard") {
            for (const auto &fresh : plan({{"keyboard", book->drafts().value("keyboard")}}))
                if (fresh.key == r.key && fresh.value == r.value)
                    remaining.append(r);
        } else {
            const auto fields = r.group == "cpu" ? book->pending() : book->drafts();
            if (fields.value(r.group).toMap().value(r.key) == r.value)
                remaining.append(r);
        }
    }
    return remaining;
}

bool Execution::retryable() const
{
    return !remaining().isEmpty();
}

void Execution::retry()
{
    const auto pending = remaining();
    if (pending.isEmpty())
        return;
    Batch batch{"Retry", pending, last.saved, last.profile, last.cpuEdits};
    for (const auto &entry : std::as_const(last.completed))
        if (!entry.outcome.retryable() || (entry.request.group == "power"
            && (entry.request.key == "behavior" || entry.request.key == "prochot")))
            batch.completed.append(entry);
    enqueue(batch);
}

QString Execution::summary() const
{
    if (!simulation)
        return "Read-only · execution disabled";
    if (busy())
        return queue.head().label + " · pending";
    if (last.label.isEmpty())
        return "Last apply · None";
    if (last.completed.isEmpty())
        return last.label + " · no requests";
    const QStringList names{"verified", "skipped", "failed", "mismatched", "unverified", "restart pending"};
    QStringList counts{last.label};
    for (int i = 0; i < names.size(); ++i) {
        int count = 0;
        for (const auto &entry : last.completed)
            count += entry.outcome.status == i;
        if (count)
            counts.append(QString::number(count) + " " + names[i]);
    }
    return counts.join(" · ");
}

QStringList Execution::details() const
{
    const QStringList names{"Verified", "Skipped", "Failed", "Mismatch", "Unverified", "Restart pending"};
    QStringList lines;
    for (const auto &[r, outcome] : last.completed)
        lines.append(names[outcome.status] + " · " + r.name() + " · " + outcome.reason);
    return lines;
}
