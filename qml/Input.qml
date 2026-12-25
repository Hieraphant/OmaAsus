pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."
import QtQuick.Controls.Basic

TextField {
    id: control
    Layout.fillWidth: true
    Layout.preferredWidth: 1
    Layout.minimumWidth: 0
    property string value: ""
    property string caption: placeholderText
    property bool invalid: false
    signal edited(string entry)
    implicitHeight: 35
    leftPadding: 10
    rightPadding: 10
    selectByMouse: true
    color: Jade.text
    placeholderTextColor: Jade.muted
    selectionColor: Jade.mint
    selectedTextColor: Jade.background
    font.pixelSize: 14
    maximumLength: 24
    Accessible.name: caption
    onTextEdited: edited(text)
    // Update only on a change in the shared draft. Preserve selection and cursor
    // while the active editor reports an edit or new telemetry arrives.
    onValueChanged: if (text !== value) text = value
    Component.onCompleted: text = value
    opacity: enabled ? 1 : 0.55
    background: Rectangle {
        radius: 5
        color: Jade.background
        border.color: control.invalid ? Jade.amber : control.activeFocus ? Jade.mint : Jade.line
    }
}
