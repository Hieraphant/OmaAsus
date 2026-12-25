#include "launcher.h"
#include "items.h"
#include "plasma.h"

#include <QApplication>
#include <QDBusConnection>
#include <QDBusReply>
#include <QDialog>
#include <QDialogButtonBox>
#include <QKeySequenceEdit>
#include <QLabel>
#include <QPushButton>
#include <QScreen>
#include <QSignalSpy>
#include <QTest>
#ifdef HAVE_LAYER_SHELL_QT
#include <LayerShellQt/Window>
#endif

// Exercise the real shortcut editor. A rejected key must leave the dialog
// open and the previously registered action in place.
static bool record(Session &session, const QKeySequence &key, const QString &choice,
                   bool conflict = false)
{
    bool checked = false;
    QTimer::singleShot(0, [&] {
        auto *dialog = qobject_cast<QDialog *>(QApplication::activeModalWidget());
        if (!dialog)
            return;
        auto *editor = dialog->findChild<QKeySequenceEdit *>();
        auto *buttons = dialog->findChild<QDialogButtonBox *>();
        if (editor && buttons) {
            editor->setKeySequence(key);
            for (auto *button : buttons->buttons()) {
                if (button->text() == choice || (choice == "Cancel"
                    && buttons->standardButton(button) == QDialogButtonBox::Cancel)) {
                    button->click();
                    if (conflict) {
                        auto *message = dialog->findChild<QLabel *>();
                        checked = dialog->isVisible() && message
                            && message->text().contains("unavailable");
                    } else {
                        checked = !dialog->isVisible();
                    }
                    break;
                }
            }
        }
        if (dialog->isVisible())
            dialog->reject();
    });
    session.editShortcut();
    return checked;
}

class Desktop final : public QObject {
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.omaasus.TestFrames")
    Session session;
    QString lastFrame;
public:
    bool blocked = false;

public slots:
    Q_SCRIPTABLE void Observe(const QString &frame) { lastFrame = frame; }

private slots:
    void initTestCase()
    {
#ifdef TEST_SHORTCUT_REGISTRY
        QCOMPARE(QGuiApplication::platformName(), "offscreen");
#else
        QVERIFY(QGuiApplication::platformName().startsWith("wayland"));
#endif
        QVERIFY(session.load());
        auto *main = session.mainWindow();
        main->resize(1100, 700);
        QSignalSpy mainFrames(main, &QQuickWindow::frameSwapped);
        session.showMain();
        QTRY_VERIFY_WITH_TIMEOUT(main->isExposed() && !mainFrames.isEmpty(), 10000);
        QTRY_COMPARE_WITH_TIMEOUT(main->size(), QSize(1100, 700), 10000);
    }

    void placement()
    {
#ifdef HAVE_LAYER_SHELL_QT
        QVERIFY(session.placementAvailable());
        using Layer = LayerShellQt::Window;
        session.setPanelWidth(360);
        session.setPanelHeight(410);
        session.setMargin(12);
        auto *quick = session.quickWindow();
        const bool checkFrames = qgetenv("OMAASUS_CHECK_FRAMES") == "1";
        if (checkFrames) {
            auto bus = QDBusConnection::sessionBus();
            QVERIFY(bus.registerObject("/Frames", this, QDBusConnection::ExportScriptableSlots));
            QVERIFY(bus.registerService("org.omaasus.TestFrames"));
        }
        for (int edge = 0; edge < 3; ++edge) {
            session.setEdge(edge);
            lastFrame.clear();
            QSignalSpy swaps(quick, &QQuickWindow::frameSwapped);
            session.toggleQuick();
            QTRY_VERIFY_WITH_TIMEOUT(quick->isExposed(), 10000);
            // Exposure can precede the first buffer commit.
            QTRY_VERIFY_WITH_TIMEOUT(!swaps.isEmpty(), 10000);
            QTRY_COMPARE(quick->size(), QSize(360, 410));
            auto *layer = Layer::get(quick);
            QVERIFY(layer);
            Layer::Anchors anchors = Layer::AnchorTop;
            if (edge == 0) anchors |= Layer::AnchorLeft;
            if (edge == 2) anchors |= Layer::AnchorRight;
            QCOMPARE(layer->anchors(), anchors);
            QCOMPARE(layer->margins(), QMargins(edge == 0 ? 12 : 0, 12, edge == 2 ? 12 : 0, 0));
            if (checkFrames) {
                // The guest's private KWin observer replies after mapping.
                // A client frame swap alone may precede compositor placement.
                const int width = quick->screen()->geometry().width();
                const int x[] = {12, (width - 360) / 2, width - 372};
                const auto expected = QString("%1,%2,12,360,410")
                    .arg(QCoreApplication::applicationPid()).arg(x[edge]);
                QTRY_COMPARE_WITH_TIMEOUT(lastFrame, expected, 10000);
            }
            QVERIFY(!quick->grabWindow().isNull());
            session.toggleQuick();
            QTRY_VERIFY(!quick->isVisible());
        }
#else
        blocked = true;
        QSKIP("LayerShellQt unavailable");
#endif
    }

