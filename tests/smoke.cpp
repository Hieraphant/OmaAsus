#include "launcher.h"
#include "items.h"
#include <QApplication>
#include <QScreen>
#include <QDir>
#include <QSaveFile>
#include <QTemporaryDir>
#include <QThread>
#include <QTest>
#include <sys/inotify.h>
#include <unistd.h>

static bool click(QQuickWindow *window, const QString &name)
{
    auto *button = item(window, name);
    if (!button || !button->isVisible() || !button->isEnabled())
        return false;
    const auto center = button->mapToScene(button->boundingRect().center()).toPoint();
    if (!QRect(QPoint(0, 0), window->size()).contains(center))
        return false;
    QTest::mouseClick(window, Qt::LeftButton, Qt::NoModifier, center);
    QCoreApplication::processEvents();
    return true;
}

// Invoke a control below the viewport without changing scroll or focus.
static bool press(QQuickWindow *window, const QString &name)
{
    auto *button = item(window, name);
    return button && button->isVisible() && button->isEnabled()
        && QMetaObject::invokeMethod(button, "clicked");
}

static void writeFixture(const QTemporaryDir &root, const QString &name, const QByteArray &contents)
{
    const auto path = root.filePath(name);
        QVERIFY(QDir().mkpath(QFileInfo(path).path()));
        QSaveFile file(path);
        QVERIFY(file.open(QIODevice::WriteOnly));
        QCOMPARE(file.write(contents), contents.size());
        QVERIFY(file.commit());
}

class Smoke final : public QObject {
    Q_OBJECT
    Session session;
    QQuickWindow *main = nullptr, *quick = nullptr;
    void capture(QQuickWindow *window, const QString &name)
    {
        const auto dir = qEnvironmentVariable("OMAASUS_CAPTURE");
        if (dir.isEmpty())
            return;
        QTest::qWait(80);
        QVERIFY(window->grabWindow().save(dir + "/" + name + ".png"));
    }

private slots:
    void initTestCase()
    {
        QTest::failOnWarning(QRegularExpression(".*"));
        QVERIFY(!qApp->windowIcon().pixmap(32, 32).isNull());
        QVERIFY(session.load());
        main = session.mainWindow();
        quick = session.quickWindow();
        QVERIFY(main != quick);
        QVERIFY(!session.trayAvailable());
        QVERIFY(!session.shortcutAvailable());
        session.showMain();
        QVERIFY(QTest::qWaitForWindowExposed(main));
        main->resize(1000, 720);
        QTRY_VERIFY(item(main, "tab-0") != nullptr);
        QTRY_VERIFY(item(main, "thermalHistory") && item(main, "thermalHistory")->width() > 420);
        capture(main, "dashboard");
    }

    void init()
    {
        QTest::failOnWarning(QRegularExpression(".*"));
        session.showMain();
        session.setRate(2);
        session.setProfile(1);
        session.setBrightness(2);
        session.setPanelHeight(1040);
        session.setPanelWidth(560);
        if (!quick->isVisible())
            session.activateTray(QSystemTrayIcon::Trigger);
        QVERIFY(QTest::qWaitForWindowExposed(quick));
        for (auto *win : {main, quick}) {
            win->setProperty("page", 0);
            QTRY_VERIFY(item(win, "profile-1"));
        }
    }

    void navigation()
    {
        const QStringList titles{"Dashboard", "Processor", "Graphics", "Cooling", "ASUS", "Settings"};
        for (auto *win : {quick, main}) {
            auto *other = win == main ? quick : main;
            const int old = other->property("page").toInt();
            for (int i = 0; i < titles.size(); ++i) {
                const auto name = QString("tab-%1").arg(i);
                auto *tab = item(win, name);
                QVERIFY(tab);
                QCOMPARE(tab->property("text").toString(), titles[i]);
                QVERIFY(click(win, name));
                QCOMPARE(win->property("page").toInt(), i);
                QCOMPARE(other->property("page").toInt(), old);
            }
        }
        capture(main, "settings");
        QVERIFY(click(quick, "tab-2"));
        QVERIFY(click(quick, "expandOrQuick"));
        QCOMPARE(main->property("page").toInt(), 2);
        QVERIFY(!quick->isVisible());
        QVERIFY(click(main, "tab-0"));
        QVERIFY(click(main, "expandOrQuick"));
        QTRY_VERIFY(quick->isExposed());
        QCOMPARE(quick->property("page").toInt(), 2);
        QVERIFY(click(quick, "tab-0"));
    }

    void sharedState()
    {
        QCOMPARE(session.rate(), 2);
        QVERIFY(click(quick, "profile-2"));
        QCOMPARE(session.profile(), 2);
        QVERIFY(item(main, "profile-2"));
        QVERIFY(item(main, "profile-2")->property("selected").toBool());
        QVERIFY(click(main, "profile-0"));
        QVERIFY(item(quick, "profile-0"));
        QVERIFY(item(quick, "profile-0")->property("selected").toBool());
        session.setBrightness(3);
        QVERIFY(item(quick, "brightness-3")->property("selected").toBool());
        QVERIFY(!item(main, "brightness-3")->isVisible());
        QVERIFY(click(quick, "brightness-2"));
        QCOMPARE(session.brightness(), 2);
        QVERIFY(item(quick, "brightness-2")->property("selected").toBool());

        session.setRate(1);
        const auto previous = session.report()["sample"].toULongLong();
        session.toggleQuick();
        session.toggleQuick();
        QCOMPARE(session.report()["sample"].toULongLong(), previous);
        session.setRate(5);
        for (auto *win : {quick, main}) {
            QVERIFY(item(win, "streamRate"));
            QVERIFY(item(win, "streamRate")->property("text").toString().endsWith("5 Hz"));
        }
        QTRY_VERIFY_WITH_TIMEOUT(session.report()["sample"].toULongLong() > previous, 1500);
        session.setRate(2);
    }

