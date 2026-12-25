#include "launcher.h"

#include <QApplication>
#include <QCommandLineParser>
#include <QDBusConnection>
#include <QDBusInterface>
#include <QDBusReply>
#include <QIcon>
#include <QFileInfo>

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
    parser.addOption({"mock", "Exercise the shared hardware backend on disposable virtual devices."});
    parser.addOption({"read-only", "Use the live read-only collector instead of simulation."});
    parser.addOption({"fixture", "Read the supplied fixture tree instead of simulation.", "directory"});
    parser.addOption({"simulation-dir", "Use an isolated directory for simulated profiles and automation.", "directory"});
    parser.process(app);
    if (parser.isSet("mock") && (parser.isSet("fixture") || parser.isSet("read-only"))) {
        qCritical() << "Mock hardware owns a private virtual device tree. Choose a single source.";
        return 2;
    }
    QString simulationDir;
    if (parser.isSet("simulation-dir")) {
        const QFileInfo dir(parser.value("simulation-dir"));
        simulationDir = dir.canonicalFilePath();
        if (!dir.isDir() || simulationDir.isEmpty() || simulationDir == "/" || !dir.isWritable()
            || parser.isSet("fixture") || parser.isSet("read-only")) {
            qCritical() << "Choose an existing writable directory for simulation alone.";
            return 2;
        }
    }
    if (parser.isSet("fixture")) {
        const QFileInfo fixture(parser.value("fixture"));
        if (parser.isSet("read-only") || !fixture.isDir() || fixture.canonicalFilePath() == "/") {
            qCritical() << "Choose one telemetry source and an existing fixture directory below /.";
            return 2;
        }
    }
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
    Session session(parser.isSet("read-only"),
                    parser.isSet("fixture") ? parser.value("fixture") : QString{}, simulationDir,
                    parser.isSet("mock"));
    if (!session.load())
        return 1;
    launcher.start(session, toggle);
    return app.exec();
}
