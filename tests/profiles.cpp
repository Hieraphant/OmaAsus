#include "profiles.h"
#include "execution.h"

#include <memory>
#include <QFile>
#include <QTemporaryDir>
#include <QTest>

namespace {
const QString rx = "0000:03:00.0", igpu = "0000:78:00.0";
const QString cpuFan = "fan.cpu", gpuFan = "fan.gpu";

QVariantList curve(int offset)
{
    QVariantList points;
    for (int i = 0; i < 8; ++i)
        points.append(QVariant(QVariantList{30 + 8 * i, 10 * i + offset}));
    return points;
}
}

class ProfileTest final : public QObject {
    Q_OBJECT
private slots:
    void encodedCommands()
    {
        int scale = 0;
        quint32 raw = 0;
        for (const auto &key : {"fast", "slow", "stapm", "apu", "stt_min", "tdc_vdd", "tdc_soc", "edc_vdd", "edc_soc"}) {
            QVERIFY(Profiles::powerCommand(key, "0.001", raw, scale));
            QCOMPARE(raw, 1u);
            QCOMPARE(scale, 1000);
            QVERIFY(Profiles::powerCommand(key, "4294967.294", raw, scale));
            QCOMPARE(raw, 4294967294u);
            QVERIFY(!Profiles::powerCommand(key, "4294967.295", raw, scale));
            QVERIFY(!Profiles::powerCommand(key, "1.0001", raw, scale));
        }
        for (const auto &key : {"slow_time", "stapm_time", "core", "skin_apu", "skin_dgpu", "prochot"}) {
            QVERIFY(Profiles::powerCommand(key, "10.0", raw, scale));
            QCOMPARE(raw, 10u);
            QCOMPARE(scale, 1);
            QVERIFY(!Profiles::powerCommand(key, "10.5", raw, scale));
            QVERIFY(!Profiles::powerCommand(key, "4294967295", raw, scale));
        }
        QVERIFY(!Profiles::powerCommand("behavior", "1", raw, scale));
        QVERIFY(!Profiles::powerCommand("fast", "", raw, scale));
        QVERIFY(!Profiles::powerCommand("unknown", "1", raw, scale));
    }

    void offlineRetryAndClear()
    {
        Profiles book(QString{});
        std::unique_ptr<FeedHandle, decltype(&feed_close)> source(feed_open(false, nullptr), feed_close);
        QVERIFY(source);
        feed_demand(source.get(), 1, 2, 2);
        Execution run(&book, source.get());
        QVariantMap snapshot;
        auto field = [&](QString key, QVariant value) {
            snapshot.insert(key, QVariantMap{{"value", value}});
        };
        field("system.helper", "Offline");
        field("apu.fast.limit", 174);
        field("rx.status", "active");
        field("rx.mode", "auto");
        field("igpu.status", "active");
        field("igpu.mode", "auto");
        run.observe(snapshot);
        book.edit("power", "behavior", "Power saving");
        book.edit("power", "fast", "47");
        book.edit("power", "prochot", "2");
        QVERIFY(book.save("power"));
        book.edit(rx, "mode", "high");
        book.edit(igpu, "mode", "low");
        QVERIFY(book.save(rx));
        QVERIFY(book.save(igpu));
        run.setScenario(SimulatedDevice::Offline);
        book.activate(1);
        QTRY_VERIFY(!run.busy());
        QCOMPARE(run.commands(), 0);
        QVERIFY(run.summary().contains("5 skipped"));
        run.setScenario(SimulatedDevice::Normal);
        run.retry();
        // Clearing before the queued job runs drops just the RX command.
        QVERIFY(book.clear(rx, "mode"));
        QTRY_VERIFY(!run.busy());
        QCOMPARE(run.commands(), 2);
        QCOMPARE(run.readings()["rx.mode"].toMap()["value"].toString(), "auto");
        QCOMPARE(run.readings()["igpu.mode"].toMap()["value"].toString(), "low");
        QCOMPARE(run.readings()["apu.fast.limit"].toMap()["value"].toInt(), 47);
        QVERIFY(!run.retryable());
        QVERIFY(run.summary().contains("2 skipped"));
        QVERIFY(run.summary().contains("2 verified"));
    }

