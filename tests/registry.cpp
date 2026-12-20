#include "plasma.h"

#include <QAction>
#include <QHash>

// Link only into recorder-test. The real dialog and action still belong to
// Session. Simulate exclusive reservations without claiming any desktop keys.
namespace Plasma {

static QHash<QAction *, QKeySequence> bindings;

bool supportsPlacement() { return false; }
bool placeQuick(QQuickWindow *, int, int) { return false; }
bool supportsShortcut() { return true; }

QKeySequence registeredShortcut(QAction *action)
{
    return bindings.value(action);
}

bool setShortcut(QAction *action, const QKeySequence &key)
{
    if (key.isEmpty()) {
        bindings.remove(action);
        return true;
    }
    if (bindings.key(key, action) != action)
        return false;
    bindings.insert(action, key);
    return true;
}

} // namespace Plasma
