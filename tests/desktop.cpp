#include "launcher.h"
#include "plasma.h"

#include <QApplication>
#include <QDialog>
#include <QDialogButtonBox>
#include <QKeySequenceEdit>
#include <QLabel>
#include <QPushButton>
#include <QQuickWindow>
#include <QScreen>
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
    Session session;
public:
    bool blocked = false;

private slots:
    void initTestCase()
    {
#ifdef TEST_SHORTCUT_REGISTRY
        QCOMPARE(QGuiApplication::platformName(), "offscreen");
#else
        QVERIFY(QGuiApplication::platformName().startsWith("wayland"));
#endif
        QVERIFY(session.load());
        session.showMain();
        QTRY_VERIFY_WITH_TIMEOUT(session.mainWindow()->isExposed(), 10000);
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
        for (int edge = 0; edge < 3; ++edge) {
            session.setEdge(edge);
            session.toggleQuick();
            QTRY_VERIFY_WITH_TIMEOUT(quick->isExposed(), 10000);
            QTRY_COMPARE(quick->size(), QSize(360, 410));
            auto *layer = Layer::get(quick);
            QVERIFY(layer);
            Layer::Anchors anchors = Layer::AnchorTop;
            if (edge == 0) anchors |= Layer::AnchorLeft;
            if (edge == 2) anchors |= Layer::AnchorRight;
            QCOMPARE(layer->anchors(), anchors);
            QCOMPARE(layer->margins(), QMargins(edge == 0 ? 12 : 0, 12, edge == 2 ? 12 : 0, 0));
            QVERIFY(!quick->grabWindow().isNull());
            session.toggleQuick();
            QTRY_VERIFY(!quick->isVisible());
        }
#else
        blocked = true;
        QSKIP("LayerShellQt unavailable");
#endif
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
