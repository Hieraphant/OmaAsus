pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."

Flow {
    id: root
    required property var session
    required property string group
    property bool valid: true
    property bool canApply: valid
    property bool allowMode: true
    property bool modeOnly: false
    property bool reload: false
    property bool extraLoad: false
    property bool allowEpp: true
    property string clearLabel: "Revert"
    Layout.fillWidth: true
    Layout.minimumWidth: 0
    Layout.preferredWidth: 1
    spacing: 6
    JadeButton {
        text: "Apply"
        objectName: root.group + "-apply"
        enabled: root.canApply && root.session.execution.enabled && !root.session.execution.busy
        onClicked: root.session.execution.apply(root.group)
    }
    JadeButton {
        objectName: root.group + "-reset"
        text: root.clearLabel
        onClicked: root.session.book.reset(root.group, root.reload)
    }
    JadeButton {
        objectName: root.group + "-save"
        text: root.modeOnly ? "Save mode only" : "Save to profile"
        enabled: root.valid
        onClicked: root.session.book.save(root.group, root.modeOnly, root.allowEpp, root.allowMode)
    }
    JadeButton {
        visible: root.extraLoad
        text: "Load profile draft"
        onClicked: root.session.book.reset(root.group, true)
    }

}
