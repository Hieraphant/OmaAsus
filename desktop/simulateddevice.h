#pragma once

#include <QVariantMap>
#include "telemetry.h"

struct Request {
    QString group, key;
    QVariant value;
    QString name() const;
};

struct Outcome {
    enum Status { Verified, Skipped, Failed, Mismatch, Unverified, Pending };
    Status status;
    QString reason;
    bool mayRetry = true;
    bool retryable() const { return mayRetry && (status == Failed || status == Skipped || status == Mismatch); }
};

// Project the shared simulator's readback and inject fault scenarios.
// There is no command runner, filesystem writer or privilege path in Qt.
class SimulatedDevice {
public:
    enum Fault { Normal, Offline, Suspended, Missing, WrongSensor, LowerCap, StalePolicy,
                 Partial, FanFailure, BadPair, UnknownEffect, MissingLimit, StaleApu, ChangedPair,
                 GpuFanFailure, FirmwareFailure, CapMismatch, PartialBoost, RyzenFailure };
    explicit SimulatedDevice(FeedHandle *source) : source(source) {}
    QStringList scenarios() const;
    void setFault(int n) { fault = Fault(n); }
    int scenario() const { return fault; }
    void observe(const QVariantMap &snapshot) { raw = snapshot; }
    QVariantMap view() const;
    QVariant read(const QString &key) const;
    QList<Outcome> execute(const QList<Request> &requests, Operation kind);
    bool restartPending() const { return pending; }
    int commands() const { return writes; }

private:
    QVariantMap raw, registers;
    Fault fault = Normal;
    FeedHandle *source;
    bool pending = false;
    int writes = 0;
    QVariantMap field(const QString &id) const;
};
