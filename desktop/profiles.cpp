#include "profiles.h"

#include <QDir>
#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QJSValue>
#include <QRegularExpression>
#include <QSaveFile>

namespace {
const QMap<QString, QStringList> keys{
    {"cpu", {"governor", "epp", "boost", "smt", "min", "max"}},
    {"power", {"stapm", "fast", "slow", "apu", "stt_min", "stapm_time", "slow_time", "core",
               "skin_apu", "skin_dgpu", "tdc_vdd", "tdc_soc", "edc_vdd", "edc_soc", "prochot", "behavior"}},
    {"0000:78:00.0", {"mode"}}, {"0000:03:00.0", {"mode", "cap"}},
    {"keyboard", {"brightness", "effect", "speed"}},
    {"fan.cpu", {"mode", "curve"}}, {"fan.gpu", {"mode", "curve"}}
};

bool isFan(const QString &group)
{
    return group == "fan.cpu" || group == "fan.gpu";
}

QString validatePower(const QString &key, const QString &request, quint32 *encoded = nullptr, int *scale = nullptr)
{
    if (request.isEmpty())
        return {};
    static const QStringList scaled{"stapm", "fast", "slow", "apu", "stt_min",
                                    "tdc_vdd", "tdc_soc", "edc_vdd", "edc_soc"};
    const bool milli = scaled.contains(key);
    static const QRegularExpression number(R"(^([0-9]*)(?:\.([0-9]*))?\z)");
    const auto match = number.match(request);
    if (!match.hasMatch() || request == ".")
        return "Use a nonnegative number.";
    auto fraction = match.captured(2);
    while (fraction.endsWith('0'))
        fraction.chop(1);
    if (fraction.size() > (milli ? 3 : 0))
        return milli ? "Use up to 3 decimals." : "Whole number required.";
    // Check the exact decimal representation, without rounding through a double.
    bool ok = false;
    const auto digits = match.captured(1) + (milli ? fraction.leftJustified(3, '0') : QString());
    const auto raw = digits.isEmpty() ? 0 : digits.toULongLong(&ok);
    if ((!digits.isEmpty() && !ok) || raw >= 4294967295ULL)
        return "Exceeds command range.";
    if (encoded)
        *encoded = quint32(raw);
    if (scale)
        *scale = milli ? 1000 : 1;
    return {};
}

bool integer(const QVariant &value, int low, int high)
{
    if (value.metaType().id() == QMetaType::Bool)
        return false;
    static const QRegularExpression digits(R"(^[0-9]+\z)");
    bool ok = false;
    int n = value.toString().toInt(&ok);
    return ok && n >= low && n <= high && digits.match(value.toString()).hasMatch();
}

bool validCurve(const QVariant &value)
{
    const auto points = value.toList();
    if (points.size() != 8)
        return false;
    int lastT = -1, lastDuty = 0;
    for (const auto &point : points) {
        const auto p = point.toList();
        if (p.size() != 2)
            return false;
        bool okT, okD;
        const int t = p[0].toInt(&okT), d = p[1].toInt(&okD);
        if (!okT || !okD || !integer(p[0], 0, 100) || !integer(p[1], 0, 100)
            || t <= lastT || t > 100 || d < lastDuty || d > 100)
            return false;
        lastT = t;
        lastDuty = d;
    }
    return true;
}

bool validValue(const QString &group, const QString &key, const QVariant &value)
{
    const auto s = value.toString();
    if (isFan(group))
        return key == "curve" ? validCurve(value) : s == "Auto (2)" || s == "Custom (1)";
    if (s.isEmpty() || s.size() > 64)
        return false;
    if (group == "power")
        return key == "behavior" ? s == "Power saving" || s == "Max performance"
                                 : validatePower(key, s).isEmpty();
    if (group == "cpu") {
        if (key == "governor")
            return s == "performance" || s == "powersave";
        if (key == "epp")
            return QStringList{"default", "performance", "balance_performance", "balance_power", "power"}.contains(s)
                || integer(value, 0, 255);
        return key == "boost" || key == "smt" ? integer(value, 0, 1) : integer(value, 1, INT_MAX);
    }
    if (group == "keyboard")
        return key == "effect" ? integer(value, 0, 1) || s == "10"
                               : integer(value, 0, key == "speed" ? 2 : 3);
    if (key == "cap")
        return integer(value, 0, INT_MAX);
    return QStringList{"auto", "low", "high", "profile_standard", "profile_min_sclk",
                       "profile_min_mclk", "profile_peak"}.contains(s);
}

bool validSaved(const QVariantMap &saved)
{
    for (const auto &[group, fields] : saved.asKeyValueRange()) {
        if (!keys.contains(group) || fields.metaType().id() != QMetaType::QVariantMap)
            return false;
        const auto values = fields.toMap();
        for (const auto &[key, value] : values.asKeyValueRange()) {
            if (!keys[group].contains(key) || !validValue(group, key, value))
                return false;
        }
        if (isFan(group) && (!values.contains("mode")
            || (values["mode"] == "Custom (1)" && !values.contains("curve"))))
            return false;
        if (group == "cpu" && values.contains("min") && values.contains("max")
            && values["min"].toInt() > values["max"].toInt())
            return false;
    }
    return true;
}

void setGroup(QVariantMap &map, const QString &key, const QVariantMap &values)
{
    if (values.isEmpty()) map.remove(key);
    else map[key] = values;
}
}

