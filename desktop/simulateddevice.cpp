#include "simulateddevice.h"
#include "profiles.h"
#include "telemetry.h"
#include <cmath>

namespace {
const QString rx = "0000:03:00.0", integrated = "0000:78:00.0";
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

QStringList SimulatedDevice::scenarios() const
{
    QStringList names{"Normal", "Helper offline", "RX suspended", "RX missing", "RX sensor is not PPT",
            "RX maximum 100 W", "Stale CPU policy", "Boost fails, slow PPT mismatch, RX asleep",
            "CPU curve rejected", "GPU pair mismatch", "Unknown effect", "Missing RX limit",
            "Stale fast PPT", "Firmware pair changed", "GPU curve rejected", "Firmware command rejected"};
    if (source && feed_is_mock(source))
        names << "RX cap ignored" << "CPU 10 boost rejected" << "RyzenAdj command rejected";
    return names;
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

namespace {
// Map profiles-v1 identifiers to the shared allowlist at a single boundary.
// The PCI identities are part of the request, independent of card indices.
using Settings = QList<QPair<QString, QString>>;

Settings settings(const Request &request)
{
    static const QMap<QString, QString> cpu{
        {"governor", "Governor"}, {"epp", "EPP"}, {"boost", "Core boost"}, {"smt", "SMT"},
        {"min", "Frequency floor (MHz)"}, {"max", "Frequency ceiling (MHz)"}
    };
    static const QMap<QString, QString> power{
        {"behavior", "Performance mode"}, {"stapm", "STAPM (W)"}, {"fast", "PPT fast (W)"},
        {"slow", "PPT slow (W)"}, {"apu", "APU slow (W)"}, {"stt_min", "Skin control power (W)"},
        {"stapm_time", "STAPM time (s)"}, {"slow_time", "Slow time (s)"}, {"core", "Core temperature (°C)"},
        {"skin_apu", "APU skin (°C)"}, {"skin_dgpu", "dGPU skin (°C)"},
        {"tdc_vdd", "CPU sustained · TDC (A)"}, {"tdc_soc", "SoC sustained · TDC (A)"},
        {"edc_vdd", "CPU peak · EDC (A)"}, {"edc_soc", "SoC peak · EDC (A)"},
        {"prochot", "PROCHOT recovery (raw)"}
    };
    const auto &[group, key, value] = request;
    if (group == "fan.cpu" || group == "fan.gpu") {
        const auto fields = value.toMap();
        const auto mode = fields.value("mode");
        if (!Profiles::validRequest(group, "mode", mode))
            return {};
        QString curve = "Auto";
        if (mode == "Custom (1)") {
            if (!Profiles::validRequest(group, "curve", fields.value("curve")))
                return {};
            QStringList pairs;
            for (const auto &point : fields.value("curve").toList()) {
                const auto p = point.toList();
                pairs << QString("%1°C %2%").arg(p[0].toInt()).arg(p[1].toInt());
            }
            curve = "Custom · " + pairs.join(", ");
        }
        return {{group == "fan.cpu" ? "Cooling · CPU fan" : "Cooling · GPU fan", curve}};
    }
    if (group == "keyboard" && key == "animation") {
        Settings result;
        const auto fields = value.toMap();
        for (const auto &[name, v] : fields.asKeyValueRange()) {
            if (!Profiles::validRequest(group, name, v))
                return {};
            if (name == "effect")
                result.append(QPair<QString, QString>{"Keyboard · Effect", v.toInt() == 10 ? "Strobing" : v.toInt() == 1 ? "Breathing" : "Off"});
            else if (name == "speed")
                result.append(QPair<QString, QString>{"Keyboard · Speed", QStringList{"Slow", "Medium", "Fast"}.at(v.toInt())});
        }
        return result;
    }
    if (!Profiles::validRequest(group, key, value))
        return {};
    auto raw = value.toString();
    if (group == "keyboard" && key == "brightness")
        return {{"Keyboard · Brightness", QStringList{"Off", "Low", "Med", "High"}.at(value.toInt())}};
    if (group == "cpu") {
        if (key == "smt" || key == "boost")
            raw = value.toInt() ? "On" : "Off";
        if (key == "epp" && raw.at(0).isDigit())
            raw.prepend("Custom ");
        return {{"CPU · " + cpu.value(key), raw}};
    }
    if (group == "power")
        return {{"RyzenAdj · " + power.value(key), raw}};
    if (group == rx || group == integrated) {
        const auto label = (group == rx ? "RX 7700S (" : "Radeon 680M (") + group + ") · ";
        return {{label + (key == "mode" ? "Performance mode" : "Power cap (W)"), raw}};
    }
    return {};
}

QString string(TextView view)
{
    return QString::fromUtf8(view.data, qsizetype(view.size));
}

struct Response {
    QHash<QString, Outcome> results;
    QVariantMap registers;

    static void result(void *context, TextView key, int32_t status, TextView reason, bool retry)
    {
        static_cast<Response *>(context)->results.insert(string(key), Outcome{
            Outcome::Status(status), string(reason), retry});
    }

    static void readback(void *context, TextView key, double number, TextView text)
    {
        static_cast<Response *>(context)->registers.insert(
            string(key), std::isfinite(number) ? QVariant(number) : QVariant(string(text)));
    }
};
}

QList<Outcome> SimulatedDevice::execute(const QList<Request> &requests, Operation kind)
{
    if (requests.isEmpty())
        return {};
    const bool os = kind == Operation::PowerMode;
    if (!source || (!os && (fault == Offline || !read("system.helper").isValid())))
        return QList<Outcome>(requests.size(), skip("Helper offline"));
    if (os && !read("system.ppd").isValid())
        return {skip("Power service unavailable")};

    OperationView op{kind, -1, -1, nullptr, 0, ""};
    switch (fault) {
    case Partial:
    case Suspended: op.scenario = "sleep"; break;
    case Missing: op.scenario = "missing"; break;
    case WrongSensor: op.scenario = "sensor"; break;
    case MissingLimit: op.scenario = "limit"; break;
    case LowerCap: op.scenario = "lower"; break;
    case FanFailure: op.scenario = "cpu-fan"; break;
    case GpuFanFailure: op.scenario = "gpu-fan"; break;
    case ChangedPair: op.scenario = "changed"; break;
    case BadPair: op.scenario = "mismatch"; break;
    case FirmwareFailure: op.scenario = "fail"; break;
    case CapMismatch: op.scenario = "cap-mismatch"; break;
    case PartialBoost: op.scenario = "cpu-partial"; break;
    case RyzenFailure: op.scenario = "ryzen-fail"; break;
    default: break;
    }

    QList<QPair<QByteArray, QByteArray>> encoded;
    QStringList resultKeys;
    QList<Outcome> outcomes;
    for (const auto &r : requests) {
        const auto &[group, key, value] = r;
        auto &out = outcomes.emplaceBack(skip("Invalid request"));
        auto &name = resultKeys.emplaceBack();
        if (group == "firmware" && requests.size() == 1 && kind == Operation::Apply) {
            const auto pair = value.toList();
            op.kind = key == "restart" ? Operation::Restart : Operation::GpuMode;
            op.from = pair.at(0).toInt();
            op.to = pair.at(1).toInt();
            name = "GPU Mode";
        } else if (group == "platform" && requests.size() == 1) {
            op.kind = Operation::Panel;
            op.to = value.toInt();
            name = "Panel Overdrive";
        } else if (os) {
            op.to = value.toInt();
            name = "OS power mode";
        } else if (fault == StalePolicy && group == "cpu" && (key == "governor" || key == "epp")) {
            out = skip("CPU policy stale");
        } else if (fault == StaleApu && group == "power" && key == "fast") {
            out = skip("apu.fast.limit stale");
        } else if (fault == UnknownEffect && key == "animation" && !read("keyboard.effect").isValid()
                   && !value.toMap().contains("effect")) {
            out = skip("Choose an effect. Speed retained.");
        } else if (fault == Partial && group == "cpu" && key == "boost") {
            out = {Outcome::Failed, "Boost rejected"};
        } else if (fault == Partial && group == "power" && key == "slow") {
            out = {Outcome::Mismatch, "PPT slow ignored by simulated firmware"};
        } else {
            for (const auto &[label, raw] : settings(r)) {
                encoded.append({label.toUtf8(), raw.toUtf8()});
                name = label; // effect + speed share a single transaction and outcome
            }
        }
    }
    QList<SettingView> inputs;
    for (const auto &[key, raw] : std::as_const(encoded))
        inputs.append(SettingView{key.constData(), raw.constData()});
    op.items = inputs.constData();
    op.count = size_t(inputs.size());
    Response response;
    const ExecutionVisitor visitor{&response, Response::result, Response::readback};
    if ((op.count || op.kind >= Operation::PowerMode) && simulate_batch(source, &op, &visitor, &pending))
        registers = std::move(response.registers);
    for (int i = 0; i < requests.size(); ++i) {
        const auto &r = requests.at(i);
        auto &out = outcomes[i];
        if (!resultKeys.at(i).isEmpty())
            out = response.results.value(resultKeys.at(i), skip("Execution unavailable"));
        if (!feed_is_mock(source) && ((fault == FanFailure && r.group == "fan.cpu")
            || (fault == GpuFanFailure && r.group == "fan.gpu")))
            out = {Outcome::Failed, "Fan update rejected. Mode unchanged."};
        if (r.key == "behavior" && out.status == Outcome::Unverified)
            out.reason += r.value == "Power saving" ? " · --power-saving" : " · --max-performance";
        if (out.status != Outcome::Skipped)
            ++writes;
    }
    return outcomes;
}
