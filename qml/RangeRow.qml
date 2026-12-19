import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import "."

ColumnLayout {
    id: root
    required property string label
    required property real current
    required property int low
    required property int high
    property int step: 1
    property string unit: " px"
    property string valueLabel: current + unit
    signal adjusted(int setting)
    spacing: 2
    RowLayout {
        Layout.fillWidth: true
        Text { text: root.label; color: Jade.text; font.pixelSize: 13; Layout.fillWidth: true }
        Text {
            objectName: root.objectName + "-value"
            text: root.valueLabel
            font.pixelSize: 14
            font.weight: Font.DemiBold
            color: Jade.mint
        }
    }
    Slider {
        id: slider
        objectName: root.objectName + "-slider"
        Layout.fillWidth: true
        implicitHeight: 28
        from: root.low
        to: root.high
        stepSize: root.step
        value: root.current
        Accessible.name: root.label
        snapMode: Slider.SnapAlways
        onMoved: root.adjusted(Math.round(value))
        background: Rectangle {
            x: slider.leftPadding
            width: slider.availableWidth
            height: 4
            anchors.verticalCenter: parent.verticalCenter
            radius: 2
            color: "#354b43"
            Rectangle { width: slider.visualPosition * parent.width; height: 4; radius: 2; color: Jade.mint }
        }
        handle: Rectangle {
            x: slider.leftPadding + slider.visualPosition * (slider.availableWidth - width)
            anchors.verticalCenter: parent.verticalCenter
            width: 15
            height: 15
            radius: 8
            border.width: slider.visualFocus ? 3 : 1
            border.color: slider.visualFocus ? Jade.amber : Jade.background
            color: slider.pressed ? Jade.text : Jade.mint
        }
    }
}