bool Profiles::powerCommand(const QString &key, const QString &text, quint32 &raw, int &scale)
{
    return keys["power"].contains(key) && key != "behavior" && !text.isEmpty()
        && validatePower(key, text, &raw, &scale).isEmpty();
}

bool Profiles::validRequest(const QString &group, const QString &key, const QVariant &value)
{
    return keys.value(group).contains(key) && validValue(group, key, value);
}

QVariantMap Profiles::cpuSave() const
{
    const auto &item = m_items[m_active];
    return item.limitCpuSave ? item.applied : item.pending.value("cpu").toMap();
}

void Profiles::appliedCpu(const QVariantMap &requested, const QVariantMap &accepted)
{
    auto &item = m_items[m_active];
    if (requested != item.pending.value("cpu").toMap())
        return; // The user already edited the pending subset.
    item.applied = accepted;
    item.limitCpuSave = true;
    emit changed();
}

QString Profiles::powerError(const QString &key, const QString &request) const
{
    return validatePower(key, request);
}

Profiles::Profiles(QString path, QObject *parent) : QObject(parent), m_path(std::move(path))
{
    if (m_path.isEmpty())
        return;
    QFile file(m_path);
    if (!file.exists())
        return;
    m_invalid = true;
    m_notice = "Profile file unreadable or incompatible. Saving disabled to preserve it.";
    if (!file.open(QIODevice::ReadOnly) || file.size() > 1024 * 1024)
        return;
    const auto obj = QJsonDocument::fromJson(file.readAll()).object();
    auto profiles = obj["profiles"].toArray();
    int fallback = obj["default"].toInt(-1);
    if (obj.size() != 3 || obj["version"].toInt() != 1 || profiles.size() < 3 || fallback < 0 || fallback >= profiles.size())
        return;
    QList<Entry> items;
    QStringList seen;
    for (const auto &value : profiles) {
        const auto record = value.toObject();
        const auto name = record["name"].toString().trimmed();
        const auto values = record["saved"].toObject().toVariantMap();
        if (record.size() != 2 || name.isEmpty() || name.size() > 40 || name.contains('/') || name.contains('&')
            || seen.contains(name, Qt::CaseInsensitive)
            || (items.size() < 3 && name != m_items[items.size()].name)
            || !record["saved"].isObject() || !validSaved(values))
            return;
        items.append({name, values, values});
        seen.append(name);
    }
    m_items = std::move(items);
    m_default = m_selected = m_active = fallback;
    m_invalid = false;
    m_notice.clear();
}

QStringList Profiles::names() const
{
    QStringList result;
    for (const auto &item : m_items)
        result << item.name;
    return result;
}

bool Profiles::message(const QString &text)
{
    m_notice = text;
    emit changed();
    return false;
}

