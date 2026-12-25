pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."

ColumnLayout {
    id: root
    required property int page
    required property bool compact
    required property var session
    spacing: compact ? 7 : 14
    RowLayout {
        Layout.fillWidth: true
        Note {
            color: Jade.text; font.pixelSize: root.compact ? 21 : 25; font.weight: Font.DemiBold
            text: Jade.names[root.page]
        }
        JadeButton {
            visible: root.page === 2 || root.page === 4
            objectName: "refresh"
            text: root.page === 2 ? "Refresh both" : "Refresh"
            onClicked: root.session.refresh(root.page)
        }
    }
    Note {
        text: "Active profile  ·  " + root.session.profiles[root.session.profile] + "   ·   " + root.session.sourceName
              + (root.session.book.notice ? "\n" + root.session.book.notice : "")
        font.pixelSize: 12
    }
    ExecutionStatus { session: root.session }
    Loader {
        Layout.fillWidth: true
        Layout.preferredWidth: 1
        sourceComponent: [null, cpu, graphics, cooling, platform][root.page] ?? null
        Component { id: cpu; Processor { session: root.session; compact: root.compact } }
        Component { id: graphics; Graphics { session: root.session; compact: root.compact } }
        Component { id: cooling; Cooling { session: root.session; compact: root.compact } }
        Component { id: platform; Asus { session: root.session; compact: root.compact } }
    }
    Sections {
        Layout.fillWidth: true
        session: root.session
        page: root.page
        compact: root.compact
    }
}
