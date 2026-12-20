#include "session.h"
#include "plasma.h"

#include <QActionGroup>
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
#include <QVBoxLayout>
#include <utility>

Session::Session(QObject *parent) : QObject(parent)
{
    m_clock.start();
    // Seed the graph from the same deterministic stream for a useful first frame.
    for (int i = -59; i < 0; ++i) {
        const auto point = sim_sample(30000 + i * 500);
        m_history.append(QVariantMap{{"cpu", point.cpu_c}, {"igpu", point.igpu_c},
                                    {"dgpu", point.dgpu_c}, {"ms", i * 500}});
    }
    tick();
    connect(&m_timer, &QTimer::timeout, this, &Session::tick);
    m_timer.setTimerType(Qt::PreciseTimer);
    m_timer.start(m_settings.interval_ms);
}

void Session::tick()
{
    const auto ms = m_clock.elapsed();
    const auto s = sim_sample(30000 + ms);
    publish(ms, {
        {"cpu", s.cpu_c}, {"igpu", s.igpu_c}, {"dgpu", s.dgpu_c},
        {"cpuLoad", s.cpu_load}, {"rxLoad", s.dgpu_load},
        {"cpuRpm", s.cpu_rpm}, {"gpuRpm", s.gpu_rpm},
        {"packageW", s.package_w}, {"rxW", s.dgpu_w}
    });
}

void Session::publish(qint64 ms, QVariantMap fresh, const QStringList &stale,
                      const QString &error)
{
    if (!m_current.isEmpty() && ms <= m_current.value("ms").toLongLong())
        return;
    for (const auto &key : stale)
        fresh.remove(key);
    // A stale value keeps its original time, even across repeated failures.
    QVariantMap times;
    const auto previous = m_current.value("times").toMap();
    for (auto it = fresh.cbegin(); it != fresh.cend(); ++it)
        times.insert(it.key(), ms);
    const bool hasSample = !fresh.isEmpty();
    fresh.insert("ms", ms);
    if (hasSample) {
        if (m_history.size() >= 60)
            m_history.removeFirst();
        m_history.append(fresh);
    }
    for (const auto &key : stale) {
        if (previous.contains(key)) {
            fresh.insert(key, m_current.value(key));
            times.insert(key, previous.value(key));
        }
    }
    fresh.insert("times", times);
    fresh.insert("stale", stale);
    fresh.insert("error", error);
    m_current = std::move(fresh);
    emit sampled();
}

void Session::setRate(int v)
{
    const auto next = sim_settings(v, brightness(), profile());
    if (next.hz == rate())
        return;
    m_settings = next;
    m_timer.start(m_settings.interval_ms);
    emit settingsChanged();
}

void Session::setBrightness(int v)
{
    const auto next = sim_settings(rate(), v, profile());
    if (next.brightness == brightness())
        return;
    m_settings = next;
    emit settingsChanged();
}

void Session::setProfile(int v)
{
    if (v < 0 || v >= profiles().size() || v == profile())
        return;
    m_settings = sim_settings(rate(), brightness(), v);
    emit settingsChanged();
}

bool Session::load()
{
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
}

void Session::configureTray()
{
    m_menu.addAction("Open main window", this, &Session::showMain);
    m_menu.addAction("Toggle Quick", this, &Session::toggleQuick);
    auto *submenu = m_menu.addMenu("App profile");
    auto *group = new QActionGroup(submenu);
    for (int i = 0; i < profiles().size(); ++i) {
        auto *item = submenu->addAction(profiles().at(i));
        item->setCheckable(true);
        group->addAction(item);
        item->setChecked(profile() == i);
        connect(item, &QAction::triggered, this, [this, i] { setProfile(i); });
        connect(this, &Session::settingsChanged, item, [this, i, item] {
            item->setChecked(profile() == i);
        });
    }
    m_menu.addSeparator();
    m_menu.addAction("Quit OmaAsus Qt", this, &Session::quit);
    m_tray.setContextMenu(&m_menu);
    m_tray.setToolTip("OmaAsus Qt · Simulation");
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
