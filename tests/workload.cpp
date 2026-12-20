#include "session.h"

#include <QApplication>
#include <QQuickWindow>
#include <cstdio>
#include <QSocketNotifier>

// Test-only driver. Wait for a presented frame before identifying a workload.
// stdin advances the phases so the sampler excludes window transitions.
static void phase(const char *name)
{
    std::puts(name);
    std::fflush(stdout);
}

static void begin()
{
    QTimer::singleShot(0, qApp, [] {
        for (auto *window : QGuiApplication::topLevelWindows()) {
            if (window->objectName() != "main")
                continue;
            auto *main = qobject_cast<QQuickWindow *>(window);
            auto *session = window->property("session").value<Session *>();
            if (!session || !main)
                break;
            auto *input = new QSocketNotifier(0, QSocketNotifier::Read, session);
            QObject::connect(input, &QSocketNotifier::activated, session, [main, session] {
                switch (std::getchar()) {
                case 'i':
                    main->hide();
                    phase("idle");
                    break;
                case 'a':
                    session->showMain();
                    session->toggleQuick();
                    QObject::connect(session->quickWindow(), &QQuickWindow::frameSwapped,
                                     session, [] { phase("active"); }, Qt::SingleShotConnection);
                    session->quickWindow()->update();
                    break;
                default:
                    session->quit();
                }
            });
            QObject::connect(main, &QQuickWindow::frameSwapped, session,
                             [] { phase("ready"); }, Qt::SingleShotConnection);
            main->update();
            return;
        }
        qCritical("Missing main surface or session");
        QCoreApplication::exit(1);
    });
}
Q_COREAPP_STARTUP_FUNCTION(begin)
