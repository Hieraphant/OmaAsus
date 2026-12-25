#include "simulateddevice.h"
#include "profiles.h"
#include "telemetry.h"
#include <cmath>

namespace {
const QString rx = "0000:03:00.0", integrated = "0000:78:00.0";
const QStringList modes{"Integrated", "Hybrid", "Ultimate"};
Outcome skip(const QString &reason) { return {Outcome::Skipped, reason}; }

bool usable(const QVariantMap &f)
{
    return !f.value("sleeping").toBool() && !f.value("stale").toBool()
        && f.value("error").toString().isEmpty() && f.contains("value");
}
}

QString Request::name() const
{
    return (group == rx ? "RX 7700S" : group == integrated ? "680M" : group) + " · " + key;
}

QStringList SimulatedDevice::scenarios()
{
    return {"Normal", "Helper offline", "RX suspended", "RX missing", "RX sensor is not PPT",
            "RX maximum 100 W", "Stale CPU policy", "Boost fails, slow PPT mismatch, RX asleep",
            "CPU curve rejected", "GPU pair mismatch", "Unknown effect", "Missing RX limit",
            "Stale fast PPT", "Firmware pair changed"};
}

QVariantMap SimulatedDevice::field(const QString &id) const
{
    auto f = raw.value(id).toMap();
    if (usable(f)) {
        auto value = registers.value(id);
        if (id == "system.helper")
            value = fault == Offline ? "Offline" : "Ready (simulated)";
        if (id == "system.ppd")
            value = "Ready (simulated)";
        if (id == "asus.gpu_mode" && fault == ChangedPair)
            value = "Integrated";
        if (value.isValid()) {
            f["value"] = value;
            f["source"] = "Simulation · " + f["source"].toString();
        }
    }
    auto unavailable = [&](const QString &reason, bool asleep = false) {
        f.remove("value");
        f.remove("peak");
        f["error"] = reason;
        f["sleeping"] = asleep;
    };
    if (id.startsWith("rx.")) {
        const bool disabled = read("asus.gpu_mode") == "Integrated";
        if (fault == Missing || disabled)
            unavailable(disabled ? "Disabled in Integrated mode" : "Device missing");
        else if (fault == Suspended || fault == Partial) {
            if (id == "rx.status")
                f["value"] = "suspended";
            else
                unavailable("Suspended", true);
        } else if (fault == WrongSensor) {
            if (id == "rx.power_label")
                f["value"] = "SoC";
            if (id == "rx.power" || id == "rx.cap_range")
                unavailable("PPT channel unverified");
        } else if (fault == LowerCap) {
            if (id == "rx.cap_max")
                f["value"] = 100;
            if (id == "rx.cap_range")
                f["value"] = "90–100 W";
        } else if (fault == MissingLimit && (id == "rx.cap_max" || id == "rx.cap_range"))
            unavailable("Maximum missing");
    }
    if (fault == UnknownEffect && id == "keyboard.effect" && !registers.contains(id))
        unavailable("Choose an effect");
    if ((fault == StalePolicy && id.startsWith("cpu.core.") && id.endsWith(".governor"))
        || (fault == StaleApu && id == "apu.fast.limit")) {
        f["stale"] = true;
        f["error"] = "Last refresh failed";
    }
    return f;
}

QVariantMap SimulatedDevice::view() const
{
    auto result = raw;
    for (const auto &key : {"system.helper", "system.ppd"})
        if (raw.contains(key))
            result[key] = field(key);
    for (auto it = registers.cbegin(); it != registers.cend(); ++it)
        if (raw.contains(it.key()))
            result[it.key()] = field(it.key());
    if (fault != Normal || read("asus.gpu_mode") == "Integrated")
        for (auto it = result.begin(); it != result.end(); ++it)
            if (it.key().startsWith("rx.") || it.key().endsWith(".governor")
                || it.key() == "keyboard.effect" || it.key() == "apu.fast.limit" || it.key() == "asus.gpu_mode")
                it.value() = field(it.key());
    return result;
}

QVariant SimulatedDevice::read(const QString &key) const
{
    const auto f = field(key);
    return usable(f) ? f.value("value") : QVariant();
}

Outcome SimulatedDevice::commit(const QVariantMap &fields, const QString &description, bool mismatch)
{
    ++writes;
    if (!mismatch)
        registers.insert(fields);
    else
        registers[fields.firstKey()] = fields.first().toDouble() + 1;
    for (auto i = fields.cbegin(); i != fields.cend(); ++i) {
        const auto actual = read(i.key());
        if (!actual.isValid())
            return {Outcome::Failed, i.key() + " readback unavailable"};
        if (actual != i.value())
            return {Outcome::Mismatch, i.key() + " requested " + i.value().toString()
                                       + ", read " + actual.toString()};
    }
    return {Outcome::Verified, description};
}