    void pages()
    {
        auto *main = session.mainWindow();
        auto *quick = session.quickWindow();
        session.setMargin(16);
        session.setPanelWidth(460);
        session.setPanelHeight(510);
        session.toggleQuick();
        QTRY_VERIFY_WITH_TIMEOUT(quick->isExposed(), 10000);
        QTRY_COMPARE_WITH_TIMEOUT(main->size(), QSize(1100, 700), 10000);
        QTRY_COMPARE_WITH_TIMEOUT(quick->size(), QSize(460, 510), 10000);
        const QStringList controls{"thermalHistory", "powerGrid", "rx-mode",
                                   "fan-mode", "gpuMode", "sampling-slider"};
        for (int i = 0; i < controls.size(); ++i) {
            for (auto *win : {main, quick}) {
                const auto button = QString("tab-%1").arg(i);
                auto *tab = item(win, button);
                QVERIFY2(tab && tab->isVisible(), qPrintable(button));
                QSignalSpy swaps(win, &QQuickWindow::frameSwapped);
                QTest::mouseClick(win, Qt::LeftButton, Qt::NoModifier,
                                  tab->mapToScene(tab->boundingRect().center()).toPoint());
                QCOMPARE(win->property("page").toInt(), i);
                win->update();
                QTRY_VERIFY_WITH_TIMEOUT(!swaps.isEmpty(), 15000);
                auto *control = item(win, controls[i]);
                QVERIFY2(control && control->isVisible() && control->width() > 0, qPrintable(controls[i]));
                QVERIFY(!win->grabWindow().isNull());
            }
        }
        session.toggleQuick();
        QTRY_VERIFY(!quick->isVisible());
    }

    void savedState()
    {
        auto *book = session.book();
        QVERIFY(book->path().isEmpty());
        auto *main = session.mainWindow();
        auto *quick = session.quickWindow();
        session.toggleQuick();
        QTRY_VERIFY_WITH_TIMEOUT(quick->isExposed(), 10000);
        auto open = [main, quick](int page) {
            main->setProperty("page", page);
            quick->setProperty("page", page);
            QCoreApplication::processEvents();
        };
        // Some controls are below the fold. Exercise the QML
        // handlers below the fold without depending on compositor scrolling.
        auto press = [](QQuickWindow *win, const QString &id) {
            auto *button = item(win, id);
            return button && button->isVisible() && button->isEnabled()
                && QMetaObject::invokeMethod(button, "clicked");
        };
        open(1);
        book->edit("power", "fast", "47");
        book->edit("power", "slow", "38.25");
        QVERIFY(press(main, "behavior-0"));
        QVERIFY(press(main, "power-save"));
        QVERIFY(press(quick, "power-reset"));
        book->edit("power", "fast", "32");
        QVERIFY(press(quick, "power-save"));
        const auto power = book->current()["power"].toMap();
        QCOMPARE(power.size(), 3);
        QCOMPARE(power["slow"].toString(), "38.25");

        open(2);
        const QString pci = "0000:03:00.0";
        QTRY_VERIFY_WITH_TIMEOUT(item(quick, "rx-cap")->isEnabled(), 10000);
        book->edit(pci, "mode", "high");
        book->edit(pci, "cap", "105");
        QVERIFY(press(main, pci + "-save"));
        book->edit(pci, "cap", "");
        QVERIFY(!item(quick, pci + "-save")->isEnabled());
        book->edit(pci, "mode", "");
        book->edit(pci, "cap", "108");
        QVERIFY(press(quick, pci + "-save"));
        QCOMPARE(book->current()[pci].toMap()["mode"].toString(), "high");
        book->edit(pci, "mode", "low");
        book->edit(pci, "cap", "121");
        QVERIFY(press(main, pci + "-save"));
        QCOMPARE(book->current()[pci].toMap()["mode"].toString(), "low");
        QCOMPARE(book->current()[pci].toMap()["cap"].toString(), "108");

        open(3);
        QVERIFY(press(main, "fan-mode-0"));
        QVERIFY(!press(quick, "preset-0"));
        QVERIFY(press(main, "fan-mode-1"));
        QVERIFY(press(main, "preset-0"));
        const auto silent = book->current()["fan.cpu"].toMap();
        QVERIFY(press(quick, "preset-2"));
        QVERIFY(book->current()["fan.cpu"].toMap() != silent);
        QVERIFY(press(main, "undo-curve"));
        QCOMPARE(book->current()["fan.cpu"].toMap(), silent);
        QVERIFY(!press(quick, "undo-curve"));
        session.toggleQuick();
        QTRY_VERIFY(!quick->isVisible());
    }