    void sharedRoutes()
    {
        session.setPanelWidth(360);
        QTRY_VERIFY(session.readings().contains("system.helper"));
        QTRY_VERIFY(session.readings().contains("cpu.tctl"));
        QTRY_VERIFY(session.readings().contains("apu.fast.value"));
        const auto readings = session.readings();
        for (const auto &pair : {"stapm", "fast", "slow", "apu", "core", "skin_apu", "skin_dgpu",
                                 "tdc_vdd", "tdc_soc", "edc_vdd", "edc_soc"}) {
            for (const auto &suffix : {"limit", "value"})
                QVERIFY(readings.contains(QString("apu.%1.%2").arg(pair, suffix)));
        }
        for (const auto &id : {"apu.slow_time", "apu.stapm_time", "apu.stt_min",
                               "cpu.core.0.mhz", "cpu.core.0.load", "cpu.core.0.preferred",
                               "igpu.vddgfx", "igpu.vddnb", "igpu.power", "rx.power", "rx.mclk",
                               "rx.cap", "rx.cap_min", "rx.cap_max", "rx.cap_default",
                               "fan.gpu.point8.temp", "fan.cpu.point8.duty", "fan.table",
                               "keyboard.brightness", "keyboard.effect", "keyboard.speed", "keyboard.max_brightness",
                               "asus.panel_od", "asus.gpu_mode", "asus.sag",
                               "system.kernel", "system.ppd", "system.config"})
            QVERIFY2(readings.contains(id), id);

        for (auto *win : {main, quick}) {
            QSet<QString> routed;
            for (int page = 0; page < 6; ++page) {
                QVERIFY(click(win, QString("tab-%1").arg(page)));
                {
                    // Inspect the full route, including values in the cards.
                    auto *button = item(win, "sources");
                    QVERIFY(button);
                    QVERIFY(QMetaObject::invokeMethod(button, "clicked"));
                }
                const auto route = page == 0 && win == quick ? QString("quick") : QString::number(page);
                const auto groups = session.routes().value(route).toList();
                QVERIFY(!groups.isEmpty());
                QSet<QString> seen;
                QTest::qWait(35);
                for (const auto &group : groups) {
                    for (const auto &key : group.toMap().value("keys").toStringList()) {
                        QVERIFY2(!seen.contains(key), qPrintable(key));
                        seen.insert(key);
                        routed.insert(key);
                        const auto field = readings.value(key).toMap();
                        QVERIFY2(!field.value("source").toString().isEmpty(), qPrintable(key));
                        QVERIFY(field.value("age").toLongLong() >= 0);
                        auto *label = item(win, "field-" + key);
                        QVERIFY2(label, qPrintable(key));
                        QVERIFY2(!label->property("text").toString().isEmpty(), qPrintable(key));
                        QVERIFY2(label->mapRectToScene(label->boundingRect()).right() <= win->width() + 1,
                                 qPrintable(key));
                    }
                }
                if (page == 0 && win == quick)
                    QVERIFY(seen.contains("rx.cap_min") && seen.contains("keyboard.brightness"));
                if (page > 0)
                    capture(win, QString("%1-%2").arg(win->objectName()).arg(page));
            }
            for (const auto &key : readings.keys())
                QVERIFY2(routed.contains(key), qPrintable(key));
            qInfo() << win->objectName() << routed.size() << "distinct routed fields";
        }
    }

    void historySurvivesSlowRendering()
    {
        session.setRate(5);
        auto native = [&] { return session.traces().value("cpu.tctl").toList(); };
        QTRY_VERIFY(!native().isEmpty());
        // Start the timed observation on a new publication. A recently
        // opened page can still be showing the previous demand's history.
        const auto prior = native().last().toMap()["ms"].toLongLong();
        QTRY_VERIFY_WITH_TIMEOUT(native().last().toMap()["ms"].toLongLong() > prior, 2500);
        const auto old = native();
        const auto last = old.last().toMap()["ms"].toLongLong();
        // Deliberately block the Qt event loop. Acquisition must continue.
        QThread::msleep(1150);
        QCOMPARE(native(), old);
        QTRY_VERIFY(native().last().toMap()["ms"].toLongLong() > last);
        int fresh = 0;
        qint64 previous = -1;
        for (const auto &point : native()) {
            const auto stamp = point.toMap()["ms"].toLongLong();
            QVERIFY(stamp > previous);
            previous = stamp;
            if (stamp > last)
                ++fresh;
        }
        qInfo() << "After blocking the event loop" << fresh << "new samples in" << previous - last << "ms";
        QVERIFY(fresh >= 3 && fresh <= 8);
        QVERIFY(native().size() <= 120);
        QVERIFY(session.traces().value("apu.fast.value").toList().size() < native().size());
        for (auto *win : {main, quick}) {
            auto *chart = item(win, "thermalHistory");
            QVERIFY(chart);
            QCOMPARE(chart->property("samples").toMap().value("cpu.tctl").toList(), native());
        }
    }

