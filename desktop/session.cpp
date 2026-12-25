#include "session.h"
#include "plasma.h"

#include <QApplication>
#include <QDBusConnection>
#include <QDBusServiceWatcher>
#include <QDialog>
#include <QDialogButtonBox>
#include <QKeySequenceEdit>
#include <QLabel>
#include <QPushButton>
#include <QQuickWindow>
#include <QScreen>
#include <QStandardPaths>
#include <QVBoxLayout>
#include <utility>

#include <QFile>
#include <cmath>

Session::Session(bool live, const QString &fixture)
    : m_feed(feed_open(live, fixture.isNull() ? nullptr : QFile::encodeName(fixture).constData()),
             feed_close),
      m_sourceName(live ? "Read-only" : fixture.isNull() ? "Simulation" : "Fixture"),
      m_book(live ? QStandardPaths::writableLocation(QStandardPaths::AppConfigLocation)
                      + "/profiles-v1.json" : QString(), this)
{
    // The display timer only observes snapshots. The worker keeps sampling
    // while the Qt thread is busy or both windows are hidden.
    connect(&m_book, &Profiles::changed, this, &Session::settingsChanged);
    m_display.setInterval(100);
    connect(&m_display, &QTimer::timeout, this, &Session::present);
}

Session::~Session()
{
    // Engine teardown hides its windows one by one. A visibility change
    // must never query a sibling that the engine has already destroyed.
    m_display.stop();
    for (auto *window : {m_main, m_quick}) {
        if (window)
            disconnect(window, nullptr, this, nullptr);
    }
}

void Session::syncDemand()
{
    if (!m_feed || !m_main || !m_quick)
        return;
    auto page = [](QQuickWindow *window) {
        return window->isVisible() && window->visibility() != QWindow::Minimized
            ? window->property("page").toInt() : -1;
    };
    const int main = page(m_main), quick = page(m_quick);
    feed_demand(m_feed.get(), main, quick, rate());
    if (main < 0 && quick < 0) {
        m_display.stop();
    } else if (!m_display.isActive()) {
        m_display.start();
        present();
    }
}

namespace {
QString string(TextView value)
{
    return QString::fromUtf8(value.data, qsizetype(value.size));
}

// Copy the borrowed data completely before notifying either window. Routes
// have their own signal so value changes leave delegates and focus intact.
struct Frame {
    QVariantMap readings, routes, traces;

    static void field(void *context, const FieldView *f)
    {
        QVariantMap reading{
            {"label", string(f->label)}, {"unit", string(f->unit)},
            {"source", string(f->source)}, {"error", string(f->error)},
            {"stale", f->stale}, {"age", qint64(f->ageMs)},
            {"lastGood", qint64(f->lastGoodMs)}
        };
        if (std::isfinite(f->number))
            reading["value"] = f->number;
        else if (f->text.size)
            reading["value"] = string(f->text);
        if (std::isfinite(f->peak))
            reading["peak"] = f->peak;
        static_cast<Frame *>(context)->readings.insert(string(f->key), reading);
    }

    static void section(void *context, int page, bool quick, TextView name,
                        const TextView *keys, size_t count)
    {
        auto &routes = static_cast<Frame *>(context)->routes;
        const auto id = quick ? QStringLiteral("quick") : QString::number(page);
        auto groups = routes.value(id).toList();
        QStringList ids;
        for (size_t i = 0; i < count; ++i)
            ids.append(string(keys[i]));
        groups.append(QVariantMap{{"name", string(name)}, {"keys", ids}});
        routes.insert(id, groups);
    }

    static void trace(void *context, TextView key, const PointView *points, size_t count)
    {
        QVariantList series;
        series.reserve(qsizetype(count));
        for (size_t i = 0; i < count; ++i) {
            QVariantMap point{{"ms", qint64(points[i].ms)}};
            if (std::isfinite(points[i].value))
                point["value"] = points[i].value;
            series.append(point);
        }
        static_cast<Frame *>(context)->traces.insert(string(key), series);
    }
};
} // namespace

void Session::present()
{
    Frame frame;
    const Visitor visitor{&frame, Frame::field, Frame::section, Frame::trace};
    SnapshotInfo info{};
    if (!feed_visit(m_feed.get(), &visitor, &info))
        return;
    const bool replaced = info.revision != m_report.value("revision").toULongLong();
    const bool reroute = replaced && frame.routes != m_routes;
    const bool redraw = replaced && frame.traces != m_traces;
    const int lastBrightness = brightness();
    m_readings = std::move(frame.readings);
    if (brightness() != lastBrightness)
        emit settingsChanged();
    const auto mode = m_readings.value("asus.gpu_mode").toMap();
    if (!m_startMode.isEmpty() && (mode.value("stale").toBool() || mode.value("value") != m_startMode))
        previewMode(-1);
    m_report = {{"revision", qulonglong(info.revision)}, {"sample", qulonglong(info.nativeSample)},
                {"now", qint64(info.nowMs)}, {"apuAge", qint64(info.apuAgeMs)},
                {"apuStale", info.apuStale}};
    if (reroute)
        m_routes = std::move(frame.routes);
    if (redraw)
        m_traces = std::move(frame.traces);
    if (reroute)
        emit routesChanged();
    if (redraw)
        emit tracesChanged();
    emit sampled();
}