    void execution()
    {
        auto *run = session.execution();
        auto *book = session.book();
        auto *main = session.mainWindow();
        auto *quick = session.quickWindow();
        session.toggleQuick();
        QTRY_VERIFY_WITH_TIMEOUT(quick->isExposed(), 10000);
        auto open = [main, quick](int page) {
            main->setProperty("page", page);
            quick->setProperty("page", page);
            QCoreApplication::processEvents();
        };
        auto press = [](QQuickWindow *win, const QString &id) {
            auto *button = item(win, id);
            return button && button->isVisible() && button->isEnabled()
                && QMetaObject::invokeMethod(button, "clicked");
        };
        auto value = [&](const QString &key) { return session.readings().value(key).toMap().value("value"); };
        QTRY_VERIFY_WITH_TIMEOUT(!run->busy(), 10000);
        open(0);
        QVERIFY(press(quick, "profile-0"));
        QTRY_VERIFY(!run->busy());
        QCOMPARE(book->active(), 0);
        const int initial = run->commands();
        QVERIFY(press(quick, "os-mode-2"));
        QCOMPARE(book->active(), 0);
        QCOMPARE(run->commands(), initial + 1);

        open(1);
        QVERIFY(press(quick, "cpu-boost-0"));
        book->edit("power", "slow", "35.875");
        run->setScenario(SimulatedDevice::Partial);
        QVERIFY(press(main, "cpu-apply"));
        QVERIFY(run->busy());
        QTRY_VERIFY_WITH_TIMEOUT(run->retryable(), 15000);
        QVERIFY(item(quick, "lastApply")->property("text").toString().contains("failed"));
        run->setScenario(SimulatedDevice::Normal);
        QVERIFY(press(quick, "retry"));
        QTRY_VERIFY_WITH_TIMEOUT(!run->busy(), 10000);
        QCOMPARE(value("cpu.core.15.boost").toInt(), 0);
        QVERIFY(press(main, "cpu-save"));
        QVERIFY(press(quick, "power-apply"));
        QTRY_VERIFY_WITH_TIMEOUT(!run->busy(), 10000);
        QCOMPARE(value("apu.slow.limit").toDouble(), 35.875);
        QVERIFY(press(main, "power-save"));
        open(2);
        const QString pci = "0000:03:00.0";
        book->edit(pci, "mode", "high");
        book->edit(pci, "cap", "107");
        run->setScenario(SimulatedDevice::WrongSensor);
        QVERIFY(!item(quick, "rx-cap")->isEnabled());
        QVERIFY(press(quick, pci + "-apply"));
        QTRY_VERIFY_WITH_TIMEOUT(run->retryable(), 10000);
        QCOMPARE(value("rx.mode").toString(), "high");
        run->setScenario(SimulatedDevice::Normal);
        QVERIFY(press(main, "retry"));
        QTRY_VERIFY_WITH_TIMEOUT(!run->busy(), 10000);
        QCOMPARE(value("rx.cap").toInt(), 107);
        QVERIFY(press(main, pci + "-save"));
        open(3);
        run->setScenario(SimulatedDevice::FanFailure);
        QVERIFY(press(quick, "fan-mode-1"));
        QVERIFY(press(main, "preset-1"));
        QTRY_VERIFY_WITH_TIMEOUT(run->retryable(), 10000);
        QVERIFY(book->current().contains("fan.cpu"));
        run->setScenario(SimulatedDevice::Normal);
        QVERIFY(press(quick, "retry"));
        QTRY_VERIFY_WITH_TIMEOUT(!run->busy(), 10000);
        QCOMPARE(value("fan.cpu.mode").toString(), "Custom (1)");

        open(4);
        QVERIFY(press(quick, "gpuMode-2"));
        QVERIFY(press(main, "applyMode"));
        QTRY_VERIFY_WITH_TIMEOUT(run->restart(), 10000);
        QCOMPARE(value("asus.gpu_mode").toString(), "Hybrid");
        QVERIFY(press(quick, "simulateRestart"));
        QTRY_VERIFY_WITH_TIMEOUT(!run->busy(), 10000);
        QCOMPARE(value("asus.gpu_mode").toString(), "Ultimate");
        QVERIFY(press(main, "effect-2"));
        QVERIFY(press(quick, "speed-0"));
        QVERIFY(press(main, "overdrive-1"));
        QTRY_VERIFY_WITH_TIMEOUT(!run->busy(), 10000);
        QCOMPARE(value("keyboard.effect").toInt(), 10);
        QCOMPARE(value("keyboard.speed").toInt(), 0);
        QCOMPARE(value("asus.panel_od").toInt(), 1);
        open(5);
        QVERIFY(press(quick, "quickAutomation"));
        QVERIFY(press(main, "reapply"));
        run->setScenario(SimulatedDevice::Partial);
        QVERIFY(press(quick, "resume"));
        QTRY_VERIFY_WITH_TIMEOUT(run->retryable(), 10000);
        QVERIFY2(run->summary().contains("mismatched"), qPrintable(run->details().join(" ")));
        QCOMPARE(item(main, "lastApply")->property("text"), item(quick, "lastApply")->property("text"));
        const int before = run->commands();
        run->setScenario(SimulatedDevice::Normal);
        QVERIFY(press(main, "retry"));
        QTRY_VERIFY_WITH_TIMEOUT(!run->busy(), 10000);
        QCOMPARE(run->commands(), before + 4); // Boost, slow PPT, RX mode and cap only.
        QVERIFY(!run->retryable());
        QCOMPARE(value("apu.slow.limit").toDouble(), 35.875);
        QCOMPARE(value("asus.gpu_mode").toString(), "Ultimate");
        session.toggleQuick();
        QTRY_VERIFY(!quick->isVisible());
    }

