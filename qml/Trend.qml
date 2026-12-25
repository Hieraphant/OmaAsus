pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts

// A gap in the native stream breaks only this series.
Canvas {
    id: plot
    required property var samples
    required property color tint
    Layout.fillWidth: true
    implicitHeight: 40
    onSamplesChanged: requestPaint()
    onVisibleChanged: if (visible) requestPaint()
    onPaint: {
        const g = getContext("2d")
        g.reset()
        g.lineWidth = 1
        g.strokeStyle = "#2e423b"
        for (const y of [2, height / 2, height - 2]) {
            g.beginPath()
            g.moveTo(0, y)
            g.lineTo(width, y)
            g.stroke()
        }
        if (!samples.length) return
        const first = samples[0].ms, last = samples[samples.length-1].ms
        let open = false, previousX = 0, previousY = 0
        g.strokeStyle = tint.toString()
        g.fillStyle = tint.toString()
        g.lineWidth = 2
        g.lineJoin = "round"
        for (const p of samples) {
            if (!Number.isFinite(p.value)) { open = false; continue }
            const x = last === first ? width : width * (p.ms - first) / (last - first)
            const y = 2 + (height - 4) * (1 - p.value / 100)
            if (!open) { previousX = x - 1; previousY = y }
            g.beginPath()
            g.moveTo(previousX, previousY)
            g.lineTo(x, y)
            g.stroke()
            g.lineTo(x, height)
            g.lineTo(previousX, height)
            g.closePath()
            g.globalAlpha = 0.14
            g.fill()
            g.globalAlpha = 1
            previousX = x; previousY = y; open = true
        }
    }
}