void Session::setRate(int v)
{
    const int next = (v >= 1 && v <= 5) ? v : 2;
    if (next == m_rate)
        return;
    m_rate = next;
    syncDemand();
    emit settingsChanged();
}

int Session::brightness() const
{
    const auto lighting = m_book.drafts().value("keyboard").toMap();
    const auto live = m_readings.value("keyboard.brightness").toMap();
    return lighting.value("brightness", live.value("stale").toBool() ? -1 : live.value("value", -1)).toInt();
}

void Session::setBrightness(int v)
{
    m_book.edit("keyboard", "brightness", qBound(0, v, 3));
}

void Session::setProfile(int v)
{
    m_book.activate(v);
}

void Session::previewMode(int target)
{
    const QStringList modes{"Integrated", "Hybrid", "Ultimate"};
    const auto mode = m_readings.value("asus.gpu_mode").toMap();
    m_startMode.clear();
    m_preview.clear();
    int current = modes.indexOf(mode.value("value").toString());
    if (current >= 0 && target >= 0 && target < modes.size() && current != target
        && !mode.value("stale").toBool()) {
        m_startMode = modes[current];
        QStringList steps;
        if (target == 0)
            steps << "Integrated interrupts RX workloads.";
        for (int count = 0; current != target && count < 2; ++count) {
            const auto step = gpu_preview_step(current, target);
            if (step.target < 0 || step.target >= modes.size())
                break;
            current = step.target;
            steps << QString(step.restart ? "Switch to %1, restart and verify the pair."
                                   : "Switch to %1 and verify the pair.").arg(modes[current]);
        }
        m_preview = steps.join(" ");
    }
    emit previewChanged();
}

bool Session::load()
{
    if (!m_feed) {
        qCritical() << "Could not start telemetry. Check the requested source.";
        return false;
    }
    m_canBind = Plasma::supportsShortcut();
    m_toggle.setParent(this);
    m_toggle.setObjectName("toggle-quick");
    m_toggle.setText("Toggle OmaAsus Qt Quick panel");
    m_toggle.setAutoRepeat(false);
    connect(&m_toggle, &QAction::triggered, this, &Session::toggleQuick);
    m_key = Plasma::registeredShortcut(&m_toggle);
    configureTray();

    const QUrl shell("qrc:/qml/Shell.qml");
    auto create = [&](bool compact) {
        const auto before = m_engine.rootObjects().size();
        m_engine.setInitialProperties({{"session", QVariant::fromValue(this)}, {"compact", compact}});
        m_engine.load(shell);
        if (m_engine.rootObjects().size() != before + 1)
            return static_cast<QQuickWindow *>(nullptr);
        return qobject_cast<QQuickWindow *>(m_engine.rootObjects().last());
    };
    m_main = create(false);
    m_quick = create(true);
    if (!m_main || !m_quick)
        return false;

    for (auto *window : {m_main, m_quick}) {
        connect(window, &QWindow::visibilityChanged, this, &Session::syncDemand);
        connect(window, SIGNAL(pageChanged()), this, SLOT(syncDemand()));
    }
    syncDemand();
    connect(this, &Session::layoutChanged, this, &Session::fitQuick);
    connect(m_quick, &QWindow::screenChanged, this, &Session::fitQuick);
    auto observe = [this](QScreen *screen) {
        connect(screen, &QScreen::availableGeometryChanged, this, &Session::fitQuick);
    };
    for (auto *screen : QGuiApplication::screens())
        observe(screen);
    connect(qApp, &QGuiApplication::screenAdded, this, observe);
    fitQuick();
    return true;
}

bool Session::placementAvailable() const
{
    return Plasma::supportsPlacement();
}

void Session::updateLayout(int &target, int value)
{
    if (target == value)
        return;
    target = value;
    emit layoutChanged();
}

void Session::fitQuick()
{
    if (!m_quick || !m_quick->screen())
        return;
    const auto area = m_quick->screen()->availableGeometry();
    const int gap = qMin(m_margin, qMin(area.width(), area.height()) / 25);
    const int maxH = m_height == 390 ? area.height() : m_height;
    m_quick->resize(qMax(1, qMin(m_width, area.width() - 2 * gap)),
                    qMax(1, qMin(maxH, area.height() - 2 * gap)));
    Plasma::placeQuick(m_quick, m_edge, gap);
    const QVariantMap bounds{{"width", m_quick->width()}, {"height", m_quick->height()},
                             {"gap", gap}, {"screenW", area.width()}, {"screenH", area.height()}};
    if (bounds != m_panelGeometry) {
        m_panelGeometry = bounds;
        emit panelGeometryChanged();
    }
}

