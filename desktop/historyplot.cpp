#include "historyplot.h"
#include "session.h"
#include <QPainter>
#include <QPainterPath>
#include <cmath>

HistoryPlot::HistoryPlot()
{
    connect(this, &HistoryPlot::plotChanged, this, &HistoryPlot::refresh);
}

QObject *HistoryPlot::session() const { return owner; }

void HistoryPlot::setSession(QObject *value)
{
    if (owner)
        disconnect(owner, nullptr, this, nullptr);
    owner = qobject_cast<Session *>(value);
    if (owner)
        connect(owner, &Session::tracesChanged, this, &HistoryPlot::refresh);
    refresh();
}

void HistoryPlot::refresh()
{
    if (!owner || keys.isEmpty())
        return;
    watts = keys.first() == "apu.fast.value";
    double lo = watts ? 0 : 30, hi = watts ? 50 : 80;
    first = std::numeric_limits<qint64>::max();
    last = 0;
    lines.clear();
    for (const auto &key : keys) {
        const auto series = owner->history().value(key);
        lines.append(series); // implicitly shared, also safe during render synchronization
        if (series.isEmpty())
            continue;
        first = qMin(first, qint64(series.first().ms));
        last = qMax(last, qint64(series.last().ms));
        if (!trend) {
            for (const auto &p : series) {
                if (std::isfinite(p.value)) {
                    lo = qMin(lo, p.value);
                    hi = qMax(hi, p.value);
                }
            }
        }
    }
    const auto oldLow = floor, oldHigh = ceiling;
    tick = 10 * std::ceil((hi - lo) / 70);
    floor = trend ? 0 : tick * std::floor(lo / tick);
    ceiling = trend ? 100 : tick * std::ceil(hi / tick);
    if (floor != oldLow || ceiling != oldHigh)
        emit boundsChanged();
    update();
}

void HistoryPlot::paint(QPainter *p)
{
    const double w = width() - (trend ? 0 : 2), h = height() - (trend ? 4 : 26);
    const double left = trend ? 0 : 38;
    if (w <= left || h < 1 || (!trend && first > last))
        return;
    const auto y = [&](double v) { return (trend ? 2 : 7) + h * (ceiling - v) / (ceiling - floor); };
    const auto x = [&](qint64 t) { return first == last ? w : left + (w-left)*(t-first)/(last-first); };
    p->setRenderHint(QPainter::Antialiasing);
    const QColor grid("#2e423b"), text("#a6beb4");
    if (trend) {
        p->setPen(grid);
        for (double v : {0., 50., 100.})
            p->drawLine(QLineF(0, y(v), w, y(v)));
    } else {
        QFont font("sans-serif");
        font.setPixelSize(11);
        p->setFont(font);
        for (double v = floor; v <= ceiling; v += tick) {
            p->setPen(text);
            p->drawText(QPointF(0, y(v)+4), QString::number(v) + (watts ? " W" : "°"));
            p->setPen(grid);
            p->drawLine(QLineF(left, y(v), w, y(v)));
        }
        p->setPen(text);
        const double seconds = (last - first) / 1000.;
        const QString age = "−" + QString::number(seconds, 'f', seconds < 10 ? 1 : 0) + " s";
        const QString label = w < 102 ? "Now" : "Latest";
        const int origin = watts && width() < 130 ? 0 : int(left);
        const auto pos = w - p->fontMetrics().horizontalAdvance(label);
        if (seconds > 0 && origin + p->fontMetrics().horizontalAdvance(age) + 3 <= pos)
            p->drawText(QPointF(origin, height()-1), age);
        p->drawText(QPointF(pos, height()-1), label);
    }
    for (int i = 0; i < lines.size() && i < colors.size(); ++i) {
        QPainterPath path;
        auto fill = colors[i];
        fill.setAlphaF(.14);
        p->setPen(QPen(colors[i], 2, Qt::SolidLine, Qt::FlatCap, Qt::RoundJoin));
        auto flush = [&] {
            if (path.isEmpty())
                return;
            p->drawPath(path);
            if (trend) {
                path.lineTo(path.currentPosition().x(), height());
                path.lineTo(path.elementAt(0).x, height());
                path.closeSubpath();
                p->fillPath(path, fill);
            }
            path.clear();
        };
        for (const auto &point : lines.at(i)) {
            if (!std::isfinite(point.value)) {
                flush(); // never interpolate across a missing reading
                continue;
            }
            const QPointF pos(x(point.ms), y(point.value));
            if (path.isEmpty())
                path.moveTo(pos - QPointF(1, 0));
            path.lineTo(pos);
        }
        flush();
    }
}
