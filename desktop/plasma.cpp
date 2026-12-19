#include "plasma.h"

#include <QAction>
#include <QGuiApplication>
#include <QQuickWindow>
#include <QScreen>

#if defined(HAVE_LAYER_SHELL_QT) || defined(HAVE_KGLOBALACCEL)
#include <QDBusConnection>
#include <QDBusConnectionInterface>
#include <QDBusReply>

static bool running(const QString &name)
{
    auto *bus = QDBusConnection::sessionBus().interface();
    return bus && bus->isServiceRegistered(name).value();
}
#endif

#ifdef HAVE_LAYER_SHELL_QT
#include <LayerShellQt/Window>
#endif
#ifdef HAVE_KGLOBALACCEL
#include <KGlobalAccel>
#endif

namespace Plasma {

bool supportsPlacement()
{
    const QString platform = QGuiApplication::platformName();
#ifdef HAVE_LAYER_SHELL_QT
    // The window role is fixed for the lifetime of the surface. Do not probe
    // D-Bus repeatedly while the user drags the margin or width slider.
    static const bool plasmaWayland = platform.startsWith(QStringLiteral("wayland"))
        && running(QStringLiteral("org.kde.KWin"));
    if (plasmaWayland)
        return true;
#endif
    return platform == QStringLiteral("xcb");
}

bool placeQuick(QQuickWindow *window, int edge, int margin)
{
    if (!window || !window->screen() || edge < 0 || edge > 2 || !supportsPlacement())
        return false;

    const QRect area = window->screen()->availableGeometry();
    if (area.isEmpty())
        return false;
    const int gap = qBound(0, margin, qMin(area.width(), area.height()) / 25);
    const int dx = qMax(0, area.width() - window->width());
    const int inset = qMin(gap, dx / 2);
    const int top = qMin(gap, qMax(0, area.height() - window->height()));

#ifdef HAVE_LAYER_SHELL_QT
    if (QGuiApplication::platformName().startsWith(QStringLiteral("wayland"))) {
        // Only Quick gets the layer role. The main window remains a normal
        // desktop application and KWin continues to manage its placement.
        using Layer = LayerShellQt::Window;
        auto *layer = Layer::get(window);
        if (!layer)
            return false;
        Layer::Anchors anchors = Layer::AnchorTop;
        if (edge == 0)
            anchors |= Layer::AnchorLeft;
        if (edge == 2)
            anchors |= Layer::AnchorRight;
        layer->setScope(QStringLiteral("fa617nt-quick"));
        layer->setLayer(Layer::LayerTop);
        layer->setExclusiveZone(0);
        layer->setKeyboardInteractivity(Layer::KeyboardInteractivityOnDemand);
        layer->setAnchors(anchors);
        layer->setMargins(QMargins(edge == 0 ? inset : 0, top, edge == 2 ? inset : 0, 0));
        window->requestUpdate();
        return true;
    }
#endif
    const int x = edge == 0 ? inset : (edge == 1 ? dx / 2 : dx - inset);
    window->setPosition(area.topLeft() + QPoint(x, top));
    return true;
}

bool supportsShortcut()
{
#ifdef HAVE_KGLOBALACCEL
    return running(QStringLiteral("org.kde.kglobalaccel"));
#else
    return false;
#endif
}

QKeySequence registeredShortcut(QAction *action)
{
#ifdef HAVE_KGLOBALACCEL
    if (action && !action->objectName().isEmpty() && supportsShortcut()) {
        auto *accel = KGlobalAccel::self();
        if (!accel->hasShortcut(action))
            accel->setShortcut(action, {}, KGlobalAccel::Autoloading);
        return accel->shortcut(action).value(0);
    }
#else
    Q_UNUSED(action)
#endif
    return {};
}

bool setShortcut(QAction *action, const QKeySequence &sequence)
{
#ifdef HAVE_KGLOBALACCEL
    if (!action || action->objectName().isEmpty() || !supportsShortcut())
        return false;
    const auto current = registeredShortcut(action);
    if (current == sequence)
        return true;
    if (!sequence.isEmpty() && !KGlobalAccel::isGlobalShortcutAvailable(sequence))
        return false;

    auto *accel = KGlobalAccel::self();
    const auto previous = accel->shortcut(action);
    QList<QKeySequence> keys;
    if (!sequence.isEmpty())
        keys.append(sequence);
    if (!accel->setShortcut(action, keys, KGlobalAccel::NoAutoloading))
        return false;
    // A binding can become unavailable between the check and registration.
    // KDE drops conflicting keys even when the API call succeeds.
    if (accel->shortcut(action).value(0) != sequence) {
        accel->setShortcut(action, previous, KGlobalAccel::NoAutoloading);
        return false;
    }
    return true;
#else
    Q_UNUSED(action)
    Q_UNUSED(sequence)
    return false;
#endif
}

} // namespace Plasma