    void sharedAcquisition()
    {
        // Observe actual opens in an isolated tree, independently of the Qt
        // counter. Including closes prevents identical events from coalescing.
        QTemporaryDir root;
        QVERIFY(root.isValid());
        const auto dir = root.filePath("sys/class/hwmon/hwmon4");
        QVERIFY(QDir().mkpath(dir));
        auto put = [](const QString &path, const QByteArray &bytes) {
            QFile file(path);
            QVERIFY(file.open(QIODevice::WriteOnly));
            QCOMPARE(file.write(bytes), bytes.size());
        };
        put(dir + "/name", "k10temp");
        put(dir + "/temp1_label", "Tctl");
        put(dir + "/temp1_input", "41000");
        put(root.filePath("ryzenadj.txt"), "| PPT VALUE FAST | 27 |\n");
        const int fd = inotify_init1(IN_NONBLOCK | IN_CLOEXEC);
        QVERIFY(fd >= 0);
        QFile events;
        QVERIFY(events.open(fd, QIODevice::ReadOnly, QFile::AutoCloseHandle));
        auto watch = [&](const QString &path) {
            return inotify_add_watch(fd, QFile::encodeName(path).constData(),
                                     IN_OPEN | IN_CLOSE | IN_MODIFY);
        };
        const int cpu = watch(dir + "/temp1_input");
        const int apu = watch(root.filePath("ryzenadj.txt"));
        QVERIFY(cpu >= 0 && apu >= 0);
        int opens = 0, reports = 0, writes = 0;
        auto drain = [&] {
            inotify_event event{};
            while (::read(fd, &event, sizeof(event)) == sizeof(event)) {
                if (event.mask & (IN_MODIFY | IN_CLOSE_WRITE | IN_Q_OVERFLOW))
                    ++writes;
                if (event.mask & IN_OPEN) {
                    opens += event.wd == cpu;
                    reports += event.wd == apu;
                }
            }
        };

        Session replay(false, root.path());
        QVERIFY(replay.load());
        replay.showMain();
        QTRY_COMPARE(replay.readings()["cpu.tctl"].toMap()["value"].toDouble(), 41.);
        QTRY_COMPARE(replay.readings()["apu.fast.value"].toMap()["value"].toDouble(), 27.);
        for (int hz : {1, 2, 5}) {
            replay.setRate(hz);
            QTest::qWait(250);
            for (bool both : {false, true}) {
                if (replay.quickWindow()->isVisible() != both)
                    replay.toggleQuick();
                drain();
                const int before = opens;
                const int previousReports = reports;
                QElapsedTimer elapsed;
                elapsed.start();
                QTest::qWait(2100);
                drain();
                const double expected = elapsed.elapsed() * hz / 1000.;
                qInfo() << hz << "Hz" << (both ? "both" : "main") << opens - before << "opens";
                QVERIFY(qAbs(opens - before - expected) <= 1.2);
                QVERIFY(reports - previousReports <= 1);
                QCOMPARE(writes, 0);
            }
        }
        replay.quickWindow()->hide();
        replay.mainWindow()->hide();
        const auto hidden = replay.report();
        QTest::qWait(700);
        QCOMPARE(replay.report(), hidden);
        replay.showMain();
        QTRY_VERIFY(replay.report()["sample"].toULongLong() > hidden["sample"].toULongLong());
        drain();
        QCOMPARE(writes, 0);
    }

    void firmwareAndRefresh()
    {
        QTemporaryDir root;
        QVERIFY(root.isValid());
        const QString asus = "sys/devices/platform/asus-nb-wmi/";
        const QString led = asus + "leds/asus::kbd_backlight/";
        const QString sag = "sys/firmware/efi/efivars/AsusAmdAaSag-00000000-0000-0000-0000-00000000000";
        const QString rx = "sys/bus/pci/devices/0000:03:00.0/";
        const QString igpu = "sys/bus/pci/devices/0000:78:00.0/";
        auto put = [&](const QString &name, const QByteArray &contents) {
            writeFixture(root, name, contents);
        };
        put(asus + "dgpu_disable", "0");
        put(asus + "gpu_mux_mode", "1");
        put(asus + "panel_od", "1");
        put(led + "brightness", "0");
        put(led + "max_brightness", "3");
        put(led + "kbd_rgb_mode", "0 10 0 0 0 1");
        put(sag + "1", QByteArray::fromHex("0700000001"));
        for (const auto &dev : {igpu, rx}) {
            put(dev + "power/runtime_status", "active");
            put(dev + "power_dpm_force_performance_level", "auto");
        }

        Session replay(false, root.path());
        QVERIFY(replay.load());
        replay.setRate(5);
        replay.setPanelWidth(360);
        replay.showMain();
        replay.toggleQuick();
        auto *full = replay.mainWindow();
        auto *panel = replay.quickWindow();
        for (auto *win : {full, panel})
            QVERIFY(click(win, "tab-4"));
        auto text = [&](QQuickWindow *window, const QString &key) {
            auto *row = item(window, "field-" + key);
            return row ? row->property("text").toString() : QString{};
        };
        auto check = [&](const QString &mode, int selected, const QString &bios) {
            for (auto *win : {full, panel}) {
                QTRY_VERIFY_WITH_TIMEOUT(text(win, "asus.gpu_mode").startsWith(mode), 1800);
                QTRY_VERIFY_WITH_TIMEOUT(text(win, "asus.sag").startsWith(bios), 1800);
                auto *modes = item(win, "gpuMode");
                QVERIFY(modes && modes->isEnabled() == (selected >= 0));
                QVERIFY(!item(win, "applyMode")->isEnabled());
                QCOMPARE(modes->property("selection").toInt(), selected);
                QCOMPARE(text(win, "asus.panel_od"), "On (1)");
            }
        };
        check("Hybrid", 1, "On");
        QCOMPARE(text(panel, "keyboard.brightness"), "Off (0)");
        QCOMPARE(text(full, "keyboard.effect"), "Strobing (10)");
        QCOMPARE(text(full, "keyboard.speed"), "Medium (1)");
        capture(panel, "asus-readback");
        QVERIFY(press(full, "gpuMode-2"));
        QVERIFY(replay.modePreview().contains("restart"));

        put(asus + "dgpu_disable", "1");
        put(sag + "1", QByteArray::fromHex("ff01010000"));
        QVERIFY(click(panel, "refresh"));
        check("Integrated", 0, "Off");
        QVERIFY(replay.modePreview().isEmpty());
        put(asus + "gpu_mux_mode", "0");
        put(sag + "2", QByteArray::fromHex("0700000001"));
        QVERIFY(click(full, "refresh"));
        check("Unknown", -1, "Unknown");
        QVERIFY(text(panel, "asus.gpu_mode").contains("stale"));
        QVERIFY(QFile::remove(root.filePath(sag + "2")));
        put(sag + "1", QByteArray::fromHex("0700000002"));
        put(asus + "dgpu_disable", "0");
        QVERIFY(click(full, "refresh"));
        check("Ultimate", 2, "Unknown");
        QVERIFY(QFile::remove(root.filePath(asus + "gpu_mux_mode")));
        put(sag + "1", QByteArray::fromHex("0700000001"));
        QVERIFY(click(panel, "refresh"));
        check("Unknown", -1, "On");
        put(asus + "gpu_mux_mode", "1");
        put(sag + "1", QByteArray::fromHex("07000000"));
        QVERIFY(click(full, "refresh"));
        check("Hybrid", 1, "Unknown");

        // One explicit next-tick graphics refresh reaches both devices and
        // consumers. Neither a local edit nor a new feed is needed.
        for (auto *win : {full, panel}) {
            QVERIFY(click(win, "tab-2"));
            QCOMPARE(text(win, "rx.mode"), "auto");
            QVERIFY(!item(win, "rx-cap")->isEnabled());
            QVERIFY(item(win, "rx-mode")->isEnabled());
            QCOMPARE(text(win, "igpu.mode"), "auto");
            QVERIFY(!item(win, "field-asus.gpu_mode"));
        }
        put(igpu + "power_dpm_force_performance_level", "low");
        put(rx + "power_dpm_force_performance_level", "high");
        QVERIFY(click(panel, "refresh"));
        for (auto *win : {full, panel}) {
            QTRY_COMPARE_WITH_TIMEOUT(text(win, "rx.mode"), "high", 1500);
            QCOMPARE(text(win, "igpu.mode"), "low");
        }
    }