Outcome SimulatedDevice::cpu(const QString &key, const QVariant &value)
{
    if (key == "smt") {
        if (!QStringList{"on", "off"}.contains(read("cpu.smt").toString()))
            return skip("SMT unavailable");
        return commit({{"cpu.smt", value.toInt() ? "on" : "off"}}, "SMT read back");
    }
    QVariantMap fields;
    const bool global = key == "boost" && read("cpu.boost").isValid();
    if (global)
        fields["cpu.boost"] = value.toInt();
    for (int i = 0; !global && i < 16; ++i) {
        const QString id = QString("cpu.core.%1.").arg(i);
        if (!read(id + key).isValid())
            return skip(id + key + " stale or unavailable");
        if (key == "epp" && read(id + "governor") != "powersave")
            return skip("EPP requires confirmed powersave on every policy");
        if (key == "min" || key == "max") {
            const auto lo = read(id + "min_supported"), hi = read(id + "max_supported");
            const auto other = read(id + (key == "min" ? "max" : "min"));
            if (!lo.isValid() || !hi.isValid() || !other.isValid()
                || value.toInt() < lo.toDouble() || value.toInt() > hi.toDouble()
                || (key == "min" ? value.toInt() > other.toDouble() : value.toInt() < other.toDouble()))
                return skip("Outside fresh policy bounds or crossed limits");
        }
        fields[id + key] = key == "epp" || key == "governor" ? QVariant(value.toString()) : QVariant(value.toInt());
    }
    if (key == "boost" && fault == Partial) {
        ++writes;
        return {Outcome::Failed, "Boost rejected"};
    }
    return commit(fields, value.toString() + " · all policies verified");
}

Outcome SimulatedDevice::fan(const QString &group, const QVariantMap &options)
{
    const auto table = read("fan.table");
    const auto mode = options.value("mode");
    if (!table.isValid() || !read(group + ".mode").isValid())
        return skip("Current firmware table or fan unavailable");
    if (!Profiles::validRequest(group, "mode", mode))
        return skip("No explicit fan mode");
    if (mode == "Custom (1)") {
        if (!Profiles::validRequest(group, "curve", options.value("curve")))
            return skip("Eight ordered points required");
        QVariantMap curve;
        int index = 0;
        for (const auto &point : options.value("curve").toList()) {
            const auto pair = point.toList();
            const QString prefix = group + ".point" + QString::number(++index);
            const int pwm = qRound(pair[1].toInt() * 255.0 / 100);
            curve[prefix + ".temp"] = pair[0].toInt();
            curve[prefix + ".duty"] = pwm * 100.0 / 255;
        }
        for (auto it = curve.cbegin(); it != curve.cend(); ++it)
            if (!read(it.key()).isValid())
                return skip("Curve readback unavailable. Mode unchanged.");
        if (fault == FanFailure && group == "fan.cpu") {
            ++writes;
            return {Outcome::Failed, "Curve rejected. Skipped Custom activation."};
        }
        const auto outcome = commit(curve, "Curve verified");
        if (outcome.status != Outcome::Verified)
            return outcome;
    }
    return commit({{group + ".mode", mode}}, table.toString() + " · " + mode.toString());
}

