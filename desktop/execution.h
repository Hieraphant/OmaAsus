#pragma once

#include "simulateddevice.h"
#include <QObject>
#include <QQueue>

class Profiles;

class Execution final : public QObject {
    Q_OBJECT
    Q_PROPERTY(bool enabled READ enabled CONSTANT)
    Q_PROPERTY(bool busy READ busy NOTIFY changed)
    Q_PROPERTY(bool retryable READ retryable NOTIFY changed)
    Q_PROPERTY(bool restart READ restart NOTIFY changed)
    Q_PROPERTY(QString summary READ summary NOTIFY changed)
    Q_PROPERTY(QStringList details READ details NOTIFY changed)
    Q_PROPERTY(QStringList scenarios READ scenarios CONSTANT)
    Q_PROPERTY(int scenario READ scenario WRITE setScenario NOTIFY changed)
    Q_PROPERTY(bool startup READ startup WRITE setStartup NOTIFY changed)
    Q_PROPERTY(bool automatic READ automatic WRITE setAutomatic NOTIFY changed)
    Q_PROPERTY(QString osResult READ osResult NOTIFY changed)
public:
    Execution(Profiles *book, FeedHandle *simulator, const QString &directory = {});
    QVariantMap observe(const QVariantMap &snapshot);
    QVariantMap readings() const { return device.view(); }
    bool enabled() const { return simulation; }
    bool busy() const { return !queue.isEmpty(); }
    bool restart() const { return device.restartPending(); }
    bool retryable() const;
    QString summary() const;
    QStringList details() const;
    QStringList scenarios() const { return device.scenarios(); }
    int scenario() const { return device.scenario(); }
    bool startup() const { return atStart; }
    bool automatic() const { return onEvent; }
    QString osResult() const { return manualOS; }
    int commands() const { return device.commands(); }
    void setScenario(int index);
    void setStartup(bool value);
    void setAutomatic(bool value);
    void confirm(int start, int target);
    Q_INVOKABLE void simulateRestart();
    Q_INVOKABLE void eventTrigger(bool charger);
    Q_INVOKABLE void apply(const QString &group);
    Q_INVOKABLE void retry();
    Q_INVOKABLE void light(const QString &key, int value);
    Q_INVOKABLE void overdrive(int value);
    Q_INVOKABLE void os(int mode);
signals:
    void changed();
    void aboutToExecute();
    void deviceChanged();
private:
    struct Result { Request request; Outcome outcome; };
    struct Batch {
        QString label;
        QList<Request> requests;
        bool saved = false;
        int profile = -1;
        QVariantMap cpuEdits;
        QList<Result> completed;
    };
    void saveOptions();
    void profile(const QString &reason);
    QList<Request> plan(const QVariantMap &groups) const;
    void enqueue(Batch batch);
    void finish();
    void schedule();
    QList<Request> remaining() const;
    Profiles *book;
    const bool simulation;
    const QString options;
    bool atStart = false, onEvent = false, started = false;
    SimulatedDevice device;
    QQueue<Batch> queue;
    Batch last;
    QString manualOS;
};