    void missingStaleAndRecovery()
    {
        QTemporaryDir root;
        QVERIFY(root.isValid());
        const QString asus = "sys/devices/platform/asus-nb-wmi/";
        const QString fans = asus + "hwmon/hwmon7/";
        const QString rx = "sys/bus/pci/devices/0000:03:00.0/";
        const QString igpu = "sys/bus/pci/devices/0000:78:00.0/";
        const QString gpu = rx + "hwmon/hwmon3/";
        const QString apu = igpu + "hwmon/hwmon9/";
        const QString cpu = "sys/class/hwmon/hwmon4/";
        auto put = [&](const QString &name, const QByteArray &contents) {
            writeFixture(root, name, contents);
        };
        put("sys/class/hwmon/hwmon5/name", "nvme");
        put("sys/class/hwmon/hwmon5/temp1_label", "Composite");
        put("sys/class/hwmon/hwmon5/temp1_input", "46750");
        put(cpu + "name", "k10temp");
        put(cpu + "temp1_label", "Tctl");
        put(cpu + "temp1_input", "95500");
        put(fans + "fan1_label", "cpu_fan");
        put(fans + "fan2_label", "gpu_fan");
        put(fans + "fan1_input", "0");
        put(fans + "fan2_input", "3100");
        put(igpu + "power/runtime_status", "active");
        put(rx + "power/runtime_status", "active");
        for (const auto &dir : {gpu, apu}) {
            put(dir + "name", "amdgpu");
            put(dir + "temp1_label", "edge");
            put(dir + "power1_label", "PPT");
        }
        put(apu + "temp1_input", "24500");
        put(gpu + "temp1_input", "104500");
        put(apu + "power1_input", "23000000");
        put(gpu + "power1_average", "7000000");
        put(gpu + "power1_cap", "105000000");
        put(gpu + "power1_cap_min", "100000000");
        put(gpu + "power1_cap_max", "120000000");
        put("sys/class/dmi/id/board_name", "FA617NT");
        put("sys/bus/platform/drivers/amd-pmf/AMDI0102:00", "");
        put("sys/kernel/ryzen_smu_drv/pm_table_version", QByteArray::fromHex("05004500"));
        put("sys/kernel/debug/amd_pmf/current_power_limits", "spl:174000 stt_min:145125 stt[APU]:53");
        put("ryzenadj.txt", "CPU Family: Rembrandt\nPM Table Version: 450005\n"
            "| PPT VALUE FAST | 35.75 |\n| PPT VALUE APU | 13.25 |\n| STAPM LIMIT | 174 |\n"
            "PM Table Dump of Version: 450005\n| 0x0A80 | 0x42700000 |\n| 0x0A84 | 0x41000000 |\n");
        put(asus + "gpu_mux_mode", "1");
        put(asus + "dgpu_disable", "0");
        put("services/helper", "Offline");

        Session replay(false, root.path());
        QVERIFY(replay.load());
        replay.setRate(5);
        replay.showMain();
        replay.toggleQuick();
        auto field = [&](const QString &key) { return replay.readings().value(key).toMap(); };
        auto value = [&](const QString &key) { return field(key).value("value"); };
        auto trace = [&](const QString &key) { return replay.traces().value(key).toList(); };
        QTRY_COMPARE(value("cpu.tctl").toDouble(), 95.5);
        QTRY_COMPARE(value("apu.fast.value").toDouble(), 35.75);
        QCOMPARE(value("aux.hwmon5.temp1").toDouble(), 46.75);
        for (auto *win : {replay.mainWindow(), replay.quickWindow()}) {
            QTRY_VERIFY(item(win, "field-aux.hwmon5.temp1"));
            QCOMPARE(item(win, "field-aux.hwmon5.temp1")->property("text").toString(), "46.75 °C");
        }
        QCOMPARE(value("apu.stapm_time").toDouble(), 60.);
        QCOMPARE(value("apu.slow_time").toDouble(), 8.);
        QCOMPARE(value("apu.stt_min").toDouble(), 145.125);
        QCOMPARE(value("cpu.package").toDouble(), 23.);
        QCOMPARE(value("apu.apu.value").toDouble(), 13.25);
        QCOMPARE(value("rx.power").toDouble(), 7.);
        QCOMPARE(value("rx.cap_min").toDouble(), 100.);
        QCOMPARE(value("rx.cap_max").toDouble(), 120.);
        QCOMPARE(value("apu.stapm.limit").toDouble(), 174.);
        QVERIFY(!value("apu.stapm.value").isValid());
        QTRY_VERIFY(trace("cpu.tctl").size() >= 2);
        for (auto *win : {replay.mainWindow(), replay.quickWindow()}) {
            auto *chart = item(win, "thermalHistory");
            QVERIFY(chart);
            QVERIFY(chart->property("axisLow").isValid());
            QVERIFY(chart->property("axisLow").toDouble() <= 24.5);
            QVERIFY(chart->property("axisHigh").toDouble() >= 104.5);
            QCOMPARE(item(win, "plot-cpu.tctl")->property("text").toString(), "95.5 °C");
            QVERIFY(item(win, "summary-fan.cpu.rpm")->property("text").toString().contains("Stopped · 0 RPM"));
            capture(win, "range-" + win->objectName());
        }

        QVERIFY(QFile::remove(root.filePath("sys/class/hwmon/hwmon5/temp1_input")));
        QVERIFY(QFile::remove(root.filePath(gpu + "power1_cap_max")));
        QVERIFY(QFile::remove(root.filePath(fans + "fan2_input")));
        QVERIFY(QFile::remove(root.filePath("ryzenadj.txt")));
        put(cpu + "temp1_input", "52000");
        QTRY_VERIFY(!value("rx.cap_max").isValid());
        QTRY_VERIFY(!value("fan.gpu.rpm").isValid());
        QTRY_COMPARE(value("cpu.tctl").toDouble(), 52.);
        QVERIFY(!field("rx.cap_max").value("error").toString().isEmpty());
        QTRY_VERIFY(!item(replay.mainWindow(), "field-aux.hwmon5.temp1"));
        QTRY_VERIFY(!item(replay.quickWindow(), "field-aux.hwmon5.temp1"));
        auto *reason = item(replay.mainWindow(), "error-fan.gpu.rpm");
        QVERIFY(reason && reason->isVisible() && !reason->property("text").toString().isEmpty());
        QCOMPARE(value("rx.power").toDouble(), 7.);
        QCOMPARE(value("rx.cap_min").toDouble(), 100.);
        QCOMPARE(value("rx.cap").toDouble(), 105.);
        QCOMPARE(field("fan.gpu.rpm").value("peak").toDouble(), 3100.);
        QVERIFY(field("fan.gpu.rpm").value("stale").toBool());
        QVERIFY(field("fan.gpu.rpm").value("lastGood").toLongLong() >= 0);
        put(rx + "power/runtime_status", "suspended");
        QTRY_COMPARE(value("rx.status").toString(), "suspended");
        QVERIFY(!value("rx.edge").isValid());
        QVERIFY(!value("rx.power").isValid());
        QVERIFY(!trace("rx.edge").last().toMap().contains("value"));
        QCOMPARE(trace("igpu.edge").last().toMap()["value"].toDouble(), 24.5);
        QVERIFY(item(replay.mainWindow(), "thermalHistory")->property("axisHigh").toDouble() >= 104.5);
        QTRY_VERIFY_WITH_TIMEOUT(replay.report()["apuStale"].toBool(), 5500);
        QVERIFY(!value("apu.fast.value").isValid());
        QCOMPARE(value("apu.stt_min").toDouble(), 145.125);
        QVERIFY(!value("apu.stapm_time").isValid());
        QVERIFY(!trace("apu.fast.value").last().toMap().contains("value"));
        QVERIFY(click(replay.quickWindow(), "tab-2"));
        QVERIFY(item(replay.quickWindow(), "field-rx.edge")->property("text").toString().contains("Unavailable"));
        QVERIFY(click(replay.mainWindow(), "tab-3"));
        QVERIFY(item(replay.mainWindow(), "field-fan.gpu.rpm")->property("text").toString().contains("stale"));
        put(rx + "power/runtime_status", "active");
        put(fans + "fan2_input", "2500");
        put(gpu + "power1_cap_max", "115000000");
        put("ryzenadj.txt", "| PPT VALUE FAST | 11 |\n");
        QVERIFY(click(replay.mainWindow(), "tab-0"));
        QTRY_COMPARE(value("rx.cap_max").toDouble(), 115.);
        QTRY_COMPARE(value("fan.gpu.rpm").toDouble(), 2500.);
        QCOMPARE(field("fan.gpu.rpm").value("peak").toDouble(), 3100.);
        QVERIFY(!field("fan.gpu.rpm").value("stale").toBool());
        QTRY_COMPARE_WITH_TIMEOUT(value("apu.fast.value").toDouble(), 11., 5500);
        QVERIFY(!replay.report()["apuStale"].toBool());
        QVERIFY(!value("apu.apu.value").isValid());
    }

