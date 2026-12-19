#pragma once

#include "session.h"
#include <utility>

// Publish the action object before claiming the bus name. A second launch
// during QML loading can then queue its action without touching a null window.
class Launcher final : public QObject {
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.omaasus.QtHarness")
public:
    void start(Session &session, bool quick)
    {
        m_session = &session;
        dispatch(quick);
        for (bool request : std::as_const(m_pending))
            dispatch(request);
        m_pending.clear();
    }
public slots:
    Q_SCRIPTABLE void ToggleQuick() { dispatch(true); }
    Q_SCRIPTABLE void ShowMain() { dispatch(false); }
private:
    void dispatch(bool quick)
    {
        if (!m_session)
            m_pending.append(quick);
        else if (quick)
            m_session->toggleQuick();
        else
            m_session->showMain();
    }

    Session *m_session = nullptr;
    QList<bool> m_pending;
};
