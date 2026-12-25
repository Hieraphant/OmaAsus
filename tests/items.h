#pragma once

#include <QQuickItem>
#include <QQuickWindow>

// QML delegates can have different visual and QObject parents.
static QQuickItem *findItem(QQuickItem *parent, const QString &name)
{
    if (parent->objectName() == name)
        return parent;
    for (auto *child : parent->childItems())
        if (auto *found = findItem(child, name))
            return found;
    return nullptr;
}

static QQuickItem *item(QQuickWindow *window, const QString &name)
{
    return findItem(window->contentItem(), name);
}