    void scaleAndOpacity()
    {
        session.setPanelWidth(360);
        session.setPanelHeight(400);
        auto *panel = item(quick, "surface");
        auto *full = item(main, "surface");
        QVERIFY(panel && full);
        for (const int alpha : {100, 50, 97}) {
            session.setAlpha(alpha);
            QTRY_VERIFY(qAbs(panel->opacity() - alpha / 100.0) < 0.001);
            QCOMPARE(full->opacity(), 1.0);
            const auto image = quick->grabWindow();
            QVERIFY(!image.isNull());
            QCOMPARE(image.width(), qRound(quick->width() * quick->devicePixelRatio()));
            QCOMPARE(image.height(), qRound(quick->height() * quick->devicePixelRatio()));
            if (image.hasAlphaChannel())
                QVERIFY(qAbs(image.pixelColor(5, image.height() / 2).alpha() - qRound(alpha * 2.55)) <= 2);
        }
        qInfo() << "Quick device pixel ratio" << quick->devicePixelRatio();
        QVERIFY(!session.placementAvailable());
        QVERIFY(!session.shortcutAvailable());
        session.editShortcut();
        QCOMPARE(session.shortcut(), "Unassigned");
    }

    void draftBoundaries()
    {
        session.setProfile(2);
        session.setProfile(-1);
        session.setProfile(3);
        QCOMPARE(session.profile(), 2);
        session.setBrightness(-4);
        QCOMPARE(session.brightness(), 0);
        session.setBrightness(4);
        QCOMPARE(session.brightness(), 3);
        QVERIFY(click(quick, "tab-4"));
        auto *preview = item(quick, "brightnessDraft");
        QVERIFY(preview);
        QVERIFY(preview->property("text").toString().contains("3 / 3"));
        session.setBrightness(1);
        QVERIFY(preview->property("text").toString().contains("1 / 3"));
        QVERIFY(click(quick, "tab-0"));
        QVERIFY(item(quick, "brightness-1")->property("selected").toBool());
    }

