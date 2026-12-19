import QtQuick
import QtQuick.Controls.Basic
import "."

Button {
    id: control
    property bool selected: false
    property bool tab: false
    property string glyph: ""
    implicitHeight: 36
    implicitWidth: Math.max(34, label.implicitWidth + 22)
    hoverEnabled: true
    focusPolicy: Qt.StrongFocus
    opacity: enabled ? 1 : 0.5
    Accessible.name: text || ToolTip.text
    ToolTip.visible: hovered && ToolTip.text.length > 0
    ToolTip.delay: 500
    background: Rectangle {
        radius: control.tab ? 0 : 6
        color: control.down ? "#365947"
             : control.selected ? (control.tab ? "#233c32" : Jade.mint)
             : control.hovered ? "#29443a" : control.tab ? "transparent" : Jade.lifted
        border.width: control.visualFocus ? 2 : control.tab || control.selected ? 0 : 1
        border.color: control.visualFocus ? Jade.amber : Jade.line
        Rectangle {
            visible: control.tab && control.selected
            anchors.bottom: parent.bottom
            width: parent.width
            height: 2
            color: Jade.mint
        }
    }
    contentItem: Item {
        Row {
            id: label
            anchors.centerIn: parent
            spacing: 7
            Image {
                visible: control.glyph !== ""
                source: visible ? "qrc:/resources/" + control.glyph + ".svg" : ""
                sourceSize: Qt.size(32, 32)
                width: 16
                height: 16
                anchors.verticalCenter: parent.verticalCenter
            }
            Text {
                visible: text.length > 0
                text: control.text
                anchors.verticalCenter: parent.verticalCenter
                color: control.selected && !control.down ? (control.tab ? Jade.mint : Jade.background)
                                                        : control.tab ? "#c1d2ca" : Jade.text
                font.pixelSize: control.font.pixelSize
                font.weight: control.selected ? Font.DemiBold : Font.Medium
            }
        }
    }
    font.pixelSize: 13
}
