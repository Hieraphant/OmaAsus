pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."

Rectangle {
    id: card
    default property alias content: stack.data
    property string title
    property string subtitle
    property color accent: Jade.mint
    property int gap: 10
    property int pad: width < 400 ? 13 : 17
    Layout.fillWidth: true
    Layout.preferredWidth: 1
    Layout.alignment: Qt.AlignTop
    implicitHeight: stack.implicitHeight + pad * 2
    radius: 10
    color: Jade.panel
    border.color: Jade.line
    ColumnLayout {
        id: stack
        x: card.pad
        y: card.pad
        width: Math.max(0, card.width - card.pad * 2)
        spacing: card.gap
        RowLayout {
            visible: card.title.length > 0
            Layout.fillWidth: true
            spacing: 8
            Rectangle { implicitWidth: 3; implicitHeight: 16; color: card.accent; radius: 1 }
            Note {
                text: card.title
                color: Jade.text
                font.pixelSize: 16
                font.weight: Font.DemiBold
            }
        }
        Note { text: card.subtitle; visible: text.length > 0 }
    }
}