    void compactGeometry()
    {
        QTRY_COMPARE(quick->width(), 560);
        QTRY_VERIFY(item(quick, "pageScroll")->property("contentHeight").toReal() <= 950);
        QVERIFY(click(quick, "tab-5"));
        QTRY_VERIFY(item(quick, "pageScroll")->property("contentHeight").toReal() < 650);
        QVERIFY(!item(quick, "profile-name"));
        session.setMargin(64);
        const auto area = quick->screen()->availableGeometry();
        const int gap = qMin(64, qMin(area.width(), area.height()) / 25);
        QCOMPARE(session.property("panelGeometry").toMap()["gap"].toInt(), gap);
        session.setMargin(16);
        QVERIFY(click(quick, "tab-0"));
        session.setPanelHeight(400);
        for (const int width : {360, 560, 640}) {
            session.setPanelWidth(width);
            QTRY_COMPARE(quick->width(), width);
            QTRY_COMPARE(quick->height(), 400);
            QTest::qWait(40);
            auto *scroll = item(quick, "pageScroll");
            QVERIFY(scroll);
            auto *legend = item(quick, "legend-apu.fast.value");
            QVERIFY(legend);
            const auto right = legend->mapRectToScene(legend->boundingRect()).right();
            QVERIFY(right <= width - 12);
            if (width == 360)
                QCOMPARE(legend->property("text").toString(), "PPT fast");
            QVERIFY(scroll->property("contentHeight").toReal() > scroll->height());
            auto *tab = item(quick, "tab-5");
            QVERIFY(tab);
            const auto rect = tab->mapRectToScene(tab->boundingRect());
            QVERIFY(rect.right() <= width && rect.bottom() <= scroll->y() + 1);
            QVERIFY(click(quick, "tab-5"));
            QTRY_VERIFY(item(quick, "sampling-slider"));
            QVERIFY(click(quick, "tab-0"));
        }
        session.setPanelWidth(360);
        session.setPanelHeight(390); // Screen
        QCOMPARE(quick->height(), quick->screen()->availableGeometry().height() - 32);
        capture(quick, "quick-narrow");
        session.setPanelWidth(560);
        capture(quick, "quick");
    }


    void savedProfiles()
    {
        QTemporaryDir temp;
        QVERIFY(temp.isValid());
        const auto path = temp.filePath("settings/profiles.json");
        Profiles book(path);
        QVERIFY(!book.erase());
        QVERIFY(!book.rename("Renamed"));
        QVERIFY(!book.create("BALANCED", false));
        QVERIFY(book.create("Custom", false));
        QCOMPARE(book.active(), 1);
        QCOMPARE(book.selected(), 3);
        QVERIFY(book.rename("Travel"));
        book.activate(3);
        book.edit("cpu", "epp", "power");
        book.edit("power", "fast", "42.5");
        book.edit("0000:03:00.0", "cap", "99");
        book.edit("0000:78:00.0", "cap", "99"); // no 680M cap
        book.edit("os", "mode", "performance");
        QVERIFY(book.save("0000:03:00.0"));
        QCOMPARE(book.saved().size(), 1);
        QVERIFY(!book.drafts().contains("0000:78:00.0"));
        QVERIFY(!book.drafts().contains("os"));
        QVERIFY(book.save("cpu"));
        book.reset("cpu", false);
        book.edit("cpu", "governor", "performance");
        QVERIFY(book.save("cpu"));
        QCOMPARE(book.saved()["cpu"].toMap()["epp"].toString(), "power");
        QVERIFY(book.makeDefault());
        QVERIFY(book.create("Copy", true));
        QCOMPARE(book.active(), 3);
        QCOMPARE(book.saved(), book.current());
        const auto before = book.drafts();
        QVERIFY(book.clear("0000:03:00.0", "cap"));
        QCOMPARE(book.drafts(), before);
        QCOMPARE(book.current().size(), 2);
        QCOMPARE(book.saved().size(), 1);
        QVERIFY(book.undo());
        QVERIFY(book.clear("", ""));
        QVERIFY(book.saved().isEmpty());
        book.activate(4);
        QVERIFY(!book.drafts().contains("power"));
        book.activate(3);
        QCOMPARE(book.drafts(), before);

        Profiles loaded(path);
        QCOMPARE(loaded.active(), 3);
        QCOMPARE(loaded.names().at(3), "Travel");
        QCOMPARE(loaded.current(), book.current());
        QVERIFY(!loaded.drafts().contains("power"));
        loaded.select(4);
        QVERIFY(loaded.saved().isEmpty());
        QVERIFY(loaded.erase());
        QVERIFY(loaded.erase());
        QCOMPARE(loaded.fallback(), 1);
        QCOMPARE(loaded.active(), 1);
        writeFixture(temp, "settings/profiles.json", "invalid json");
        Profiles damaged(path);
        QVERIFY(!damaged.create("Overwrite", false));
        QFile f(path);
        QVERIFY(f.open(QIODevice::ReadOnly));
        QCOMPARE(f.readAll(), "invalid json");
    }

