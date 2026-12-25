pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."
import "Requests.js" as Req

// Device pages target the active profile even when Settings inspects another.
ColumnLayout {
    id: root
    required property var book
    property string group: ""
    property bool manage: false
    readonly property bool scoped: group !== ""
    readonly property var groups: manage ? book.saved : book.current
    readonly property var rows: Req.savedRows(groups).filter(row => !scoped || row.group === group)
    readonly property bool undoable: manage ? book.canUndo
        : book.canRestoreActive && (!scoped || group === book.restoreGroup)
    Layout.fillWidth: true
    visible: !scoped || rows.length > 0 || undoable
    spacing: 6
    Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: Jade.line }
    Note {
        text: "Saved settings  ·  " + root.book.names[root.manage ? root.book.selected : root.book.active]
        color: Jade.text; font.weight: Font.DemiBold
    }
    Note { text: "No saved overrides"; visible: !root.rows.length && !root.scoped }
    Repeater {
        model: root.rows
        RowLayout {
            id: row
            required property var modelData
            Layout.fillWidth: true
            ColumnLayout {
                Layout.fillWidth: true; spacing: 1
                Note { text: row.modelData.name }
                Note { text: row.modelData.display; color: Jade.text }
            }
            JadeButton {
                text: "Clear"
                objectName: "clear-" + row.modelData.group + "-" + row.modelData.key
                implicitHeight: 30
                onClicked: root.book.clear(row.modelData.group, row.modelData.key, !root.manage)
            }
        }
    }
    Flow {
        visible: !root.scoped || root.undoable
        Layout.fillWidth: true; Layout.preferredWidth: 1; spacing: 6
        JadeButton {
            text: "Clear profile settings"
            objectName: "clear-profile"
            visible: !root.scoped
            enabled: root.rows.length > 0
            onClicked: root.book.clear("", "", !root.manage)
        }
        JadeButton {
            text: "Undo clear"
            objectName: root.scoped && !root.undoable ? "" : "undo-profile"
            visible: !root.scoped || root.undoable
            enabled: root.undoable
            onClicked: root.book.undo(!root.manage)
        }
    }
}
