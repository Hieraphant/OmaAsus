#pragma once

#include <QObject>
#include <QVariantMap>

// One book for the whole session. Persist only explicit saves, never live
// readings, pending edits, app activation or requests for manual OS mode.
class Profiles final : public QObject {
    Q_OBJECT
    Q_PROPERTY(QStringList names READ names NOTIFY namesChanged)
    Q_PROPERTY(int active READ active NOTIFY changed)
    Q_PROPERTY(int selected READ selected WRITE select NOTIFY changed)
    Q_PROPERTY(int fallback READ fallback NOTIFY changed)
    Q_PROPERTY(QVariantMap drafts READ drafts NOTIFY changed)
    Q_PROPERTY(QVariantMap cpuSave READ cpuSave NOTIFY changed)
    Q_PROPERTY(QVariantMap pending READ pending NOTIFY changed)
    Q_PROPERTY(QVariantMap curveUndo READ curveUndo NOTIFY changed)
    Q_PROPERTY(QString restoreGroup READ restoreGroup NOTIFY changed)
    Q_PROPERTY(bool canRestoreActive READ canRestoreActive NOTIFY changed)
    Q_PROPERTY(QVariantMap saved READ saved NOTIFY changed)
    Q_PROPERTY(QVariantMap current READ current NOTIFY changed)
    Q_PROPERTY(bool canUndo READ canUndo NOTIFY changed)
    Q_PROPERTY(QString notice READ notice NOTIFY changed)
    Q_PROPERTY(QString path READ path CONSTANT)
public:
    explicit Profiles(QString path, QObject *parent = nullptr);
    QStringList names() const;
    int active() const { return m_active; }
    int selected() const { return m_selected; }
    int fallback() const { return m_default; }
    QVariantMap drafts() const { return m_items[m_active].drafts; }
    QVariantMap cpuSave() const;
    void appliedCpu(const QVariantMap &requested, const QVariantMap &accepted);
    static bool validRequest(const QString &group, const QString &key, const QVariant &value);
    static bool powerCommand(const QString &key, const QString &text, quint32 &raw, int &scale);
    QVariantMap pending() const { return m_items[m_active].pending; }
    QVariantMap curveUndo() const { return m_items[m_active].previous; }
    QString restoreGroup() const { return m_items[m_active].restoreGroup; }
    bool canRestoreActive() const { return m_items[m_active].undoable; }
    QVariantMap saved() const { return m_items[m_selected].saved; }
    QVariantMap current() const { return m_items[m_active].saved; }
    bool canUndo() const { return m_items[m_selected].undoable; }
    QString notice() const { return m_notice; }
    QString path() const { return m_path; }
    void select(int index);
    Q_INVOKABLE void activate(int index);
    Q_INVOKABLE void edit(const QString &group, const QString &key, const QVariant &value);
    Q_INVOKABLE void reset(const QString &group, bool loadSaved);
    Q_INVOKABLE bool save(const QString &group, bool modeOnly = false, bool allowEpp = true, bool allowMode = true);
    Q_INVOKABLE bool selectFanMode(const QString &group, bool custom, const QVariantList &readback);
    Q_INVOKABLE bool setCurve(const QString &group, const QVariantList &points, bool undo = false);
    Q_INVOKABLE QString powerError(const QString &key, const QString &request) const;
    Q_INVOKABLE bool create(const QString &name, bool duplicate);
    Q_INVOKABLE bool rename(const QString &name);
    Q_INVOKABLE bool erase();
    Q_INVOKABLE bool makeDefault();
    Q_INVOKABLE bool setDefault(int index);
    Q_INVOKABLE bool clear(const QString &group, const QString &key, bool forActive = false);
    Q_INVOKABLE bool undo(bool forActive = false);

signals:
    void namesChanged();
    void activated();
    void fanSaved(const QString &group);
    void removed(int index);
    void changed();

private:
    struct Entry {
        QString name;
        QVariantMap saved, drafts, backup;
        // Only new edits can be saved. Loaded or retained drafts are display state.
        QVariantMap pending, previous;
        QString restoreGroup;
        QVariantMap applied;
        bool limitCpuSave = false;
        bool undoable = false;
    };
    bool validName(const QString &name, int skip = -1);
    bool commit(const QList<Entry> &items, int selected, int active, int fallback, const QString &message);
    bool message(const QString &text);
    QString m_path, m_notice;
    bool m_invalid = false;
    QList<Entry> m_items{{"Power saver"}, {"Balanced"}, {"Performance"}};
    int m_active = 1, m_selected = 1, m_default = 1;
};