void Session::configureTray()
{
    m_menu.addAction("Open main window", this, &Session::showMain);
    m_menu.addAction("Toggle Quick", this, &Session::toggleQuick);
    auto *submenu = m_menu.addMenu("App profile");
    auto rebuild = [this, submenu] {
        submenu->clear();
        const auto names = profiles();
        for (int i = 0; i < names.size(); ++i) {
            auto *item = submenu->addAction(names[i]);
            item->setCheckable(true);
            item->setChecked(profile() == i);
            connect(item, &QAction::triggered, this, [this, item, i] {
                setProfile(i);
                item->setChecked(profile() == i);
            });
            connect(this, &Session::settingsChanged, item, [this, i, item] {
                item->setChecked(profile() == i);
            });
        }
    };
    rebuild();
    connect(&m_book, &Profiles::namesChanged, this, rebuild);
    m_menu.addSeparator();
    m_menu.addAction("Quit OmaAsus Qt", this, &Session::quit);
    m_tray.setContextMenu(&m_menu);
    m_tray.setToolTip("OmaAsus Qt · " + sourceName());
    m_tray.setIcon(QApplication::windowIcon());
    connect(&m_tray, &QSystemTrayIcon::activated, this, &Session::activateTray);
    refreshTray();
    auto *watcher = new QDBusServiceWatcher("org.kde.StatusNotifierWatcher",
        QDBusConnection::sessionBus(), QDBusServiceWatcher::WatchForOwnerChange, this);
    connect(watcher, &QDBusServiceWatcher::serviceOwnerChanged, this, [this] {
        QTimer::singleShot(500, this, &Session::refreshTray);
    });
}

void Session::refreshTray()
{
    const bool available = QSystemTrayIcon::isSystemTrayAvailable();
    if (m_hasTray == available)
        return;
    m_hasTray = available;
    m_tray.setVisible(available);
    emit trayChanged();
    if (!available && m_main && !m_main->isVisible() && !m_quick->isVisible())
        showMain();
}

void Session::activateTray(QSystemTrayIcon::ActivationReason reason)
{
    if (reason == QSystemTrayIcon::Trigger)
        toggleQuick();
    else if (reason == QSystemTrayIcon::MiddleClick)
        showMain();
}

void Session::showMain()
{
    if (m_main->visibility() == QWindow::Minimized)
        m_main->showNormal();
    else
        m_main->show();
    m_main->requestActivate();
}

void Session::expand(int page)
{
    m_main->setProperty("page", qBound(0, page, 5));
    showMain();
    m_quick->hide();
}

void Session::toggleQuick()
{
    if (m_quick->isVisible()) {
        hideWindow(true);
    } else {
        fitQuick();
        m_quick->show();
        m_quick->requestActivate();
    }
}

void Session::hideWindow(bool quick)
{
    (quick ? m_quick : m_main)->hide();
    if (!m_hasTray && !m_main->isVisible() && !m_quick->isVisible()) {
        if (quick)
            showMain();
        else
            quit();
    }
}

void Session::quit()
{
    QCoreApplication::quit();
}

QString Session::shortcut() const
{
    return m_key.isEmpty() ? "Unassigned" : m_key.toString(QKeySequence::NativeText);
}

void Session::editShortcut()
{
    if (!m_canBind)
        return;
    QDialog dialog;
    dialog.setWindowTitle("Quick shortcut");
    QVBoxLayout layout(&dialog);
    QLabel message("Press a combination, then choose Use this key.");
    QKeySequenceEdit edit(m_key);
    edit.setMaximumSequenceLength(1);
    QDialogButtonBox buttons(QDialogButtonBox::Cancel);
    auto *save = buttons.addButton("Use this key", QDialogButtonBox::AcceptRole);
    auto *clear = buttons.addButton("Clear", QDialogButtonBox::ResetRole);
    layout.addWidget(&message);
    layout.addWidget(&edit);
    layout.addWidget(&buttons);
    connect(&buttons, &QDialogButtonBox::rejected, &dialog, &QDialog::reject);
    const auto apply = [&](const QKeySequence &key) {
        if (!Plasma::setShortcut(&m_toggle, key)) {
            message.setText("Shortcut unavailable. Try another combination.");
            return;
        }
        m_key = key;
        emit shortcutChanged();
        dialog.accept();
    };
    connect(save, &QPushButton::clicked, &dialog, [&] {
        if (!edit.keySequence().isEmpty())
            apply(edit.keySequence());
    });
    connect(clear, &QPushButton::clicked, &dialog, [&] { apply({}); });
    dialog.exec();
}
