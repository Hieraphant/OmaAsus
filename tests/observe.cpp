// Test-only observer for the unmodified release. The guest uses the software
// scene graph on the GUI thread. Record the values actually bound at sync,
// then timestamp the corresponding swap. No telemetry or render timer here.
#include "items.h"
#include <QGenericPlugin>
#include <QGuiApplication>
#include <QPointer>
#include <QPainter>
#include <QQuickPaintedItem>
#include <QSocketNotifier>
#include <QThread>
#include <QTimer>
#include <chrono>
#include <cstdio>
#include <unistd.h>

static qint64 nowUs()
{
    using namespace std::chrono;
    return duration_cast<microseconds>(steady_clock::now().time_since_epoch()).count();
}

// Timing phases only. A native sequence plus a check byte of both bound
// strings travels in the SAME Wayland buffer as the page. Complementary
// pixels and bookends let the external reader reject a partial copy.
class Stamp final : public QQuickPaintedItem {
public:
    explicit Stamp(QQuickItem *parent) : QQuickPaintedItem(parent) {
        setPosition({32, 2});
        setSize({16, 4});
        setZ(10000);
    }
    void paint(QPainter *p) override {
        const quint32 colors[] = {0x319baf, code, code ^ 0xffffff, 0xae35bd};
        for (int i = 0; i < 4; ++i)
            p->fillRect(i * 4, 0, 4, 4, QColor::fromRgb(colors[i]));
    }
    quint32 code = 0;
};

class Probe : public QObject {
    Q_OBJECT
    struct State {
        qint64 sequence = -1, at = 0, previous = -1;
        int page = -1;
        QPointer<QQuickItem> primary, secondary;
        QByteArray values, previousValues;
        Stamp *stamp = nullptr;
    };
    State states[2];
    QQuickWindow *main = nullptr, *quick = nullptr;
    QObject *session = nullptr;
    qint64 sequence = -1, at = 0;
    bool ready = false;
    char phase = 's';
    bool observed = false;

    void bind(QQuickWindow *window, int index)
    {
        connect(window, &QQuickWindow::beforeSynchronizing, this, [this, index, window] {
            if (QThread::currentThread() != thread())
                qFatal("Benchmark requires basic render loop");
            auto &s = states[index];
            if (!observed)
                return;
            s.sequence = sequence;
            s.at = at;
            const int page = window->property("page").toInt();
            if (page != s.page || !s.primary || !s.secondary) {
                s.page = page;
                s.primary = item(window, page ? "field-apu.fast.value" : "plot-cpu.tctl");
                s.secondary = item(window, page ? "field-cpu.package" : "summary-cpu.load");
            }
            const auto label = [](QQuickItem *v) {
                return v ? v->property("text").toString().toUtf8().toHex() : QByteArray("missing");
            };
            s.values = label(s.primary) + "," + label(s.secondary);
            quint8 check = 0;
            for (auto c : s.values)
                check = check * 31 + c;
            s.stamp->code = ((s.sequence & 0xffff) << 8) | check;
        }, Qt::DirectConnection);
        connect(window, &QQuickWindow::frameSwapped, this, [this, index, window] {
            const auto time = nowUs();
            auto &s = states[index];
            if (!ready && !index) {
                ready = true;
                std::printf("ready %lld %d %d\n", time, window->width(), window->height());
                std::fflush(stdout);
            }
            if (observed && s.at && (s.sequence != s.previous || s.values != s.previousValues)) {
                if (s.values.contains("missing") || s.values.startsWith(',') || s.values.endsWith(','))
                    qFatal("Missing bound label in timing probe");
                std::printf("frame %c %d %d %lld %lld %lld %s\n", phase, index,
                            s.page, s.sequence, s.at, time, s.values.constData());
                std::fflush(stdout);
                s.previous = s.sequence;
                s.previousValues = s.values;
            }
        }, Qt::DirectConnection);
    }

    void exposeApu()
    {
        auto *viewport = item(quick, "pageScroll");
        auto *label = item(quick, "field-apu.fast.value");
        if (!viewport || !label)
            qFatal("Processor unavailable");
        const auto y = viewport->property("contentY").toReal() + label->mapToItem(viewport, QPointF{}).y();
        viewport->setProperty("contentY", qMax(0., y - 110.));
    }

    void galleryAction(char cmd)
    {
        auto *run = session->property("execution").value<QObject *>();
        auto *book = session->property("book").value<QObject *>();
        auto edit = [book](QString group, QString key, QVariant value) {
            if (!QMetaObject::invokeMethod(book, "edit", Q_ARG(QString, group),
                                           Q_ARG(QString, key), Q_ARG(QVariant, value)))
                qFatal("Could not edit the simulated profile");
        };
        auto click = [](QQuickWindow *win, const QString &id) {
            auto *button = item(win, id);
            if (!button || !button->isEnabled() || !button->isVisible()
                || !QMetaObject::invokeMethod(button, "clicked"))
                qFatal("Cannot activate %s", qPrintable(id));
        };
        switch (cmd) {
        case 'P':
            click(quick, "cpu-boost-0");
            click(main, "cpu-save");
            edit("power", "slow", "38.5");
            click(main, "behavior-0");
            click(quick, "power-save");
            click(main, "power-apply");
            break;
        case 'G':
            edit("0000:03:00.0", "mode", "high");
            edit("0000:03:00.0", "cap", "107");
            click(quick, "0000:03:00.0-save");
            click(main, "0000:03:00.0-apply");
            break;
        case 'C':
            click(quick, "fan-mode-1");
            click(main, "preset-1");
            break;
        case 'A':
            click(quick, "gpuMode-2");
            click(main, "applyMode");
            break;
        case 'S':
            click(quick, "simulateRestart");
            break;
        case 'F':
            run->setProperty("scenario", 7);
            click(main, "profile-1");
            break;
        case 'E':
            if (!run->property("retryable").toBool())
                qFatal("No partial failure");
            click(main, "applyDetails");
            click(quick, "applyDetails");
            break;
        case 'R':
            run->setProperty("scenario", 0);
            click(quick, "retry");
            break;
        }
    }