    void partialSaves()
    {
        QTemporaryDir temp;
        QVERIFY(temp.isValid());
        const auto path = temp.filePath("profiles-v1.json");
        Profiles book(path);
        book.edit("power", "fast", "47");
        book.edit("power", "slow", "38.25");
        book.edit("power", "behavior", "Power saving");
        QVERIFY(book.save("power"));
        book.edit(rx, "mode", "high");
        book.edit(rx, "cap", "105");
        QVERIFY(book.save(rx));

        book.reset("power", false);
        book.edit("power", "fast", "32");
        QVERIFY(book.save("power"));
        book.edit(rx, "cap", "");
        QVERIFY(!book.save(rx));
        book.edit(rx, "mode", "");
        book.edit(rx, "cap", "108");
        QVERIFY(book.save(rx));
        const QVariantMap power{{"slow", "38.25"}, {"fast", "32"}, {"behavior", "Power saving"}};
        const QVariantMap graphics{{"mode", "high"}, {"cap", "108"}};
        Profiles reopened(path);
        QCOMPARE(reopened.current()["power"].toMap(), power);
        QCOMPARE(reopened.current()[rx].toMap(), graphics);
        QVERIFY(reopened.pending().isEmpty());

        reopened.edit(rx, "mode", "low");
        reopened.edit(rx, "cap", "121");
        QVERIFY(reopened.save(rx, true));
        QCOMPARE(reopened.pending()[rx].toMap()["cap"].toString(), "121");
        reopened.edit(igpu, "mode", "profile_peak");
        QVERIFY(reopened.save(igpu));
        Profiles clean(path);
        QCOMPARE(clean.drafts()[rx].toMap()["cap"].toString(), "108");
        QCOMPARE(clean.current()[rx].toMap()["mode"].toString(), "low");
        QCOMPARE(clean.current()[igpu].toMap()["mode"].toString(), "profile_peak");

        // A retained draft must never resurrect an explicitly cleared sibling.
        clean.select(2);
        QVERIFY(clean.clear("power", "slow", true));
        QVERIFY(clean.saved().isEmpty());
        QVERIFY(!clean.undo());
        QVERIFY(clean.undo(true));
        QCOMPARE(clean.current()["power"].toMap(), power);
        QVERIFY(clean.clear("power", "slow", true));
        clean.edit("power", "fast", "30");
        QVERIFY(clean.save("power"));
        QVERIFY(!clean.current()["power"].toMap().contains("slow"));
        QVERIFY(!clean.undo(true));
        QVERIFY(clean.setDefault(0));
        QCOMPARE(clean.selected(), 2);
        QCOMPARE(clean.active(), 1);
        Profiles restart(path);
        QCOMPARE(restart.active(), 0);
        restart.activate(1);
        QCOMPARE(restart.current(), clean.current());
    }

    void preserveInactiveSettings()
    {
        Profiles book({});
        book.edit("cpu", "epp", "191");
        book.edit("cpu", "governor", "performance");
        QVERIFY(book.save("cpu"));
        QVERIFY(!book.current()["cpu"].toMap().contains("epp"));
        QCOMPARE(book.pending()["cpu"].toMap()["epp"].toString(), "191");
        QVERIFY(!book.save("cpu"));
        book.edit("cpu", "governor", "powersave");
        QVERIFY(book.save("cpu"));
        book.edit("cpu", "governor", "performance");
        QVERIFY(book.save("cpu"));
        QCOMPARE(book.current()["cpu"].toMap()["epp"].toString(), "191");
        book.edit("keyboard", "effect", 10);
        book.edit("keyboard", "speed", 2);
        QVERIFY(book.save("keyboard"));
        book.reset("keyboard", false);
        book.edit("keyboard", "brightness", 0);
        QVERIFY(book.save("keyboard"));
        QCOMPARE(book.current()["keyboard"].toMap().size(), 3);
        QVERIFY(book.clear("keyboard", "speed"));
        book.edit("keyboard", "brightness", 1);
        QVERIFY(book.save("keyboard"));
        QVERIFY(!book.current()["keyboard"].toMap().contains("speed"));
    }

