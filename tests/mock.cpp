#include "items.h"
#include "session.h"

#include <QApplication>
#include <QTest>

// The only executable device backend used here is H009's in-memory Mock.
// Labels are checked against the independently sampled private fixture.
class MockHardware : public QObject {
    Q_OBJECT
    Session session{false, {}, {}, true};

    QVariant value(const QString &key)
    {
        return session.readings().value(key).toMap().value("value");
    }
    void open(int page)
    {
        for (auto *w : {session.mainWindow(), session.quickWindow()})
            w->setProperty("page", page);
    }
    bool press(bool quick, const QString &name)
    {
        auto *button = item(quick ? session.quickWindow() : session.mainWindow(), name);
        return button && button->isEnabled() && button->isVisible()
            && QMetaObject::invokeMethod(button, "clicked");
    }
    void settle()
    {
        QTRY_VERIFY_WITH_TIMEOUT(!session.execution()->busy(), 10000);
        QCOMPARE(item(session.mainWindow(), "lastApply")->property("text"),
                 item(session.quickWindow(), "lastApply")->property("text"));
    }
private slots:
    void initTestCase()
    {
        QVERIFY(session.load());
        QCOMPARE(session.sourceName(), "Mock hardware");
        session.setPanelWidth(460);
        session.setPanelHeight(510);
        session.showMain();
        session.toggleQuick();
        QTRY_VERIFY_WITH_TIMEOUT(session.mainWindow()->isExposed() && session.quickWindow()->isExposed(), 10000);
        session.mainWindow()->resize(1100, 700);
        QTRY_COMPARE_WITH_TIMEOUT(value("rx.identity").toString(), "0000:03:00.0", 6000);
        QCOMPARE(value("igpu.identity").toString(), "0000:78:00.0");
        QTRY_VERIFY_WITH_TIMEOUT(value("system.helper").isValid(), 6000);
    }

    void processorAndManualActions()
    {
        auto *run = session.execution();
        auto *book = session.book();
        QVERIFY(press(true, "profile-1"));
        settle();
        QVERIFY(press(true, "os-mode-1"));
        QVERIFY(!run->osResult().isEmpty());
        QVERIFY(!book->current().contains("os"));
        open(1);
        run->setScenario(SimulatedDevice::PartialBoost);
        QVERIFY(press(true, "cpu-boost-0"));
        QVERIFY(press(false, "cpu-apply"));
        settle();
        QVERIFY2(run->retryable(), qPrintable(run->details().join(" ")));
        run->setScenario(SimulatedDevice::Normal);
        QVERIFY(press(true, "retry"));
        settle();
        QVERIFY(!run->retryable());
        QTRY_COMPARE_WITH_TIMEOUT(value("cpu.core.10.boost").toInt(), 0, 7000);
        for (int i = 0; i < 16; ++i)
            QCOMPARE(value(QString("cpu.core.%1.boost").arg(i)).toString(), "0");
        QCOMPARE(value("cpu.smt").toString(), "on");
        run->setScenario(SimulatedDevice::RyzenFailure);
        book->edit("power", "fast", "42.125");
        QVERIFY(press(true, "power-apply"));
        settle();
        QVERIFY2(run->retryable(), qPrintable(run->details().join(" ")));
        run->setScenario(SimulatedDevice::Normal);
        QVERIFY(press(false, "retry"));
        settle();
        QTRY_COMPARE_WITH_TIMEOUT(value("apu.fast.limit").toDouble(), 42.125, 7000);
        QVERIFY(press(true, "power-save"));
    }

