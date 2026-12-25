import QtQuick
import QtQuick.Layouts
import "."
import "Readings.js" as Readings

// The fan scale is an observed session peak, never a rated maximum.
ColumnLayout {
    id: root
    required property var field
    property color tint: Jade.mint
    readonly property bool fan: field?.unit === "rpm"
    readonly property real maximum: fan ? (field?.peak ?? 0) : 100
    readonly property bool fresh: Number.isFinite(field?.value) && !field.stale
    spacing: 5
    Rectangle {
        Layout.fillWidth: true
        implicitHeight: 5
        radius: 3
        color: Jade.line
        Rectangle {
            visible: root.fresh
            width: visible && root.maximum > 0
                ? parent.width * Math.max(0, Math.min(1, root.field.value / root.maximum)) : 0
            height: parent.height
            radius: 3
            color: root.tint
        }
    }
    Text {
        visible: root.fan
        Layout.fillWidth: true
        text: Number.isFinite(root.field?.peak) ? "Observed peak  " + Readings.number(root.maximum) + " RPM" : "No observed peak"
        color: Jade.muted
        font.pixelSize: 11
        wrapMode: Text.Wrap
    }
}
