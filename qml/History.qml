pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."
import "Readings.js" as Readings

Rectangle {
    id: root
    required property var session
    property bool compact: false
    readonly property bool tight: width < 460
    readonly property bool mini: power && width < 154
    property bool processor: false
    property bool power: false
    readonly property var channels: {
        if (power) return [{key: "apu.fast.value", label: "PPT fast · RyzenAdj", tint: Jade.blue}]
        const cpu = {key: "cpu.tctl", label: "CPU Tctl", tint: Jade.mint}
        return processor ? [cpu] : [
            cpu,
            {key: "igpu.edge", label: "Radeon 680M", tint: Jade.blue},
            {key: "rx.edge", label: "RX 7700S", tint: Jade.amber}
        ]
    }
    // Each trace keeps its own timestamps and missing slots. Keep the familiar
    // scale unless the displayed history needs more room, including old peaks.
    readonly property var samples: session.traces
    readonly property var bounds: {
        let low = power ? 0 : 30, high = power ? 50 : 80
        let start = Infinity, end = -Infinity
        for (const channel of channels) {
            for (const point of samples[channel.key] ?? []) {
                start = Math.min(start, point.ms)
                end = Math.max(end, point.ms)
                const value = point.value
                if (!Number.isFinite(value)) continue
                low = Math.min(low, value)
                high = Math.max(high, value)
            }
        }
        return {low, high, start, end}
    }
    readonly property real tick: 10 * Math.ceil((bounds.high - bounds.low) / 70)
    readonly property real axisLow: tick * Math.floor(bounds.low / tick)
    readonly property real axisHigh: tick * Math.ceil(bounds.high / tick)
    implicitHeight: compact ? 142 : processor ? 185 : power ? 144 : 192
    radius: 10
    color: Jade.panel
    border.color: Jade.line
    ColumnLayout {
        anchors.fill: parent
        anchors.margins: root.compact ? 9 : 14
        spacing: root.compact ? 4 : 8
        Row {
            Layout.fillWidth: true
            spacing: 0
            Repeater {
                model: root.channels
                ColumnLayout {
                    id: seriesLabel
                    required property var modelData
                    width: parent.width / root.channels.length
                    spacing: 5
                    Row {
                        spacing: 6
                        Rectangle {
                            width: 7; height: 7; radius: 4
                            anchors.verticalCenter: parent.verticalCenter
                            color: seriesLabel.modelData.tint
                        }
                        Text {
                            objectName: "legend-" + seriesLabel.modelData.key
                            text: root.mini ? "PPT fast" : seriesLabel.modelData.label
                            font.pixelSize: root.tight ? 11 : 13
                            color: Jade.muted
                        }
                    }
                    Text {
                        objectName: "plot-" + seriesLabel.modelData.key
                        text: Readings.label(root.session.readings[seriesLabel.modelData.key])
                        Layout.fillWidth: true
                        minimumPixelSize: 10
                        fontSizeMode: Text.HorizontalFit
                        font.pixelSize: root.compact ? 17 : root.tight ? 21 : 25
                        font.weight: Font.DemiBold
                        color: seriesLabel.modelData.tint
                    }
                }
            }
        }
        Note {
            text: root.channels.map(c => {
                const issue = Readings.problem(root.session.readings[c.key])
                return issue ? c.label + " · " + issue : ""
            }).filter(Boolean).join("  ")
            visible: text.length > 0
            color: Jade.amber
            font.pixelSize: 11
        }
        Canvas {
            id: plot
            Layout.fillWidth: true
            Layout.fillHeight: true
            property var points: root.samples
            onPointsChanged: requestPaint()
            onAvailableChanged: if (available) requestPaint()
            onCanvasSizeChanged: requestPaint()
            Component.onCompleted: Qt.callLater(requestPaint)
            onVisibleChanged: if (visible) requestPaint()
            onPaint: {
                const ctx = getContext("2d")
                ctx.reset()
                const w = width - 2, h = height - 26, left = 38
                if (w <= left || h < 1 || !Number.isFinite(root.bounds.start)) return
                const start = root.bounds.start, end = root.bounds.end
                const x = t => start === end ? w : left + (t - start) / (end - start) * (w - left)
                const lo = root.axisLow, hi = root.axisHigh
                const y = v => 7 + h * (hi - v) / (hi - lo)
                ctx.font = "11px sans-serif"
                ctx.fillStyle = "#a6beb4"
                ctx.strokeStyle = "#2e423b"
                ctx.lineWidth = 1
                for (let t = lo; t <= hi; t += root.tick) {
                    ctx.fillText(t + (root.power ? " W" : "°"), 0, y(t) + 4)
                    ctx.beginPath()
                    ctx.moveTo(left, y(t))
                    ctx.lineTo(w, y(t))
                    ctx.stroke()
                }
                const seconds = (end - start) / 1000
                // At 360 px the PPT card is barely 100 px wide. Use the full
                // baseline for time labels and keep the unit on the y axis.
                const age = "−" + seconds.toFixed(seconds < 10 ? 1 : 0) + " s"
                const origin = root.mini ? 0 : left
                const endLabel = w < 102 ? "Now" : "Latest"
                const labelX = w - Math.ceil(ctx.measureText(endLabel).width)
                if (seconds > 0 && origin + ctx.measureText(age).width + 3 <= labelX)
                    ctx.fillText(age, origin, height - 1)
                ctx.fillText(endLabel, labelX, height - 1)
                ctx.lineWidth = 2
                ctx.lineJoin = "round"
                for (const series of root.channels) {
                    ctx.beginPath()
                    ctx.strokeStyle = series.tint.toString()
                    let drawing = false
                    for (const p of points[series.key] ?? []) {
                        if (!Number.isFinite(p.value)) { drawing = false; continue }
                        if (!drawing) {
                            ctx.moveTo(x(p.ms) - 1, y(p.value))
                            ctx.lineTo(x(p.ms), y(p.value))
                        } else ctx.lineTo(x(p.ms), y(p.value))
                        drawing = true
                    }
                    ctx.stroke()
                }
            }
        }
    }
}
