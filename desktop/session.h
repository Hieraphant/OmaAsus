#pragma once

#include "simulation.h"
#include <QAction>
#include <QElapsedTimer>
#include <QMenu>
#include <QSystemTrayIcon>
#include <QTimer>
#include <QVariantMap>
#include <QQmlApplicationEngine>

class QQuickWindow;

// The only owner of sampling, profiles, shortcut and window lifecycle.
// QML page selection stays local to each window.
class Session final : public QObject {
    Q_OBJECT
    Q_PROPERTY(QVariantMap sample READ sample NOTIFY sampled)
    Q_PROPERTY(QVariantList history READ history NOTIFY sampled)
    Q_PROPERTY(int rate READ rate WRITE setRate NOTIFY settingsChanged)
    Q_PROPERTY(int profile READ profile WRITE setProfile NOTIFY settingsChanged)
    Q_PROPERTY(int brightness READ brightness WRITE setBrightness NOTIFY settingsChanged)
    Q_PROPERTY(QStringList profiles READ profiles CONSTANT)
    Q_PROPERTY(int edge READ edge WRITE setEdge NOTIFY layoutChanged)
    Q_PROPERTY(int panelWidth READ panelWidth WRITE setPanelWidth NOTIFY layoutChanged)
    Q_PROPERTY(int panelHeight READ panelHeight WRITE setPanelHeight NOTIFY layoutChanged)
    Q_PROPERTY(int margin READ margin WRITE setMargin NOTIFY layoutChanged)
    Q_PROPERTY(int alpha READ alpha WRITE setAlpha NOTIFY layoutChanged)
    Q_PROPERTY(bool placementAvailable READ placementAvailable CONSTANT)
    Q_PROPERTY(bool shortcutAvailable READ shortcutAvailable CONSTANT)
    Q_PROPERTY(QString shortcut READ shortcut NOTIFY shortcutChanged)
    Q_PROPERTY(bool trayAvailable READ trayAvailable NOTIFY trayChanged)

public:
    explicit Session(QObject *parent = nullptr);
    bool load();
    QQuickWindow *mainWindow() const { return m_main; }
    QQuickWindow *quickWindow() const { return m_quick; }
    QVariantMap sample() const { return m_current; }
    // One frame for both windows. Missing fields are unavailable. A missed
    // refresh can retain a named value for display without graphing it again.
    void publish(qint64 ms, QVariantMap fresh, const QStringList &stale = {},
                 const QString &error = {});
    QVariantList history() const { return m_history; }
    int rate() const { return m_settings.hz; }
    int profile() const { return m_settings.profile; }
    int brightness() const { return m_settings.brightness; }
    void setRate(int value);
    void setProfile(int value);
    void setBrightness(int value);
    QStringList profiles() const { return {"Power saver", "Balanced", "Performance"}; }

    int edge() const { return m_edge; }
    int panelWidth() const { return m_width; }
    int panelHeight() const { return m_height; }
    int margin() const { return m_margin; }
    int alpha() const { return m_alpha; }
    void setEdge(int v) { updateLayout(m_edge, qBound(0, v, 2)); }
    void setPanelWidth(int v) { updateLayout(m_width, qBound(360, v, 640)); }
    void setPanelHeight(int v) { updateLayout(m_height, qBound(390, v, 1600)); }
    void setMargin(int v) { updateLayout(m_margin, qBound(0, v, 64)); }
    void setAlpha(int v) { updateLayout(m_alpha, qBound(50, v, 100)); }
    bool placementAvailable() const;
    bool shortcutAvailable() const { return m_canBind; }
    QString shortcut() const;
    bool trayAvailable() const { return m_hasTray; }
    Q_INVOKABLE void editShortcut();
    Q_INVOKABLE void expand(int page);
    Q_INVOKABLE void hideWindow(bool quick);
    Q_INVOKABLE void quit();

public slots:
    void showMain();
    void toggleQuick();
    void activateTray(QSystemTrayIcon::ActivationReason reason);

signals:
    void sampled();
    void settingsChanged();
    void layoutChanged();
    void shortcutChanged();
    void trayChanged();

private:
    void tick();
    void updateLayout(int &target, int value);
    void fitQuick();
    void configureTray();
    void refreshTray();

    SimSettings m_settings = sim_settings(2, 2, 1);
    int m_edge = 2, m_width = 560, m_height = 1040, m_margin = 16, m_alpha = 97;
    QElapsedTimer m_clock;
    QTimer m_timer;
    QVariantList m_history;
    QVariantMap m_current;
    QMenu m_menu;
    QSystemTrayIcon m_tray;
    QAction m_toggle;
    QKeySequence m_key;
    bool m_canBind = false, m_hasTray = false;
    QQuickWindow *m_main = nullptr, *m_quick = nullptr;
    QQmlApplicationEngine m_engine;
};
