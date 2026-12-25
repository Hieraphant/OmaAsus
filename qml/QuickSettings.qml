pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."

Card {
    id: root
    required property var session
    readonly property var book: session.book
    pad: 12
    gap: 8
    Note { text: "Active profile"; color: Jade.text }
    Pick {
        objectName: "active-profile"
        caption: "Active profile"
        model: root.book.names
        currentIndex: root.book.active
        onActivated: i => root.book.activate(i)
    }
    SavedRows { book: root.book }
    RowLayout {
        Text { text: "Default"; color: Jade.muted; font.pixelSize: 13 }
        Pick {
            objectName: "quick-default"
            caption: "Default profile"
            model: root.book.names
            currentIndex: root.book.fallback
            onActivated: i => root.book.setDefault(i)
        }
    }
    Note { text: root.book.notice; visible: text.length > 0 }
    RangeRow {
        objectName: "sampling"
        Layout.fillWidth: true
        label: "Shared sensor sampling"; low: 1; high: 5; unit: " Hz"
        current: root.session.rate
        onAdjusted: value => root.session.rate = value
    }
    Note { text: "Quick position" }
    Choice {
        objectName: "anchor"
        Layout.fillWidth: true
        labels: ["Left", "Top center", "Right"]
        selection: root.session.edge
        enabled: root.session.placementAvailable
        onChosen: i => root.session.edge = i
    }
    Note {
        text: root.session.placementAvailable
              ? "Effective inset  ·  " + root.session.panelGeometry.gap + " px"
              : "The desktop controls placement in this session."
    }
    JadeButton {
        objectName: "quickAutomation"
        text: automation.visible ? "Hide helper and automation" : "Helper and automation"
        Layout.fillWidth: true
        onClicked: automation.visible = !automation.visible
    }
    Setup { id: automation; visible: false; session: root.session }
    Note { text: root.book.path || "Session only  ·  profiles-v1.json unused" }
    JadeButton {
        text: "Manage profiles and window in Main"
        Layout.fillWidth: true
        onClicked: root.session.expand(5)
    }
}
