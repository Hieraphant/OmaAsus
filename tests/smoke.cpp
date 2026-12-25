#include "launcher.h"
#include <QApplication>
#include <QQuickItem>
#include <QQuickWindow>
#include <QScreen>
#include <QSignalSpy>
#include <QTest>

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
        QSignalSpy ticks(&session, &Session::sampled);
        const auto previous = session.sample();
        session.toggleQuick();
        session.toggleQuick();
        QCOMPARE(session.sample(), previous);
        QCOMPARE(ticks.count(), 0);
        session.setRate(5);
        for (auto *win : {quick, main}) {
            QVERIFY(item(win, "streamRate"));
            QVERIFY(item(win, "streamRate")->property("text").toString().endsWith("5 Hz"));
        }
        QTRY_VERIFY_WITH_TIMEOUT(ticks.count() > 0, 1200);
        QCOMPARE(session.history().size(), 60);
        QVERIFY(session.sample()["ms"].toLongLong() > previous["ms"].toLongLong());
        session.setRate(2);
    }

    void missingStaleAndRecovery()
    {
        session.setRate(1);
        const auto before = session.sample();
        const auto stamp = before.value("ms").toLongLong();
        const QString oldPower = QString::number(before.value("packageW").toInt());
        session.publish(stamp + 1, {{"cpu", 48}, {"igpu", 41}, {"cpuRpm", 0}, {"rxW", 7}},
                        {"packageW"}, "Package refresh failed");
        QVERIFY(!session.history().last().toMap().contains("packageW"));
        for (auto *window : {main, quick}) {
            const QMap<QString, QString> expected{
                {"cpuRpm", "0 RPM"}, {"gpuRpm", "Unavailable"}, {"rxW", "7 W"},
                {"packageW", oldPower + " W · stale"}, {"refreshError", "Package refresh failed"},
                {"temperature-igpu", "41 °C"}, {"temperature-dgpu", "Unavailable"}};
            for (auto it = expected.cbegin(); it != expected.cend(); ++it) {
                auto *field = item(window, it.key());
                QVERIFY2(field, qPrintable(it.key()));
                QCOMPARE(field->property("text").toString(), it.value());
            }
        }
        const auto times = session.sample().value("times").toMap();
        QCOMPARE(times.value("packageW").toLongLong(), stamp);
        QCOMPARE(times.value("rxW").toLongLong(), stamp + 1);
        QVERIFY(!times.contains("gpuRpm"));
        const auto history = session.history();
        const auto current = session.sample();
        session.publish(stamp, {{"rxW", 999}});
        session.publish(stamp + 1, {{"rxW", 888}});
        QCOMPARE(session.sample(), current);
        session.publish(stamp + 2, {}, {"cpu", "igpu", "rxW"}, "No fresh sample");
        QCOMPARE(session.history(), history);
        QCOMPARE(item(main, "rxW")->property("text").toString(), "7 W · stale");
        QVERIFY(click(quick, "tab-2"));
        auto *preview = item(quick, "preview");
        QVERIFY(preview);
        QVERIFY(preview->property("text").toString().contains("41 °C · stale"));
        QVERIFY(preview->property("text").toString().contains("RX 7700S     Unavailable"));
        session.setRate(5);
        QTRY_VERIFY_WITH_TIMEOUT(session.sample().value("error").toString().isEmpty(), 1500);
        QVERIFY(item(main, "packageW")->property("text").toString().endsWith(" W"));
        QVERIFY(!preview->property("text").toString().contains("Unavailable"));
        QCOMPARE(session.history().size(), 60);
    }

    void navigateDuringFailure()
    {
        // A separate simulated timeline keeps the periodic timer from replacing
        // the outage while either window is navigating, even on a slow builder.
        Session fault;
        QVERIFY(fault.load());
        fault.showMain();
        fault.toggleQuick();
        const auto t = fault.sample().value("ms").toLongLong() + 120000;
        fault.publish(t, {{"igpu", 41}, {"cpuRpm", 0}});
        fault.publish(t + 1, {}, {"igpu", "cpuRpm"}, "Refresh failed");
        fault.publish(t, {{"cpu", 95}, {"gpuRpm", 4100}});
        fault.setBrightness(1);
        const QStringList expected{"", "CPU Tctl     Unavailable", "41 °C · stale",
                                   "0 RPM · stale", "1 / 3"};
        for (auto *win : {fault.quickWindow(), fault.mainWindow()}) {
            QVERIFY(QTest::qWaitForWindowExposed(win));
            for (int page = 1; page <= 4; ++page) {
                QVERIFY(click(win, QString("tab-%1").arg(page)));
                auto *preview = item(win, "preview");
                QVERIFY(preview);
                QVERIFY(preview->property("text").toString().contains(expected[page]));
                if (page == 2 || page == 3)
                    QVERIFY(preview->property("text").toString().contains("Unavailable"));
                auto *error = item(win, "refreshError");
                QVERIFY(error);
                QCOMPARE(error->property("text").toString(), "Refresh failed");
            }
            QVERIFY(click(win, "tab-5"));
            QVERIFY(item(win, "sampling-slider"));
            QVERIFY(click(win, "tab-0"));
            auto *brightness = item(win, "brightness-value");
            QVERIFY(brightness);
            QCOMPARE(brightness->property("text").toString(), "1 / 3");
        }
        fault.publish(t + 2, {{"cpuRpm", 1234}});
        for (auto *win : {fault.quickWindow(), fault.mainWindow()}) {
            auto *rpm = item(win, "cpuRpm");
            QVERIFY(rpm);
            QCOMPARE(rpm->property("text").toString(), "1234 RPM");
        }
    }

    void temperatureHistoryRange()
    {
        // Keep the synthetic timer from replacing the supplied history.
        Session replay;
        QVERIFY(replay.load());
        const auto start = replay.sample().value("ms").toLongLong() + 120000;
        replay.publish(start, {{"cpu", 95.5}, {"igpu", 24.5}});
        replay.publish(start + 1, {{"cpu", 52}, {"dgpu", 104.5}});
        replay.publish(start + 2, {{"cpu", 55}, {"igpu", 41}, {"dgpu", 50}});
        for (auto *window : {replay.mainWindow(), replay.quickWindow()}) {
            auto *chart = item(window, "thermalHistory");
            QVERIFY(chart);
            QVERIFY(chart->property("axisLow").isValid());
            QVERIFY(chart->property("axisLow").toDouble() <= 24.5);
            QVERIFY(chart->property("axisHigh").toDouble() >= 104.5);
        }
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
        auto *preview = item(quick, "preview");
        QVERIFY(preview);
        QVERIFY(preview->property("text").toString().endsWith("3 / 3"));
        session.setBrightness(1);
        QVERIFY(preview->property("text").toString().endsWith("1 / 3"));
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