    void fanModesAndUndo()
    {
        QTemporaryDir temp;
        QVERIFY(temp.isValid());
        const auto path = temp.filePath("profiles-v1.json");
        Profiles book(path);
        QVERIFY(!book.setCurve(cpuFan, curve(0)));
        QVERIFY(book.selectFanMode(cpuFan, false, curve(0)));
        QVERIFY(!book.setCurve(cpuFan, curve(1)));
        QVERIFY(book.selectFanMode(cpuFan, true, {}));
        QCOMPARE(book.current()[cpuFan].toMap()["mode"].toString(), "Auto (2)");
        QVERIFY(!book.setCurve(cpuFan, curve(50)));
        QVERIFY(book.setCurve(cpuFan, curve(1)));
        QVERIFY(book.setCurve(cpuFan, curve(2)));
        QVERIFY(book.selectFanMode(gpuFan, true, curve(3)));
        QVERIFY(book.setCurve(gpuFan, curve(4)));
        book.activate(2);
        QVERIFY(!book.setCurve(cpuFan, {}, true));
        book.activate(1);
        QVERIFY(book.setCurve(cpuFan, {}, true));
        QCOMPARE(book.current()[cpuFan].toMap()["curve"].toList(), curve(1));
        QVERIFY(!book.setCurve(cpuFan, {}, true));
        QCOMPARE(book.current()[gpuFan].toMap()["curve"].toList(), curve(4));
        QVERIFY(book.selectFanMode(cpuFan, false, {}));
        QVERIFY(!book.setCurve(cpuFan, curve(5)));
        Profiles reopened(path);
        QVERIFY(reopened.curveUndo().isEmpty());
        QVERIFY(reopened.selectFanMode(cpuFan, true, curve(6)));
        QCOMPARE(reopened.current()[cpuFan].toMap()["curve"].toList(), curve(1));
        QVERIFY(book.clear(gpuFan, "curve"));
        QVERIFY(!book.setCurve(gpuFan, {}, true));
        QVERIFY(book.undo());
        QCOMPARE(book.current()[gpuFan].toMap()["curve"].toList(), curve(4));
    }

    void exactLimits()
    {
        Profiles book({});
        for (auto key : {"fast", "stapm", "tdc_vdd", "edc_soc", "stt_min"}) {
            QVERIFY(book.powerError(key, "4294967.294").isEmpty());
            QVERIFY(book.powerError(key, ".001").isEmpty());
            for (auto bad : {"4294967.295", "4294968", ".0001", "-1", "1e3", "NaN", "1..0", ".", "1\n"}) {
                QVERIFY(!book.powerError(key, bad).isEmpty());
                book.edit("power", key, bad);
                QVERIFY(!book.save("power"));
                book.reset("power", false);
            }
        }
        QVERIFY(book.powerError("core", "75.0").isEmpty());
        QVERIFY(!book.powerError("core", "75.1").isEmpty());
        QVERIFY(book.powerError("prochot", "4294967294").isEmpty());
        QVERIFY(!book.powerError("prochot", "4294967295").isEmpty());
        book.edit("cpu", "min", 3800);
        book.edit("cpu", "max", 3000);
        QVERIFY(!book.save("cpu"));
        book.reset("cpu", false);
        book.edit("cpu", "epp", "256");
        QVERIFY(!book.save("cpu"));
        QVERIFY(book.current().isEmpty());
    }

    void recovery()
    {
        QTemporaryDir temp;
        QVERIFY(temp.isValid());
        const auto path = temp.filePath("profiles-v1.json");
        Profiles original(path);
        original.edit("power", "fast", "42");
        QVERIFY(original.save("power"));
        QFile file(path);
        QVERIFY(file.open(QIODevice::ReadOnly));
        const auto good = file.readAll();
        file.close();
        auto invalid = good;
        invalid.replace("\"42\"", "\"4294968\"");
        QVERIFY(invalid != good);
        for (const auto &bad : {invalid, good.first(17), QByteArray(1024 * 1024 + 1, 'x')}) {
            QVERIFY(file.open(QIODevice::WriteOnly | QIODevice::Truncate));
            QCOMPARE(file.write(bad), bad.size());
            file.close();
            Profiles guarded(path);
            guarded.edit("power", "fast", "32");
            QVERIFY(!guarded.save("power"));
            QVERIFY(!guarded.create("Unexpected", false));
            QVERIFY(file.open(QIODevice::ReadOnly));
            QCOMPARE(file.readAll(), bad);
            file.close();
        }
        QVERIFY(file.open(QIODevice::WriteOnly | QIODevice::Truncate));
        QCOMPARE(file.write(good), good.size());
        file.close();
        Profiles restored(path);
        QCOMPARE(restored.current(), original.current());
        // Block the destination without relying on permissions or a full disk.
        QVERIFY(file.remove());
        QVERIFY(QDir().mkdir(path));
        restored.edit("power", "fast", "36");
        QVERIFY(!restored.save("power"));
        QCOMPARE(restored.current(), original.current());
        QVERIFY(QDir().rmdir(path));
        QVERIFY(restored.save("power"));
        Profiles retry(path);
        QCOMPARE(retry.current()["power"].toMap()["fast"].toString(), "36");
    }
};

QTEST_GUILESS_MAIN(ProfileTest)
#include "profiles.moc"
