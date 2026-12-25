pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."
import "Requests.js" as Req

ColumnLayout {
    id: root
    required property var points
    property bool compact: false
    // Discard a drag preview when the other window replaces this curve.
    onPointsChanged: if (drag.pressed && drag.initial.length && JSON.stringify(points) !== JSON.stringify(drag.initial)) stop()
    property var moving: []
    readonly property var shown: moving.length ? moving : points
    property int selected: 0
    readonly property var point: shown[selected]
    signal finished(var curve)
    Layout.fillWidth: true
    spacing: 9
    function move(t, duty) {
        if (points.length === 8) finished(Req.movePoint(points,selected,t,duty))
    }
    function stop() { drag.initial = []; moving = []; selected = 0 }
    Note {
        text: root.point ? "Point " + (root.selected+1) + "     " + root.point[0] + " °C   ·   " + root.point[1] +
              "%   ·   PWM " + Math.round(root.point[1] * 255 / 100) : "No complete curve. Select a preset to start."
        color: root.point ? Jade.mint : Jade.amber; font.weight: Font.DemiBold
    }
    Canvas {
        id: plot
        objectName: "curvePlot"
        readonly property real xOrigin: 33
        readonly property real yOrigin: 14
        readonly property real w: Math.max(1,width-xOrigin-20)
        readonly property real h: Math.max(1,height-yOrigin-29)
        Layout.fillWidth: true
        implicitHeight: root.compact ? 178 : width < 400 ? 230 : 287
        activeFocusOnTab: true
        Accessible.name: "Fan curve. Tab through points below or use arrows for the selected point."
        function px(i) { return xOrigin + root.shown[i][0] * w/100 }
        function py(i) { return yOrigin + (100-root.shown[i][1]) * h/100 }
        function nearest(x,y) {
            let index=0, best=Infinity
            for (let i=0; i<root.shown.length; ++i) {
                const dx=x-px(i), dy=y-py(i), d=dx*dx+dy*dy
                if (d<best) { best=d; index=i }
            }
            return index
        }
        Keys.onPressed: event => {
            if (!root.point) return
            const x = (event.key === Qt.Key_Right ? 1 : event.key === Qt.Key_Left ? -1 : 0)
            const y = (event.key === Qt.Key_Up ? 1 : event.key === Qt.Key_Down ? -1 : 0)
            if (!x && !y) return
            event.accepted = true
            root.move(root.point[0]+x, root.point[1]+y)
        }
        onPaint: {
            const g = getContext("2d")
            g.reset()
            g.font = "11px sans-serif"
            g.lineWidth = 1
            g.fillStyle = "#b2c7bf"
            g.strokeStyle = "#30453e"
            for (let i=0; i<=100; i+=20) {
                const x=xOrigin+i*w/100, y=yOrigin+(100-i)*h/100
                g.fillText(i+"%",0,y+4)
                g.fillText(i+"°",x-10,height-6)
                g.beginPath()
                g.moveTo(xOrigin,y); g.lineTo(xOrigin+w,y)
                g.moveTo(x,yOrigin); g.lineTo(x,yOrigin+h)
                g.stroke()
            }
            if (root.shown.length !== 8) return
            g.beginPath()
            g.moveTo(xOrigin,py(0))
            for (let i=0; i<8; ++i) g.lineTo(px(i),py(i))
            g.lineTo(xOrigin+w,py(7))
            g.strokeStyle = "#85e5bd"; g.lineWidth = 2.5; g.stroke()
            g.lineTo(xOrigin+w,yOrigin+h); g.lineTo(xOrigin,yOrigin+h); g.closePath()
            g.fillStyle = "rgba(133,229,189,0.09)"; g.fill()
            for (let i=0; i<=8; ++i) {
                const active=i===8, j=active?root.selected:i
                if (!active && j===root.selected) continue
                g.beginPath(); g.arc(px(j),py(j),active?7:5,0,Math.PI*2)
                g.strokeStyle = active ? "#ecc389" : "#85e5bd"
                g.fillStyle = active ? "#ecc389" : "#16211f"
                g.fill(); g.stroke()
            }
        }
        MouseArea {
            id: drag
            anchors.fill: parent
            enabled: root.points.length === 8
            preventStealing: true
            cursorShape: pressed ? Qt.ClosedHandCursor : Qt.OpenHandCursor
            property var initial: []
            onPressed: mouse => {
                plot.forceActiveFocus()
                root.selected = plot.nearest(mouse.x,mouse.y)
                initial = root.points
            }
            onPositionChanged: mouse => {
                if (!pressed || initial.length !== 8) return
                root.moving = Req.movePoint(initial,root.selected,100*(mouse.x-plot.xOrigin)/plot.w,
                                            100-100*(mouse.y-plot.yOrigin)/plot.h)
            }
            onReleased: {
                initial = []
                if (root.moving.length === 8) root.finished(root.moving)
                root.moving = []
            }
            onCanceled: { initial = []; root.moving = [] }
        }
    }
    onShownChanged: plot.requestPaint()
    onSelectedChanged: plot.requestPaint()
    GridLayout {
        Layout.fillWidth: true
        rowSpacing: 5; columnSpacing: 4
        columns: width < 320 ? 3 : width < 645 ? 4 : 8
        Repeater {
            model: root.shown.length
            JadeButton {
                required property int index
                Layout.fillWidth: true; Layout.preferredWidth: 1
                text: (root.shown[index] ?? []).join("° / ") + "%"
                font.pixelSize: 11
                selected: index === root.selected
                onClicked: { root.selected = index; plot.forceActiveFocus() }
            }
        }
    }
    Note { text: "Drag a point or select it and use the arrow keys. Duty ranges from 0 to 100%." }
}
