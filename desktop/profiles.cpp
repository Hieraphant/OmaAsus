#include "profiles.h"

#include <QDir>
#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QJSValue>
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
        if (!okT || !okD || t != p[0].toDouble() || d != p[1].toDouble()
            || t <= lastT || t > 100 || d < lastDuty || d > 100)
            return false;
        lastT = t;
        lastDuty = d;
    }
    return true;
}

bool validSaved(const QVariantMap &saved)
{
    for (const auto &[group, fields] : saved.asKeyValueRange()) {
        if (!keys.contains(group) || fields.metaType().id() != QMetaType::QVariantMap)
            return false;
        const auto values = fields.toMap();
        for (const auto &[key, value] : values.asKeyValueRange()) {
            if (!keys[group].contains(key) || (key == "curve" ? !validCurve(value)
                : !value.canConvert<QString>() || value.toString().size() > 64))
                return false;
        }
    }
    return true;
}

void setGroup(QVariantMap &map, const QString &key, const QVariantMap &values)
{
    if (values.isEmpty()) map.remove(key);
    else map[key] = values;
}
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
    auto obj = QJsonDocument::fromJson(file.readAll()).object();
    auto profiles = obj["profiles"].toArray();
    int fallback = obj["default"].toInt(-1);
    if (obj["version"].toInt() != 1 || profiles.size() < 3 || fallback < 0 || fallback >= profiles.size())
        return;
    QList<Entry> items;
    QStringList seen;
    for (const auto &value : profiles) {
        const auto record = value.toObject();
        const auto name = record["name"].toString().trimmed();
        const auto values = record["saved"].toObject().toVariantMap();
        if (name.isEmpty() || name.size() > 40 || name.contains('/') || name.contains('&')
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
    if (index >= 0 && index < m_items.size() && index != m_active) {
        m_active = m_selected = index;
        message("Active locally. No hardware changes.");
    }
}

void Profiles::edit(const QString &group, const QString &key, const QVariant &value)
{
    if (!keys.value(group).contains(key))
        return;
    auto &drafts = m_items[m_active].drafts;
    auto fields = drafts.value(group).toMap();
    const auto v = value.metaType() == QMetaType::fromType<QJSValue>()
        ? value.value<QJSValue>().toVariant() : value;
    if (!v.isValid() || v.isNull() || (v.metaType().id() == QMetaType::QString && v.toString().isEmpty()))
        fields.remove(key);
    else
        fields[key] = v;
    setGroup(drafts, group, fields);
    message({});
}

void Profiles::reset(const QString &group, bool loadSaved)
{
    auto &item = m_items[m_active];
    setGroup(item.drafts, group, loadSaved ? item.saved.value(group).toMap() : QVariantMap{});
    message(loadSaved ? "Saved requests loaded." : "Draft cleared.");
}

bool Profiles::save(const QString &group, bool modeOnly)
{
    if (!keys.contains(group) || (modeOnly && group != "0000:03:00.0"))
        return false;
    auto items = m_items;
    auto &item = items[m_active];
    auto values = item.drafts.value(group).toMap();
    if (modeOnly) {
        // A missing or invalid cap range must not lock the mode request or
        // discard a previously saved cap. Keep the unsaved draft as well.
        const auto previous = item.saved.value(group).toMap();
        values.remove("cap");
        if (previous.contains("cap"))
            values.insert("cap", previous.value("cap"));
    }
    if (group == "cpu") {
        auto previous = item.saved.value(group).toMap();
        // An explicit switch to performance must not resurrect a saved EPP.
        if (values.value("governor") == "performance")
            previous.remove("epp");
        previous.insert(values);
        values = previous;
    }
    setGroup(item.saved, group, values);
    item.undoable = false;
    return commit(items, m_selected, m_active, m_default,
                  modeOnly ? "Saved RX mode only. Cap unchanged." : "Saved to " + item.name + " locally.");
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
    return commit(m_items, m_selected, m_active, m_selected,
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
    return commit(items, active, active, fallback, "Profile deleted.");
}

bool Profiles::clear(const QString &group, const QString &key)
{
    auto items = m_items;
    auto &item = items[m_selected];
    if (item.saved.isEmpty())
        return false;
    item.backup = item.saved;
    item.undoable = true;
    if (group.isEmpty() && key.isEmpty())
        item.saved.clear();
    else {
        auto values = item.saved.value(group).toMap();
        if (!values.remove(key))
            return false;
        if (key == "curve" && group.startsWith("fan."))
            values.remove("mode");
        setGroup(item.saved, group, values);
    }
    return commit(items, m_selected, m_active, m_default, "Saved values cleared. Drafts preserved.");
}

bool Profiles::undo()
{
    if (!canUndo())
        return false;
    auto items = m_items;
    auto &item = items[m_selected];
    item.saved = item.backup;
    item.undoable = false;
    return commit(items, m_selected, m_active, m_default, "Saved values restored.");
}
