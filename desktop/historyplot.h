#pragma once
#include <QQuickPaintedItem>
#include <QPointer>
#include "telemetry.h"

class Session;
using Series = QList<PointView>;
using History = QMap<QString, Series>;

// Snapshot data only. Rendering never polls the feed or touches a JS engine.
class HistoryPlot : public QQuickPaintedItem {
    Q_OBJECT
    Q_PROPERTY(QObject *session READ session WRITE setSession)
    Q_PROPERTY(QStringList keys MEMBER keys NOTIFY plotChanged)
    Q_PROPERTY(QList<QColor> colors MEMBER colors NOTIFY plotChanged)
    Q_PROPERTY(bool trend MEMBER trend NOTIFY plotChanged)
    Q_PROPERTY(double low READ low NOTIFY boundsChanged)
    Q_PROPERTY(double high READ high NOTIFY boundsChanged)
public:
    HistoryPlot();
    void paint(QPainter *) override;
    double low() const { return floor; }
    double high() const { return ceiling; }
    QObject *session() const;
    void setSession(QObject *);
    const QList<Series> &samples() const { return lines; }
signals:
    void plotChanged();
    void boundsChanged();
private:
    void refresh();
    QPointer<Session> owner;
    QStringList keys;
    QList<QColor> colors;
    QList<Series> lines;
    bool trend = false, watts = false;
    double floor = 30, ceiling = 80, tick = 10;
    qint64 first = 0, last = 0;
};