    void dependencyRecovery()
    {
        auto *run = session.execution();
        auto *book = session.book();
        auto *main = session.mainWindow();
        auto *quick = session.quickWindow();
        auto value = [&](const QString &key) { return session.readings().value(key).toMap().value("value"); };
        QTRY_VERIFY_WITH_TIMEOUT(!run->busy(), 10000);
        main->setProperty("page", 0);
        quick->setProperty("page", 0);
        session.toggleQuick();
        QTRY_VERIFY_WITH_TIMEOUT(quick->isExposed(), 10000);
        QVERIFY(book->clear("", ""));
        const QString rx = "0000:03:00.0";
        book->edit(rx, "cap", "114");
        QVERIFY(book->save(rx));
        book->edit("power", "fast", "46");
        QVERIFY(book->save("power"));
        QVERIFY(book->selectFanMode("fan.gpu", false, {}));
        QTRY_VERIFY_WITH_TIMEOUT(!run->busy(), 10000);
        run->setScenario(SimulatedDevice::GpuFanFailure);
        book->activate(book->active());
        QTRY_VERIFY_WITH_TIMEOUT(!run->busy(), 10000);
        QVERIFY2(run->retryable(), qPrintable(run->details().join(" ")));
        QCOMPARE(value("rx.cap").toInt(), 107);
        QCOMPARE(value("apu.fast.limit").toDouble(), 46.);
        QCOMPARE(item(main, "lastApply")->property("text"), item(quick, "lastApply")->property("text"));
        run->setScenario(SimulatedDevice::Normal);
        const auto before = run->commands();
        QVERIFY(QMetaObject::invokeMethod(item(quick, "retry"), "clicked"));
        QTRY_VERIFY_WITH_TIMEOUT(!run->busy(), 10000);
        QCOMPARE(run->commands(), before + 2);
        QCOMPARE(value("rx.cap").toInt(), 114);
        main->setProperty("page", 4);
        quick->setProperty("page", 4);
        run->setScenario(SimulatedDevice::FirmwareFailure);
        session.previewMode(0);
        session.confirmMode();
        QTRY_VERIFY_WITH_TIMEOUT(!run->busy(), 10000);
        QVERIFY(run->summary().contains("failed") && !run->retryable() && !run->restart());
        run->setScenario(SimulatedDevice::Normal);
        session.previewMode(0);
        session.confirmMode();
        QTRY_VERIFY_WITH_TIMEOUT(run->restart(), 10000);
        run->setScenario(SimulatedDevice::BadPair);
        run->simulateRestart();
        QTRY_VERIFY_WITH_TIMEOUT(!run->busy(), 10000);
        QVERIFY(run->summary().contains("mismatched") && !run->retryable() && !run->restart());
        QCOMPARE(value("asus.gpu_mode").toString(), "Ultimate");
        run->setScenario(SimulatedDevice::Normal);
        session.previewMode(0);
        session.confirmMode();
        QTRY_VERIFY_WITH_TIMEOUT(run->restart(), 10000);
        run->simulateRestart();
        QTRY_VERIFY_WITH_TIMEOUT(!run->busy(), 10000);
        QCOMPARE(value("asus.gpu_mode").toString(), "Integrated");
        QVERIFY(!run->restart() && !run->retryable());
        session.toggleQuick();
        QTRY_VERIFY(!quick->isVisible());
    }