bool Profiles::commit(const QList<Entry> &items, int selected, int active, int fallback, const QString &text)
{
    if (m_invalid)
        return message("Profile file unreadable. Original file preserved.");
    QJsonArray profiles;
    for (const auto &item : items) {
        if (!validSaved(item.saved))
            return message("Invalid profile data. Check the draft.");
        profiles.append(QJsonObject{{"name", item.name}, {"saved", QJsonObject::fromVariantMap(item.saved)}});
    }
    const auto data = QJsonDocument(QJsonObject{{"version", 1}, {"default", fallback},
                                                {"profiles", profiles}}).toJson();
    if (!m_path.isEmpty()) {
        QSaveFile file(m_path);
        if (data.size() > 1024 * 1024 || !QDir().mkpath(QFileInfo(m_path).absolutePath())
            || !file.open(QIODevice::WriteOnly) || file.write(data) != data.size() || !file.commit())
            return message("Could not save local profiles. Previous values preserved.");
    }
    const auto oldNames = names();
    m_items = items;
    m_default = fallback;
    m_selected = selected;
    m_active = active;
    m_notice = text;
    if (names() != oldNames)
        emit namesChanged();
    emit changed();
    return true;
}

void Profiles::select(int index)
{
    if (index >= 0 && index < m_items.size() && index != m_selected) {
        m_selected = index;
        message({});
    }
}

void Profiles::activate(int index)
{
    if (index < 0 || index >= m_items.size())
        return;
    m_active = m_selected = index;
    message("Active profile · " + m_items[index].name);
    emit activated();
}

void Profiles::edit(const QString &group, const QString &key, const QVariant &value)
{
    if (!keys.value(group).contains(key) || isFan(group))
        return;
    auto &item = m_items[m_active];
    if (group == "cpu")
        item.limitCpuSave = false;
    auto fields = item.drafts.value(group).toMap();
    auto edits = item.pending.value(group).toMap();
    const auto v = value.metaType() == QMetaType::fromType<QJSValue>()
        ? value.value<QJSValue>().toVariant() : value;
    if (!v.isValid() || v.isNull() || (v.metaType().id() == QMetaType::QString && v.toString().isEmpty())) {
        fields.remove(key);
        edits.remove(key);
    } else {
        fields[key] = v;
        if (item.saved.value(group).toMap().value(key) == v)
            edits.remove(key);
        else
            edits[key] = v;
    }
    setGroup(item.drafts, group, fields);
    setGroup(item.pending, group, edits);
    message({});
}

void Profiles::reset(const QString &group, bool loadSaved)
{
    if (isFan(group))
        return;
    auto &item = m_items[m_active];
    if (group == "cpu")
        item.limitCpuSave = false;
    setGroup(item.drafts, group, loadSaved ? item.saved.value(group).toMap() : QVariantMap{});
    item.pending.remove(group);
    message(loadSaved ? "Saved requests loaded." : "Draft cleared.");
}

bool Profiles::save(const QString &group, bool modeOnly, bool allowEpp, bool allowMode)
{
    if (!keys.contains(group) || isFan(group) || (modeOnly && group != "0000:03:00.0"))
        return false;
    auto items = m_items;
    auto &item = items[m_active];
    auto edits = item.pending.value(group).toMap();
    auto changes = group == "cpu" ? cpuSave() : edits;
    auto previous = item.saved.value(group).toMap();
    if (modeOnly)
        changes.remove("cap");
    if (!allowMode)
        changes.remove("mode");
    if (group == "cpu" && (!allowEpp || changes.value("governor", previous.value("governor")) == "performance"))
        changes.remove("epp");
    if (changes.isEmpty())
        return message("No edits to save.");
    // Clear is the only removal operation. Keep deferred EPP and invalid cap
    // edits pending, distinct from the last successfully saved values.
    previous.insert(changes);
    if (group == "cpu")
        item.limitCpuSave = false;
    for (const auto &key : changes.keys())
        edits.remove(key);
    setGroup(item.pending, group, edits);
    setGroup(item.saved, group, previous);
    item.undoable = false;
    return commit(items, m_selected, m_active, m_default,
                  modeOnly ? "Saved RX mode only. Cap unchanged." : "Saved to " + item.name + " locally.");
}