    void graphicsAndCooling()
    {
        auto *run = session.execution();
        auto *book = session.book();
        const QString rx = "0000:03:00.0";
        open(2);
        book->edit(rx, "mode", "low");
        book->edit(rx, "cap", "107");
        run->setScenario(SimulatedDevice::CapMismatch);
        QVERIFY(press(false, rx + "-apply"));
        settle();
        QVERIFY2(run->summary().contains("mismatched"), qPrintable(run->details().join(" ")));
        QTRY_COMPARE_WITH_TIMEOUT(value("rx.mode").toString(), "low", 6000);
        QCOMPARE(value("rx.cap").toInt(), 110);
        QCOMPARE(value("igpu.mode").toString(), "auto");
        run->setScenario(SimulatedDevice::LowerCap);
        QVERIFY(press(true, "retry"));
        settle();
        QVERIFY(run->summary().contains("skipped"));
        run->setScenario(SimulatedDevice::Normal);
        QVERIFY(press(false, "retry"));
        settle();
        QTRY_COMPARE_WITH_TIMEOUT(value("rx.cap").toInt(), 107, 6000);
        book->edit(rx, "cap", "114");
        QVERIFY(book->save(rx));
        open(3);
        QVERIFY(press(true, "fan-mode-1"));
        QVERIFY(press(false, "preset-1"));
        settle();
        QTRY_COMPARE_WITH_TIMEOUT(value("fan.cpu.mode").toString(), "Custom (1)", 7000);
        QVERIFY(book->selectFanMode("fan.gpu", false, {}));
        settle();
        run->setScenario(SimulatedDevice::GpuFanFailure);
        book->activate(book->active());
        settle();
        QVERIFY2(run->retryable() && run->summary().contains("skipped"), qPrintable(run->details().join(" ")));
        QCOMPARE(value("rx.cap").toInt(), 107);
        const auto count = run->commands();
        run->setScenario(SimulatedDevice::Normal);
        QVERIFY(press(true, "retry"));
        settle();
        QCOMPARE(run->commands(), count + 2);
        QTRY_COMPARE_WITH_TIMEOUT(value("rx.cap").toInt(), 114, 6000);
    }

    void manualFirmwareAndAutomation()
    {
        auto *run = session.execution();
        open(4);
        const auto bios = value("asus.sag");
        QVERIFY(press(true, "overdrive-1"));
        QVERIFY(press(false, "effect-2"));
        QVERIFY(press(true, "speed-0"));
        settle();
        QTRY_COMPARE_WITH_TIMEOUT(value("asus.panel_od").toInt(), 1, 6000);
        QTRY_COMPARE_WITH_TIMEOUT(value("keyboard.effect").toInt(), 10, 6000);
        QTRY_COMPARE_WITH_TIMEOUT(value("keyboard.speed").toString(), "0", 6000);
        run->setScenario(SimulatedDevice::FirmwareFailure);
        QVERIFY(press(false, "gpuMode-0"));
        QVERIFY(press(true, "applyMode"));
        settle();
        QVERIFY(run->summary().contains("failed") && !run->retryable());
        QCOMPARE(value("asus.gpu_mode").toString(), "Hybrid");
        run->setScenario(SimulatedDevice::Normal);
        QVERIFY(press(true, "gpuMode-2"));
        QVERIFY(press(false, "applyMode"));
        settle();
        QVERIFY(run->restart() && !run->retryable());
        QCOMPARE(value("asus.gpu_mode").toString(), "Hybrid");
        QVERIFY(press(true, "simulateRestart"));
        settle();
        QTRY_COMPARE_WITH_TIMEOUT(value("asus.gpu_mode").toString(), "Ultimate", 6000);
        QVERIFY(press(true, "gpuMode-0"));
        QVERIFY(press(false, "applyMode"));
        settle();
        run->setScenario(SimulatedDevice::BadPair);
        QVERIFY(press(false, "simulateRestart"));
        settle();
        QVERIFY(run->summary().contains("mismatched") && !run->retryable() && !run->restart());
        QCOMPARE(value("asus.gpu_mode").toString(), "Ultimate");
        run->setScenario(SimulatedDevice::Normal);
        QVERIFY(press(true, "gpuMode-0"));
        QVERIFY(press(false, "applyMode"));
        settle();
        QVERIFY(press(true, "simulateRestart"));
        settle();
        QTRY_COMPARE_WITH_TIMEOUT(value("asus.gpu_mode").toString(), "Integrated", 6000);
        QCOMPARE(value("asus.sag"), bios);
        QVERIFY(!session.book()->current().contains("firmware"));
        open(5);
        QVERIFY(press(true, "quickAutomation"));
        QVERIFY(press(false, "reapply"));
        QVERIFY(press(true, "resume"));
        settle();
        QVERIFY(run->retryable()); // RX inaccessible. Its saved settings remain.
        QCOMPARE(session.book()->current()["0000:03:00.0"].toMap()["cap"].toInt(), 114);
        QCOMPARE(value("asus.gpu_mode").toString(), "Integrated");
        QVERIFY(!run->restart());
    }
};

QTEST_MAIN(MockHardware)
#include "mock.moc"
