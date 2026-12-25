pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."
import QtQuick.Controls.Basic

ComboBox {
    id: box
    Layout.fillWidth: true
    Layout.preferredWidth: 1
    Layout.minimumWidth: 0
    implicitHeight: 36
    textRole: ""
    property string caption
    Accessible.name: caption
    opacity: enabled ? 1 : 0.55
    background: Rectangle {
        color: Jade.lifted
        border.color: box.visualFocus ? Jade.mint : Jade.line
        radius: 6
    }
    contentItem: Text {
        text: box.displayText
        textFormat: Text.PlainText
        color: Jade.text
        verticalAlignment: Text.AlignVCenter
        elide: Text.ElideRight
        leftPadding: 5
        rightPadding: 24
        font.pixelSize: 14
    }
    indicator: Text {
        text: "⌄"
        font.pixelSize: 17
        color: Jade.mint
        x: box.width - 24
        anchors.verticalCenter: parent.verticalCenter
    }
    delegate: ItemDelegate {
        id: option
        required property int index
        required property string modelData
        width: box.width
        highlighted: box.highlightedIndex === index
        contentItem: Text {
            text: option.modelData
            textFormat: Text.PlainText
            color: box.currentIndex === option.index ? Jade.mint : Jade.text
            font.pixelSize: 14
            elide: Text.ElideRight
        }
        background: Rectangle { color: option.highlighted ? "#315143" : Jade.panel }
    }
    popup.background: Rectangle { color: Jade.panel; border.color: Jade.line; radius: 6 }
}