bool Profiles::selectFanMode(const QString &group, bool custom, const QVariantList &readback)
{
    if (!isFan(group))
        return false;
    auto items = m_items;
    auto &item = items[m_active];
    auto fan = item.drafts.value(group).toMap();
    // A saved Auto mode keeps a dormant custom curve, also across a restart.
    // Never turn a firmware readback into an Auto curve.
    if (custom && !fan.contains("curve") && validCurve(readback))
        fan["curve"] = readback;
    fan["mode"] = custom ? "Custom (1)" : "Auto (2)";
    item.drafts[group] = fan;
    item.previous.remove(group);
    if (custom && !fan.contains("curve")) {
        m_items[m_active] = item;
        message("Select a preset to save a complete custom curve.");
        return true;
    }
    item.saved[group] = fan;
    item.undoable = false;
    if (!commit(items, m_selected, m_active, m_default, "Fan setting saved locally."))
        return false;
    emit fanSaved(group);
    return true;
}

bool Profiles::setCurve(const QString &group, const QVariantList &points, bool undo)
{
    if (!isFan(group))
        return false;
    auto items = m_items;
    auto &item = items[m_active];
    auto fan = item.drafts.value(group).toMap();
    const auto next = undo ? item.previous.value(group).toList() : points;
    if (fan.value("mode") != "Custom (1)" || !validCurve(next))
        return false;
    const auto current = fan.value("curve");
    if (undo)
        item.previous.remove(group);
    else if (validCurve(current) && current.toList() != next)
        item.previous[group] = current;
    fan["curve"] = next;
    item.saved[group] = item.drafts[group] = fan;
    item.undoable = false;
    if (!commit(items, m_selected, m_active, m_default, "Fan setting saved locally."))
        return false;
    emit fanSaved(group);
    return true;
}

bool Profiles::validName(const QString &name, int skip)
{
    if (name.isEmpty() || name.size() > 40 || name.contains('&') || name.contains('/'))
        return message("Use 1–40 characters without / or &.");
    for (int i = 0; i < m_items.size(); ++i)
        if (i != skip && !m_items[i].name.compare(name, Qt::CaseInsensitive))
            return message("Choose a unique profile name.");
    return true;
}

bool Profiles::create(const QString &input, bool duplicate)
{
    const auto name = input.trimmed();
    if (!validName(name))
        return false;
    auto items = m_items;
    const auto values = duplicate ? saved() : QVariantMap{};
    items.append({name, values, values});
    return commit(items, items.size() - 1, m_active, m_default, "Profile created.");
}

bool Profiles::rename(const QString &input)
{
    const auto name = input.trimmed();
    if (m_selected < 3 || !validName(name, m_selected))
        return false;
    auto items = m_items;
    items[m_selected].name = name;
    return commit(items, m_selected, m_active, m_default, "Profile renamed.");
}

bool Profiles::makeDefault()
{
    return setDefault(m_selected);
}

bool Profiles::setDefault(int index)
{
    if (index < 0 || index >= m_items.size())
        return false;
    return commit(m_items, m_selected, m_active, index,
                  m_path.isEmpty() ? "Default set for this session." : "Default set for the next start.");
}

bool Profiles::erase()
{
    if (m_selected < 3 || m_items.size() <= 1)
        return false;
    auto items = m_items;
    items.removeAt(m_selected);
    auto adjust = [&](int i) { return i > m_selected ? i - 1 : i; };
    const int fallback = m_default == m_selected ? 1 : adjust(m_default);
    const int active = m_active == m_selected ? fallback : adjust(m_active);
    const int index = m_selected;
    if (!commit(items, active, active, fallback, "Profile deleted."))
        return false;
    emit removed(index);
    return true;
}

bool Profiles::clear(const QString &group, const QString &key, bool forActive)
{
    auto items = m_items;
    auto &item = items[forActive ? m_active : m_selected];
    if (item.saved.isEmpty())
        return false;
    item.backup = item.saved;
    item.undoable = true;
    item.restoreGroup = group;
    if (group.isEmpty() && key.isEmpty()) {
        item.saved.clear();
        item.previous.clear();
    } else {
        auto values = item.saved.value(group).toMap();
        if (!values.remove(key))
            return false;
        if (isFan(group)) {
            values.clear();
            item.previous.remove(group);
        }
        setGroup(item.saved, group, values);
    }
    return commit(items, m_selected, m_active, m_default, "Saved values cleared. Drafts preserved.");
}

bool Profiles::undo(bool forActive)
{
    auto items = m_items;
    auto &item = items[forActive ? m_active : m_selected];
    if (!item.undoable)
        return false;
    item.saved = item.backup;
    item.undoable = false;
    return commit(items, m_selected, m_active, m_default, "Saved values restored.");
}
