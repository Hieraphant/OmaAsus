#pragma once

#include <QKeySequence>

class QAction;
class QQuickWindow;

namespace Plasma {

// Quick is a separate window. Configure it before its first show, then
// reapply when the selected anchor, size, screen or margin changes.
// 0 = top left, 1 = top center, 2 = top right.
bool supportsPlacement();
bool placeQuick(QQuickWindow *window, int edge, int margin);

// Use one long-lived action with a stable object name. An empty key clears it.
bool supportsShortcut();
QKeySequence registeredShortcut(QAction *action);
bool setShortcut(QAction *action, const QKeySequence &sequence);

} // namespace Plasma