    void sharedEditors()
    {
        auto *book = session.book();
        QVERIFY(book->path().isEmpty());
        QVERIFY(!item(main, "retry")->isEnabled());
        QVERIFY(!item(quick, "os-mode-0")->isEnabled());
        main->resize(1220, 960);
        for (auto *win : {main, quick})
            QVERIFY(click(win, "tab-1"));
        QTRY_COMPARE(item(main, "powerGrid")->property("columns").toInt(), 5);
        QVERIFY(item(quick, "powerGrid")->property("columns").toInt() < 5);
        QVERIFY(!item(main, "cpu-apply")->isEnabled());
        QVERIFY(!item(quick, "power-apply")->isEnabled());
        QTRY_COMPARE_WITH_TIMEOUT(item(quick, "cpu-boost")->property("selection").toInt(), 1, 2500);
        QVERIFY(press(quick, "cpu-boost-0"));
        QVERIFY(press(main, "cpu-boost-1"));
        QVERIFY(!item(quick, "cpu-save")->isEnabled());
        QVERIFY(!book->drafts().contains("cpu"));
        book->edit("cpu", "epp", "191");
        QVERIFY(press(quick, "governor-0"));
        QVERIFY(!item(main, "epp")->isEnabled());
        QVERIFY(press(quick, "governor-1"));
        QCOMPARE(item(main, "customEpp")->property("text").toString(), "191");
        QVERIFY(press(quick, "cpu-reset"));
        QVERIFY(press(quick, "cpu-boost-0"));
        QCOMPARE(item(main, "cpu-boost")->property("selection").toInt(), 0);
        auto *fast = item(main, "request-fast");
        QVERIFY(fast);
        main->requestActivate();
        fast->forceActiveFocus();
        QTRY_VERIFY(fast->hasActiveFocus());
        QTest::keyClick(main, Qt::Key_4);
        QTest::keyClick(main, Qt::Key_7);
        const auto previous = session.report()["sample"].toULongLong();
        QTRY_VERIFY_WITH_TIMEOUT(session.report()["sample"].toULongLong() > previous, 2000);
        QVERIFY(fast->hasActiveFocus());
        QCOMPARE(item(quick, "request-fast")->property("text").toString(), "47");
        QVERIFY(press(quick, "power-save"));
        QVERIFY(!book->current().contains("cpu"));
        QVERIFY(press(main, "power-reset"));
        QCOMPARE(item(quick, "request-fast")->property("text").toString(), "");
        QVERIFY(book->drafts().contains("cpu"));
        QVERIFY(press(main, "cpu-reset"));
        QVERIFY(!book->drafts().contains("cpu"));
        book->edit("power", "fast", "47.1234");
        QVERIFY(!item(quick, "power-save")->isEnabled());
        book->reset("power", true);
        QCOMPARE(fast->property("text").toString(), "47");

        for (auto *win : {main, quick})
            QVERIFY(click(win, "tab-2"));
        for (const auto &id : {"igpu-mode", "rx-mode"}) {
            auto *box = item(quick, id);
            QVERIFY(box && box->isEnabled());
            QCOMPARE(box->property("count").toInt(), 8);
        }
        QVERIFY(press(main, "rx-details"));
        QVERIFY(item(main, "field-rx.smartshift_apu"));
        QVERIFY(!item(quick, "field-rx.smartshift_apu"));
        QVERIFY(!item(quick, "igpu-clocks")->isVisible());
        QVERIFY(press(quick, "device-0"));
        QVERIFY(!item(quick, "rx-mode")->isVisible());
        QVERIFY(press(quick, "igpu-clocks"));
        QVERIFY(item(quick, "field-igpu.pp_od_clk_voltage"));
        QVERIFY(press(quick, "device-1"));
        QVERIFY(press(main, "rx-thresholds"));
        QVERIFY(item(main, "field-rx.junction.crit_hyst"));
        const QString pci = "0000:03:00.0";
        for (const auto &bad : {"121", "89", "100.3", "-94"}) {
            book->edit(pci, "cap", bad);
            QVERIFY(!item(quick, pci + "-save")->isEnabled());
            QVERIFY(item(quick, "rx-mode")->isEnabled());
        }
        book->edit(pci, "cap", "105");
        QVERIFY(press(main, pci + "-save"));
        QCOMPARE(book->current()[pci].toMap().size(), 1);
        QVERIFY(!book->current().contains("0000:78:00.0"));
        book->edit(pci, "cap", "125");
        book->edit(pci, "mode", "low");
        QVERIFY(press(quick, pci + "-save"));
        QCOMPARE(book->current()[pci].toMap()["cap"].toString(), "105");
        QCOMPARE(book->current()[pci].toMap()["mode"].toString(), "low");
        QCOMPARE(book->drafts()[pci].toMap()["cap"].toString(), "125");
        QVERIFY(!item(quick, pci + "-save")->isEnabled());
        QVERIFY(press(main, pci + "-reset"));
        book->edit(pci, "cap", "");
        QVERIFY(!item(main, pci + "-save")->isEnabled());
        book->edit(pci, "mode", "");
        book->edit(pci, "cap", "106");
        QVERIFY(press(quick, pci + "-save"));
        QCOMPARE(book->current()[pci].toMap()["mode"].toString(), "low");
        QVERIFY(press(main, "clear-" + pci + "-cap"));
        QVERIFY(!book->current()[pci].toMap().contains("cap"));
        QVERIFY(press(quick, "undo-profile"));
        QCOMPARE(book->current()[pci].toMap()["cap"].toString(), "106");
        book->edit(pci, "cap", "108");
        QVERIFY(press(quick, pci + "-reset"));
        QCOMPARE(item(main, "rx-cap")->property("text").toString(), "106");

        for (auto *win : {main, quick})
            QVERIFY(click(win, "tab-4"));
        QVERIFY(press(quick, "gpuMode-0"));
        QVERIFY(session.modePreview().contains("interrupts"));
        QCOMPARE(item(main, "transition")->property("text").toString(), session.modePreview());
        QCOMPARE(item(main, "gpuMode")->property("selection").toInt(), 1);
        QVERIFY(press(main, "cancelMode"));
        QVERIFY(session.modePreview().isEmpty());
        QVERIFY(press(quick, "speed-1"));
        QVERIFY(press(main, "effect-2"));
        QVERIFY(press(quick, "light-0"));
        QVERIFY(press(main, "keyboard-save"));
        const auto lighting = book->current()["keyboard"].toMap();
        QCOMPARE(lighting["brightness"].toInt(), 0);
        QCOMPARE(lighting["effect"].toInt(), 10);
        QCOMPARE(lighting["speed"].toInt(), 1);

        for (auto *win : {main, quick})
            QVERIFY(click(win, "tab-5"));
        QVERIFY(press(main, "recheck"));
        QTRY_VERIFY_WITH_TIMEOUT(item(main, "recheck")->isEnabled(), 2400);
        QVERIFY(press(quick, "clear-power-fast"));
        QVERIFY(!item(main, "clear-power-fast"));
        QCOMPARE(book->drafts()["power"].toMap()["fast"].toString(), "47");
        QVERIFY(press(main, "undo-profile"));
        QVERIFY(item(quick, "clear-power-fast"));
        auto *name = item(main, "profile-name");
        QVERIFY(name && name->setProperty("text", "Desk"));
        QVERIFY(press(main, "copy-profile"));
        QCOMPARE(book->active(), 1);
        QCOMPARE(item(quick, "active-profile")->property("currentIndex").toInt(), 1);
        QCOMPARE(item(main, "inspect")->property("currentIndex").toInt(), 3);
        QVERIFY(press(main, "activate-profile"));
        QCOMPARE(item(quick, "active-profile")->property("currentIndex").toInt(), 3);
        QCOMPARE(session.profile(), 3);
        QVERIFY(click(main, "tab-0"));
        QVERIFY(item(main, "profile-1") && !item(main, "profile-1")->property("selected").toBool());
        QVERIFY(book->erase());
        QCOMPARE(session.profile(), 1);
        main->resize(1000, 720);
    }

