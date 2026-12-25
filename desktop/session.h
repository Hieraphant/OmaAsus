#pragma once

#include "telemetry.h"
#include "profiles.h"
#include "execution.h"
#include "historyplot.h"
#include <QElapsedTimer>
#include <QSet>
#include <QAction>
#include <memory>
#include <QMenu>
#include <QSystemTrayIcon>
#include <QTimer>
#include <QVariantMap>
#include <QQmlApplicationEngine>

class QQuickWindow;

// Both windows share the Rust feed, profiles, shortcut and window lifecycle.
// QML page selection stays local to each window.
class Session final : public QObject {
    Q_OBJECT
    Q_PROPERTY(QJSValue readings READ qmlReadings NOTIFY sampled)
    Q_PROPERTY(QVariantMap report READ report NOTIFY sampled)
    Q_PROPERTY(QJSValue overview READ overview NOTIFY sampled)
    Q_PROPERTY(QVariantMap routes READ routes NOTIFY routesChanged)
    Q_PROPERTY(QString sourceName READ sourceName CONSTANT)
    Q_PROPERTY(int rate READ rate WRITE setRate NOTIFY settingsChanged)
    Q_PROPERTY(int profile READ profile WRITE setProfile NOTIFY settingsChanged)
    Q_PROPERTY(int brightness READ brightness WRITE setBrightness NOTIFY settingsChanged)
    Q_PROPERTY(QStringList profiles READ profiles NOTIFY settingsChanged)
    Q_PROPERTY(Execution *execution READ execution CONSTANT)
    Q_PROPERTY(Profiles *book READ book CONSTANT)
    Q_PROPERTY(QString modePreview READ modePreview NOTIFY previewChanged)
    Q_PROPERTY(int edge READ edge WRITE setEdge NOTIFY layoutChanged)
    Q_PROPERTY(int panelWidth READ panelWidth WRITE setPanelWidth NOTIFY layoutChanged)
    Q_PROPERTY(int panelHeight READ panelHeight WRITE setPanelHeight NOTIFY layoutChanged)
    Q_PROPERTY(QVariantMap panelGeometry MEMBER m_panelGeometry NOTIFY panelGeometryChanged)
    Q_PROPERTY(int margin READ margin WRITE setMargin NOTIFY layoutChanged)
    Q_PROPERTY(int alpha READ alpha WRITE setAlpha NOTIFY layoutChanged)
    Q_PROPERTY(bool placementAvailable READ placementAvailable CONSTANT)
    Q_PROPERTY(bool shortcutAvailable READ shortcutAvailable CONSTANT)
    Q_PROPERTY(QString shortcut READ shortcut NOTIFY shortcutChanged)
    Q_PROPERTY(bool trayAvailable READ trayAvailable NOTIFY trayChanged)

public:
    explicit Session(bool live = false, const QString &fixture = {}, const QString &simulationDir = {},
                     bool mockHardware = false);
    ~Session() override;
    bool load();
    QQuickWindow *mainWindow() const { return m_main; }
    QQuickWindow *quickWindow() const { return m_quick; }
    QJSValue qmlReadings();
    QJSValue overview();
    const History &history() const { return m_traces; }
    QVariantMap readings() const { return m_readings; }
    QVariantMap report() const { return m_report; }
    QVariantMap traces() const;
    QVariantMap routes() const { return m_routes; }
    QString sourceName() const { return m_sourceName; }
    int rate() const { return m_rate; }
    int profile() const { return m_book.active(); }
    int brightness() const;
    void setRate(int value);
    void setProfile(int value);
    void setBrightness(int value);
    QStringList profiles() const { return m_book.names(); }

    Execution *execution() { return &m_execution; }
    Q_INVOKABLE void confirmMode();
    Profiles *book() { return &m_book; }
    QString modePreview() const { return m_preview; }
    Q_INVOKABLE void previewMode(int target);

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
    Q_INVOKABLE void refresh(int page) { feed_refresh(m_feed.get(), page); }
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
    void previewChanged();
    void tracesChanged();
    void routesChanged();
    void settingsChanged();
    void layoutChanged();
    void panelGeometryChanged();
    void shortcutChanged();
    void trayChanged();

private slots:
    void syncDemand();

private:
    void present();
    void setReadings(QVariantMap fields);
    void updateLayout(int &target, int value);
    void fitQuick();
    void configureTray();
    void refreshTray();

    std::unique_ptr<FeedHandle, decltype(&feed_close)> m_feed;
    const QString m_sourceName;
    Profiles m_book;
    Execution m_execution;
    int m_target = -1, m_waitMask = 0;
    quint64 m_generation = 0;
    QElapsedTimer m_swaps;
    QSet<qint64> m_rxGaps;
    qint64 m_lastRx = -1;
    QString m_preview, m_startMode;
    int m_rate = 2;
    QVariantMap m_panelGeometry;
    int m_edge = 2, m_width = 560, m_height = 1040, m_margin = 16, m_alpha = 97;
    QTimer m_display;
    QVariantMap m_readings, m_report, m_routes;
    History m_traces;
    QMenu m_menu;
    QSystemTrayIcon m_tray;
    QAction m_toggle;
    QKeySequence m_key;
    bool m_canBind = false, m_hasTray = false;
    QQuickWindow *m_main = nullptr, *m_quick = nullptr;
    QJSValue m_qmlReadings, m_overview;
    QQmlApplicationEngine m_engine;
};
