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
        Note {
            color: Jade.text; font.pixelSize: root.compact ? 21 : 25; font.weight: Font.DemiBold
            text: Jade.names[root.page]
        }
        JadeButton {
            visible: root.page === 2 || root.page === 4
            objectName: "refresh"
            text: "Refresh"
            onClicked: root.session.refresh(root.page)
        }
    }
    Note {
        text: (root.session.book.notice || "Drafts only · Active profile  " + root.session.profiles[root.session.profile])
              + "  ·  Hardware actions inactive"
        font.pixelSize: 12
    }
    Loader {
        Layout.fillWidth: true
        Layout.preferredWidth: 1
        sourceComponent: [null, cpu, graphics, cooling, platform][root.page] ?? null
        Component { id: cpu; Processor { session: root.session } }
        Component { id: graphics; Graphics { session: root.session } }
        Component { id: cooling; Cooling { session: root.session } }
        Component { id: platform; Asus { session: root.session } }
    }
    Sections {
        Layout.fillWidth: true
        session: root.session
        page: root.page
        compact: root.compact
    }
}