    void curveGestures()
    {
        main->resize(1180, 960);
        for (auto *win : {main, quick})
            QVERIFY(click(win, "tab-3"));
        auto *book = session.book();
        QVERIFY(!item(quick, "preset-0")->isVisible());
        QVERIFY(!item(main, "curvePlot")->isEnabled());
        QVERIFY(!book->current().contains("fan.cpu"));
        QVERIFY(press(main, "fan-mode-1"));
        QVERIFY(press(quick, "preset-0"));
        auto curve = [book](const QString &group) {
            return book->current()[group].toMap()["curve"].toList();
        };
        const auto before = curve("fan.cpu");
        QCOMPARE(before.size(), 8);
        QCOMPARE(before.first().toList().at(0).toInt(), 30);
        QVERIFY(press(quick, "preset-2"));
        QVERIFY(curve("fan.cpu") != before);
        QVERIFY(press(main, "undo-curve"));
        QCOMPARE(curve("fan.cpu"), before);
        QVERIFY(!item(quick, "undo-curve")->isEnabled());
        QVERIFY(press(quick, "fan-mode-0"));
        QVERIFY(!item(main, "preset-2")->isEnabled());
        QVERIFY(!book->setCurve("fan.cpu", before));
        QVERIFY(press(main, "fan-mode-1"));
        QCOMPARE(curve("fan.cpu"), before);
        QVERIFY(press(quick, "fan-1"));
        QVERIFY(press(quick, "fan-mode-1"));
        QVERIFY(press(quick, "preset-2"));
        const auto other = curve("fan.gpu");
        QCOMPARE(other.size(), 8);
        QVERIFY(other != before);
        auto *plot = item(main, "curvePlot");
        QVERIFY(plot);
        QTRY_VERIFY(plot->width() > 600);
        auto position = [plot](double t, double duty) {
            const auto x = plot->property("xOrigin").toDouble() + plot->property("w").toDouble()*t/100;
            const auto y = plot->property("yOrigin").toDouble() + plot->property("h").toDouble()*(100-duty)/100;
            return plot->mapToScene({x, y}).toPoint();
        };
        const auto start = position(30, 20), end = position(97, 100);
        QTest::mousePress(main, Qt::LeftButton, Qt::NoModifier, start);
        QTest::mouseMove(main, end, 20);
        QCOMPARE(curve("fan.cpu"), before);
        QTest::mouseRelease(main, Qt::LeftButton, Qt::NoModifier, end);
        const auto updated = curve("fan.cpu");
        QCOMPARE(updated.size(), 8);
        for (int i = 0; i < 8; ++i) {
            QCOMPARE(updated[i].toList().at(0).toInt(), 93+i);
            QCOMPARE(updated[i].toList().at(1).toInt(), 100);
        }
        QCOMPARE(curve("fan.gpu"), other);
        QCOMPARE(session.readings()["fan.cpu.mode"].toMap()["value"].toString(), "Auto (2)");
        QVERIFY(click(quick, "tab-5"));
        QVERIFY(press(quick, "clear-fan.cpu-curve"));
        QVERIFY(!book->current().contains("fan.cpu"));
        QVERIFY(book->drafts().contains("fan.cpu"));
        QVERIFY(press(quick, "undo-profile"));
        QCOMPARE(curve("fan.cpu"), updated);
        main->resize(1000, 720);
    }

    void launcherQueue()
    {
        // A second process may reach /Launcher before QML has finished loading.
        Launcher launcher;
        main->hide();
        quick->hide();
        launcher.ToggleQuick();
        QVERIFY(!quick->isVisible());
        launcher.start(session, false);
        QVERIFY(main->isVisible() && quick->isVisible());
        launcher.ToggleQuick();
        QVERIFY(!quick->isVisible());
        main->hide();
        launcher.ShowMain();
        QVERIFY(main->isVisible());
    }

    void lifecycleWithoutTray()
    {
        main->close();
        QVERIFY(!main->isVisible() && quick->isVisible());
        session.activateTray(QSystemTrayIcon::MiddleClick);
        QVERIFY(main->isVisible());
        main->close();
        quick->close();
        QVERIFY(!quick->isVisible() && main->isVisible());
        session.activateTray(QSystemTrayIcon::Trigger);
        QVERIFY(quick->isVisible());
        session.activateTray(QSystemTrayIcon::Trigger);
        QVERIFY(!quick->isVisible());
    }
};

int main(int argc, char **argv)
{
    QTemporaryDir settings;
    if (!settings.isValid()) return 1;
    qputenv("XDG_CONFIG_HOME", settings.path().toUtf8());
    QApplication app(argc, argv);
    app.setQuitOnLastWindowClosed(false);
    app.setWindowIcon(QIcon(":/resources/omaasus.svg"));
    Smoke suite;
    return QTest::qExec(&suite, argc, argv);
}

#include "smoke.moc"