Outcome SimulatedDevice::execute(const Request &r)
{
    const auto &[group, key, value] = r;
    if (group == "os" && key == "mode" && QStringList{"Power saver", "Balanced", "Performance"}.contains(value.toString())) {
        if (!read("system.ppd").isValid())
            return skip("Power service unavailable");
        ++writes;
        return {Outcome::Unverified, "One manual request sent. OS mode is untracked."};
    }
    if (fault == Offline || !read("system.helper").isValid())
        return skip("Helper offline");
    if (group == "platform" && key == "panel_od" && (value.toString() == "0" || value.toString() == "1")) {
        if (!read("asus.panel_od").isValid())
            return skip("Overdrive unavailable");
        return commit({{"asus.panel_od", value.toInt()}}, "Panel overdrive read back");
    }
    if ((group == "fan.cpu" || group == "fan.gpu") && key == "table")
        return fan(group, value.toMap());
    if (group == "keyboard" && key == "animation") {
        const auto options = value.toMap();
        const auto effect = options.value("effect", read("keyboard.effect"));
        const auto speed = options.value("speed", read("keyboard.speed"));
        if (!Profiles::validRequest(group, "effect", effect) || !Profiles::validRequest(group, "speed", speed))
            return skip("Choose an effect and speed. Selection retained.");
        if (!read("keyboard.max_brightness").isValid())
            return skip("Keyboard unavailable");
        return commit({{"keyboard.effect", effect.toInt()}, {"keyboard.speed", speed.toInt()}},
                      QString("Temporary · 0 %1 0 0 0 %2").arg(effect.toInt()).arg(speed.toInt()));
    }
    if (!Profiles::validRequest(group, key, value))
        return skip("Invalid request");
    if (group == "keyboard" && key == "brightness") {
        const auto max = read("keyboard.max_brightness");
        if (!read("keyboard.brightness").isValid() || !max.isValid() || value.toInt() > max.toInt())
            return skip("Brightness unavailable or outside bounds");
        return commit({{"keyboard.brightness", value.toInt()}}, "Level " + value.toString());
    }
    if (group == "cpu")
        return cpu(key, value);
    if (group == "power") {
        if (key == "behavior") {
            ++writes;
            return {Outcome::Unverified, value == "Power saving" ? "--power-saving" : "--max-performance"};
        }
        quint32 raw;
        int scale;
        if (!Profiles::powerCommand(key, value.toString(), raw, scale))
            return skip("Invalid command scale");
        if (key == "prochot") {
            ++writes;
            return {Outcome::Unverified, "PROCHOT has no readback"};
        }
        const auto id = "apu." + key + (QStringList{"stapm_time", "slow_time", "stt_min"}.contains(key) ? "" : ".limit");
        if (!read(id).isValid())
            return skip(id + " stale or unavailable");
        return commit({{id, double(raw) / scale}}, value.toString() + " · raw " + QString::number(raw),
                      fault == Partial && key == "slow");
    }
    if (group == rx || group == integrated) {
        const QString prefix = group == rx ? "rx." : "igpu.";
        const auto status = read(prefix + "status");
        if (status != "active")
            return skip(status == "suspended" ? "GPU asleep" : "GPU unavailable");
        if (key == "mode") {
            if (!read(prefix + key).isValid())
                return skip("Mode unavailable");
            return commit({{prefix + key, value}}, value.toString());
        }
        const auto low = read("rx.cap_min"), high = read("rx.cap_max");
        const int watts = value.toInt();
        if (read("rx.power_label") != "PPT")
            return skip("RX channel is not verified PPT");
        if (!read("rx.cap_range").isValid() || !low.isValid() || !high.isValid()
            || !read("rx.cap").isValid() || low.toDouble() < 0 || watts < low.toDouble() || watts > high.toDouble())
            return skip(QString("%1 W outside current RX limits or bounds unavailable").arg(watts));
        const qint64 microWatts = qint64(watts) * 1000000;
        return commit({{"rx.cap", microWatts / 1e6}}, QString::number(microWatts) + " µW");
    }
    return skip("Unsupported device request");
}

int SimulatedDevice::modeIndex(const QVariant &mode)
{
    return modes.indexOf(mode.toString());
}

Outcome SimulatedDevice::transition(int start, int target, bool reboot)
{
    int current = modeIndex(read("asus.gpu_mode"));
    if (fault == Offline || !read("system.helper").isValid())
        return skip("Helper offline");
    if (reboot) {
        if (!restartPending())
            return skip("No pending transition");
        target = destination;
        const int expected = pendingMode;
        pendingMode = -1;
        if (current != beforeRestart || fault == BadPair || gpu_pair_mode(firmware) != expected)
            return {Outcome::Mismatch, "Restart pair mismatch. Transition stopped."};
        current = expected;
        registers["asus.gpu_mode"] = modes[current];
    } else if (restartPending() || current < 0 || current != start || target < 0 || target >= modes.size()) {
        return skip("Starting pair changed or unavailable. Preview again.");
    }
    for (int n = 0; current != target && n < 2; ++n) {
        const auto step = gpu_preview_step(current, target);
        const int pair = gpu_pair_bits(step.target);
        const int delta = gpu_pair_bits(current) ^ pair;
        if (step.target < 0 || gpu_pair_mode(pair) != step.target || delta != (step.restart ? 1 : 2))
            return skip("Unsafe firmware transition");
        ++writes;
        firmware = fault == BadPair ? gpu_pair_bits(current) : pair;
        if (step.restart) {
            beforeRestart = current;
            pendingMode = step.target;
            destination = target;
            return {Outcome::Unverified, "Restart required to verify " + modes[step.target]};
        }
        if (gpu_pair_mode(firmware) != step.target)
            return {Outcome::Mismatch, "Firmware pair mismatch. Transition stopped."};
        current = step.target;
        registers["asus.gpu_mode"] = modes[current];
    }
    return {Outcome::Verified, "Confirmed " + modes[current]};
}