    bool eventFilter(QObject *obj, QEvent *event) override
    {
        if (event->type() != QEvent::Show || main || obj->objectName() != "main")
            return false;
        main = qobject_cast<QQuickWindow *>(obj);
        if (!main)
            return false;
        session = main->property("session").value<QObject *>();
        if (!session || !QStringList{"Simulation", "Mock hardware"}.contains(session->property("sourceName").toString()))
            qFatal("Offline source required");
        std::printf("source %s\n", qPrintable(session->property("sourceName").toString()));
        for (auto *w : QGuiApplication::topLevelWindows())
            if (w->objectName() == "quick")
                quick = qobject_cast<QQuickWindow *>(w);
        if (!quick)
            qFatal("Quick missing");
        // KWin's initial configure includes Qt's 6 × 33 client-side
        // decoration. Verify the resulting content size on every run.
        if (QGuiApplication::platformName().startsWith("wayland"))
            main->resize(1106, 733);
        else
            main->resize(1100, 700);
        session->setProperty("panelWidth", 460);
        session->setProperty("panelHeight", 510);
        connect(session, SIGNAL(sampled()), this, SLOT(published()));
        bind(main, 0);
        bind(quick, 1);
        auto *input = new QSocketNotifier(0, QSocketNotifier::Read, this);
        connect(input, &QSocketNotifier::activated, this, [this] {
            char cmd;
            if (::read(0, &cmd, 1) != 1 || cmd == 'x') {
                QCoreApplication::quit();
                return;
            }
            if (cmd == '?') {
                std::printf("state %c %d %d %d %d %d %d %d\n", phase, main->isExposed(),
                            quick->isExposed(), main->width(), main->height(),
                            quick->width(), quick->height(), session->property("rate").toInt());
                std::fflush(stdout);
                return;
            }
            if (cmd == 'E') {
                galleryAction(cmd);
                return;
            }
            phase = cmd;
            const int probe = QByteArray("125apz").indexOf(cmd);
            observed = probe >= 0;
            for (int i = 0; i < 2; ++i) {
                auto &stamp = states[i].stamp;
                if (observed && !stamp)
                    stamp = new Stamp((i ? quick : main)->contentItem());
                if (stamp) {
                    stamp->setVisible(observed);
                    stamp->update();
                }
            }
            const int gallery = QByteArray("DPGCASFRV").indexOf(cmd);
            const int page = probe >= 3 || cmd == 'V' ? 1 : gallery >= 0 && gallery < 6 ? gallery : 0;
            session->setProperty("rate", observed ? "125125"[probe] - '0' : 2);
            main->setProperty("page", page);
            quick->setProperty("page", page);
            const bool showMain = cmd != 'h' && cmd != 'q';
            // Hiding destroys the decorated Wayland surface. Each new
            // configure needs the same frame size as the initial launch.
            if (showMain && !main->isVisible() && QGuiApplication::platformName().startsWith("wayland"))
                main->resize(1106, 733);
            main->setVisible(showMain);
            if (showMain)
                QTimer::singleShot(1000, this, [this] {
                    if (main->isExposed() && main->size() != QSize(1100, 700))
                        main->resize(1100, 700);
                });
            if (quick->isVisible() != (cmd != 'h' && cmd != 'm'))
                QMetaObject::invokeMethod(session, "toggleQuick");
            if (probe >= 3 || cmd == 'V')
                QTimer::singleShot(1000, this, &Probe::exposeApu);
            if (gallery >= 0)
                QTimer::singleShot(350, this, [this, cmd] { galleryAction(cmd); });
        });
        return false;
    }

private slots:
    void published()
    {
        const auto stamp = nowUs();
        const auto report = session->property("report").toMap();
        const auto sample = report["sample"].toLongLong();
        if (observed)
            for (auto &s : states)
                s.stamp->update();
        if (sample == sequence)
            return;
        sequence = sample;
        if (report.contains("sampleUs")) {
            at = report["sampleUs"].toLongLong();
        } else {
            const auto field = session->property("readings").toMap()["cpu.tctl"].toMap();
            at = stamp - field["age"].toLongLong() * 1000;
        }
        if (observed)
            std::printf("sample %c %lld %lld %lld\n", phase, sequence, at, stamp);
    }
};

class Observer : public QGenericPlugin {
    Q_OBJECT
    Q_PLUGIN_METADATA(IID QGenericPluginFactoryInterface_iid FILE "frame.json")
public:
    QObject *create(const QString &, const QString &) override
    {
        auto *probe = new Probe;
        QCoreApplication::instance()->installEventFilter(probe);
        return probe;
    }
};

#include "observe.moc"
