#include "launcher.h"

#include <QApplication>
#include <QCommandLineParser>
#include <QDBusConnection>
#include <QDBusInterface>
#include <QDBusReply>
#include <QIcon>

int main(int argc, char **argv)
{
    QApplication app(argc, argv);
    app.setApplicationName("omaasus-qt-harness");
    app.setApplicationDisplayName("OmaAsus Qt");
    app.setWindowIcon(QIcon(":/resources/omaasus.svg"));
    app.setQuitOnLastWindowClosed(false);
    QCommandLineParser parser;
    parser.addHelpOption();
    parser.addOption({"toggle", "Toggle Quick in the running instance, or start with Quick."});
    parser.process(app);
    const bool toggle = parser.isSet("toggle");
    const QString service = "org.omaasus.QtHarness";
    auto bus = QDBusConnection::sessionBus();
    Launcher launcher;
    if (bus.isConnected()) {
        if (!bus.registerObject("/Launcher", &launcher, QDBusConnection::ExportScriptableSlots)) {
            qCritical() << bus.lastError().message();
            return 1;
        }
        if (!bus.registerService(service)) {
            QDBusInterface remote(service, "/Launcher", service, bus);
            QDBusReply<void> reply = remote.call(toggle ? "ToggleQuick" : "ShowMain");
            if (!reply.isValid())
                qCritical() << reply.error().message();
            return reply.isValid() ? 0 : 1;
        }
    }
    Session session;
    if (!session.load())
        return 1;
    launcher.start(session, toggle);
    return app.exec();
}
