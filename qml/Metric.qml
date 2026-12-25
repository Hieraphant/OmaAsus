pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."
import "Readings.js" as R

ColumnLayout {
    id: root
    required property var readings
    required property string fieldKey
    property string label: field?.label ?? fieldKey
    property color tint: Jade.mint
    readonly property var field: readings[fieldKey]
    Layout.fillWidth: true
    Layout.preferredWidth: 1
    Layout.alignment: Qt.AlignTop
    spacing: 3
    Note { text: root.label; font.pixelSize: 12 }
    Note {
        objectName: "field-" + root.fieldKey
        text: R.detail(root.fieldKey, root.field)
        font.weight: Font.DemiBold
        font.pixelSize: text.length > 18 ? 14 : 17
        color: root.field?.stale ? Jade.amber : root.field?.value === undefined ? Jade.muted : root.tint
    }
    Note {
        visible: text.length > 0
        text: root.field?.error ?? ""
        color: Jade.amber
        font.pixelSize: 11
    }
}
