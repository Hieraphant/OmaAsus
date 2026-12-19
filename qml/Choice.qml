pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts

RowLayout {
    id: root
    required property var labels
    required property int selection
    signal chosen(int index)
    spacing: 5
    Repeater {
        model: root.labels
        JadeButton {
            required property int index
            required property string modelData
            objectName: root.objectName + "-" + index
            text: modelData
            selected: root.selection === index
            Layout.fillWidth: true
            Layout.preferredWidth: 1
            font.pixelSize: root.width < 350 ? 12 : 13
            onClicked: root.chosen(index)
        }
    }
}
