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