    void shortcuts()
    {
        if (!session.shortcutAvailable()) {
            blocked = true;
            QSKIP("KGlobalAccel unavailable");
        }
        const QKeySequence first("Ctrl+Alt+Shift+F8"), second("Ctrl+Alt+Shift+F9");
        QAction other;
        other.setObjectName("reserved-in-test");
        other.setText("Conflict fixture");
        QVERIFY(Plasma::setShortcut(&other, second));
        QVERIFY(record(session, first, "Use this key"));
        auto *action = session.findChild<QAction *>("toggle-quick");
        QVERIFY(action);
        QCOMPARE(Plasma::registeredShortcut(action), first);
        QVERIFY(record(session, second, "Cancel"));
        QCOMPARE(Plasma::registeredShortcut(action), first);
        QVERIFY(record(session, second, "Use this key", true));
        QCOMPARE(Plasma::registeredShortcut(action), first);
        const bool before = session.quickWindow()->isVisible();
        action->trigger();
        QCOMPARE(session.quickWindow()->isVisible(), !before);
#ifndef TEST_SHORTCUT_REGISTRY
        // Ask the real service to deliver the named action over the private
        // bus. A successful dialog or local QAction trigger alone cannot
        // detect a broken registration-to-window connection.
        const auto bus = QDBusConnection::sessionBus();
        const QString service = "org.kde.kglobalaccel";
        auto lookup = QDBusMessage::createMethodCall(service, "/kglobalaccel",
                                                      "org.kde.KGlobalAccel", "getComponent");
        lookup << QCoreApplication::applicationName();
        const QDBusReply<QDBusObjectPath> component = bus.call(lookup);
        QVERIFY2(component.isValid(), qPrintable(component.error().message()));
        auto invoke = QDBusMessage::createMethodCall(service, component.value().path(),
                                                      "org.kde.kglobalaccel.Component", "invokeShortcut");
        invoke << action->objectName();
        QSignalSpy triggered(action, &QAction::triggered);
        const QDBusReply<void> reply = bus.call(invoke);
        QVERIFY2(reply.isValid(), qPrintable(reply.error().message()));
        QTRY_COMPARE_WITH_TIMEOUT(triggered.count(), 1, 10000);
        QCOMPARE(session.quickWindow()->isVisible(), before);
        qInfo() << "KGlobalAccel delivered toggle-quick";
#endif
        QVERIFY(record(session, {}, "Clear"));
        QVERIFY(Plasma::registeredShortcut(action).isEmpty());
        QVERIFY(Plasma::setShortcut(&other, {}));
    }
};

int main(int argc, char **argv)
{
#ifndef TEST_SHORTCUT_REGISTRY
    if (qgetenv("OMAASUS_PRIVATE_SESSION") != "1" ||
        qgetenv("WAYLAND_DISPLAY") != "wayland-omaasus-test")
        return 77;
#endif
    QApplication app(argc, argv);
    app.setApplicationName("omaasus-qt-test");
    app.setQuitOnLastWindowClosed(false);
    app.setWindowIcon(QIcon(":/resources/omaasus.svg"));
    Desktop suite;
    const int status = QTest::qExec(&suite, argc, argv);
    return status ? status : suite.blocked ? 77 : 0;
}

#include "desktop.moc"
