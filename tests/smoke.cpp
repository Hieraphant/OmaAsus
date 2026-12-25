#include "launcher.h"
#include <QApplication>
#include <QQuickItem>
#include <QQuickWindow>
#include <QScreen>
#include <QDir>
#include <QSaveFile>
#include <QTemporaryDir>
#include <QThread>
#include <QTest>
#include <sys/inotify.h>
#include <unistd.h>

static QQuickItem *findItem(QQuickItem *parent, const QString &name)
{
    if (parent->objectName() == name)
        return parent;
    for (auto *child : parent->childItems())
        if (auto *found = findItem(child, name))
            return found;
    return nullptr;
}

static QQuickItem *item(QQuickWindow *window, const QString &name)
{
    return findItem(window->contentItem(), name);
}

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
        for (auto *win : {quick, main}) {
            QVERIFY(item(win, "brightness-value"));
            QCOMPARE(item(win, "brightness-value")->property("text").toString(), QString("3 / 3"));
        }
        auto *slider = item(main, "brightness-slider");
        QVERIFY(slider);
        main->requestActivate();
        QTRY_VERIFY_WITH_TIMEOUT(main->isActive(), 1500);
        slider->forceActiveFocus();
        QTRY_VERIFY_WITH_TIMEOUT(slider->hasActiveFocus(), 1500);
        QTest::keyClick(main, Qt::Key_Left);
        QTRY_COMPARE_WITH_TIMEOUT(session.brightness(), 2, 1000);
        QCOMPARE(item(quick, "brightness-value")->property("text").toString(), QString("2 / 3"));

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
                if (page == 0) {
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
                QVERIFY(modes && !modes->isEnabled());
                QCOMPARE(modes->property("selection").toInt(), selected);
                QCOMPARE(text(win, "asus.panel_od"), "On (1)");
            }
        };
        check("Hybrid", 1, "On");
        QCOMPARE(text(panel, "keyboard.brightness"), "Off (0)");
        QCOMPARE(text(full, "keyboard.effect"), "Strobing (10)");
        QCOMPARE(text(full, "keyboard.speed"), "Medium (1)");
        capture(panel, "asus-readback");

        put(asus + "dgpu_disable", "1");
        put(sag + "1", QByteArray::fromHex("ff01010000"));
        QVERIFY(click(panel, "refresh"));
        check("Integrated", 0, "Off");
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
        QCOMPARE(item(main, "brightness-value")->property("text").toString(), "1 / 3");
    }

    void compactGeometry()
    {
        session.setPanelHeight(400);
        for (const int width : {360, 560, 640}) {
            session.setPanelWidth(width);
            QTRY_COMPARE(quick->width(), width);
            QTRY_COMPARE(quick->height(), 400);
            QTest::qWait(40);
            auto *scroll = item(quick, "pageScroll");
            QVERIFY(scroll);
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
    QApplication app(argc, argv);
    app.setQuitOnLastWindowClosed(false);
    app.setWindowIcon(QIcon(":/resources/omaasus.svg"));
    Smoke suite;
    return QTest::qExec(&suite, argc, argv);
}

#include "smoke.moc"
