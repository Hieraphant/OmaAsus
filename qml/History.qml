pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."
import "Readings.js" as Readings

Rectangle {
    id: root
    required property var session
    readonly property bool tight: width < 460
    readonly property var channels: [
        { key: "cpu", label: "CPU Tctl", tint: Jade.mint },
        { key: "igpu", label: "Radeon 680M", tint: Jade.blue },
        { key: "dgpu", label: "RX 7700S", tint: Jade.amber }
    ]
    // Keep the familiar scale until a trace needs more room. Use all points
    // in the displayed history so a cooler sample cannot hide a recent peak.
    readonly property var samples: session.history
    readonly property var bounds: {
        let low = 30, high = 80
        for (const point of samples) {
            for (const channel of channels) {
                const value = point[channel.key]
                if (!Number.isFinite(value)) continue
                low = Math.min(low, value)
                high = Math.max(high, value)
            }
        }
        return {low, high}
    }
    readonly property real tick: 10 * Math.ceil((bounds.high - bounds.low) / 70)
    readonly property real axisLow: tick * Math.floor(bounds.low / tick)
    readonly property real axisHigh: tick * Math.ceil(bounds.high / tick)
    implicitHeight: tight ? 230 : 296
    radius: 10
    color: Jade.panel
    border.color: Jade.line
    ColumnLayout {
        anchors.fill: parent
        anchors.margins: root.tight ? 14 : 20
        spacing: 14
        Row {
            Layout.fillWidth: true
            spacing: 0
            Repeater {
                model: root.channels
                ColumnLayout {
                    id: seriesLabel
                    required property var modelData
                    width: parent.width / 3
                    spacing: 5
                    Row {
                        spacing: 6
                        Rectangle {
                            width: 7; height: 7; radius: 4
                            anchors.verticalCenter: parent.verticalCenter
                            color: seriesLabel.modelData.tint
                        }
                        Text {
                            text: seriesLabel.modelData.label
                            font.pixelSize: root.tight ? 11 : 13
                            color: Jade.muted
                        }
                    }
                    Text {
                        objectName: "temperature-" + seriesLabel.modelData.key
                        text: Readings.label(root.session.sample, seriesLabel.modelData.key, " °C")
                        Layout.fillWidth: true
                        minimumPixelSize: 10
                        fontSizeMode: Text.HorizontalFit
                        font.pixelSize: root.tight ? 21 : 28
                        font.weight: Font.DemiBold
                        color: seriesLabel.modelData.tint
                    }
                }
            }
        }
        Canvas {
            id: plot
            Layout.fillWidth: true
            Layout.fillHeight: true
            property var points: root.samples
            onPointsChanged: requestPaint()
            onVisibleChanged: if (visible) requestPaint()
            onPaint: {
                const ctx = getContext("2d")
                ctx.reset()
                const w = width - 1, h = height - 26, left = 34
                if (w <= left || h < 1 || points.length < 2) return
                const start = points[0].ms, end = points[points.length - 1].ms
                const x = t => left + (t - start) / Math.max(1, end - start) * (w - left)
                const lo = root.axisLow, hi = root.axisHigh
                const y = v => 7 + h * (hi - v) / (hi - lo)
                ctx.font = "11px sans-serif"
                ctx.fillStyle = "#a6beb4"
                ctx.strokeStyle = "#2e423b"
                ctx.lineWidth = 1
                for (let t = lo; t <= hi; t += root.tick) {
                    ctx.fillText(t + "°", 0, y(t) + 4)
                    ctx.beginPath()
                    ctx.moveTo(left, y(t))
                    ctx.lineTo(w, y(t))
                    ctx.stroke()
                }
                ctx.fillText("−" + Math.round((end - start) / 1000) + " s", left, height - 1)
                ctx.fillText("Now", w - 25, height - 1)
                ctx.lineWidth = 2
                ctx.lineJoin = "round"
                for (const series of root.channels) {
                    ctx.beginPath()
                    ctx.strokeStyle = series.tint.toString()
                    let drawing = false
                    for (const p of points) {
                        if (!Number.isFinite(p[series.key])) { drawing = false; continue }
                        if (!drawing) ctx.moveTo(x(p.ms), y(p[series.key]))
                        else ctx.lineTo(x(p.ms), y(p[series.key]))
                        drawing = true
                    }
                    ctx.stroke()
                }
            }
        }
    }
}
