#pragma once

#include <QVariantMap>

struct Request {
    QString group, key;
    QVariant value;
    QString name() const;
};

struct Outcome {
    enum Status { Verified, Skipped, Failed, Mismatch, Unverified };
    Status status;
    QString reason;
    bool retryable() const { return status == Failed || status == Skipped || status == Mismatch; }
};

// An in-memory register bank. It has no file, bus or command execution interface.
// The H007 snapshot remains the authority for availability, identity and bounds.
class SimulatedDevice {
public:
    enum Fault { Normal, Offline, Suspended, Missing, WrongSensor, LowerCap, StalePolicy,
                 Partial, FanFailure, BadPair, UnknownEffect, MissingLimit, StaleApu, ChangedPair };
    static QStringList scenarios();
    void setFault(int n) { fault = Fault(n); }
    int scenario() const { return fault; }
    void observe(const QVariantMap &snapshot) { raw = snapshot; }
    QVariantMap view() const;
    QVariant read(const QString &key) const;
    Outcome execute(const Request &request);
    bool restartPending() const { return pendingMode >= 0; }
    Outcome transition(int start, int target, bool reboot = false);
    static int modeIndex(const QVariant &mode);
    int commands() const { return writes; }

private:
    QVariantMap raw, registers;
    Fault fault = Normal;
    int pendingMode = -1, destination = -1, firmware = -1, beforeRestart = -1, writes = 0;
    QVariantMap field(const QString &id) const;
    Outcome cpu(const QString &key, const QVariant &value);
    Outcome fan(const QString &group, const QVariantMap &options);
    Outcome commit(const QVariantMap &fields, const QString &description, bool mismatch = false);
};
