pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."

ColumnLayout {
    id: root
    required property int page
    required property bool compact
    required property var session
    spacing: 14
    RowLayout {
        Layout.fillWidth: true
        Text {
            Layout.fillWidth: true
            color: Jade.text
            font.pixelSize: 24
            font.weight: Font.DemiBold
            text: Jade.names[root.page]
        }
        Text {
            text: "Readings only"
            font.pixelSize: 12
            color: Jade.muted
        }
    }
    RowLayout {
        visible: root.page === 2 || root.page === 4
        Layout.fillWidth: true
        Text {
            Layout.fillWidth: true
            font.pixelSize: 12
            color: Jade.muted
            wrapMode: Text.Wrap
            text: root.page === 2 ? "Refresh both GPUs on the next sample."
                                  : "Refresh firmware and keyboard readings."
        }
        JadeButton {
            objectName: "refresh"
            text: "Refresh"
            onClicked: root.session.refresh(root.page)
        }
    }
    Loader {
        Layout.fillWidth: true
        active: root.page === 1
        visible: active
        sourceComponent: History {
            objectName: "processorHistory"
            session: root.session
            processor: true
        }
    }
    Text {
        visible: root.page === 1
        Layout.fillWidth: true
        wrapMode: Text.Wrap
        color: Jade.muted
        font.pixelSize: 13
        text: "LIMIT is the reported setting. VALUE is the measurement. PROCHOT recovery and the RyzenAdj performance command have no reliable readback."
    }
    Text {
        visible: root.page === 4
        objectName: "brightnessDraft"
        Layout.fillWidth: true
        wrapMode: Text.Wrap
        color: Jade.muted
        font.pixelSize: 13
        text: "Brightness draft  " + root.session.brightness + " / 3 · Session only"
    }
    Sections {
        Layout.fillWidth: true
        session: root.session
        page: root.page
        compact: root.compact
    }
}
