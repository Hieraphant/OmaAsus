pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."

Card {
    id: root
    required property var book
    readonly property int index: book.selected
    readonly property string name: book.names[index] ?? ""
    readonly property bool custom: index >= 3
    property bool confirm: false
    onNameChanged: confirm = false
    title: "App profiles"
    subtitle: "Active  ·  " + book.names[book.active] + "      Default  ·  " + book.names[book.fallback]
    Pick {
        objectName: "inspect"
        caption: "Inspect saved profile"
        model: root.book.names
        currentIndex: root.index
        onActivated: i => root.book.selected = i
    }
    Note {
        color: Jade.mint
        text: (root.custom ? "Custom" : "Built-in")
            + (root.index === root.book.active ? "   ·   Active" : "")
            + (root.index === root.book.fallback ? "   ·   Default" : "")
    }
    Flow {
        Layout.fillWidth: true; Layout.preferredWidth: 1; spacing: 6
        JadeButton {
            objectName: "activate-profile"
            text: "Activate"
            enabled: root.index !== root.book.active
            onClicked: root.book.activate(root.index)
        }
        JadeButton {
            objectName: "default-profile"
            text: "Make default"
            enabled: root.index !== root.book.fallback
            onClicked: root.book.makeDefault()
        }
        JadeButton {
            text: "Delete"
            objectName: "delete-profile"
            enabled: root.custom
            onClicked: root.confirm = true
        }
    }
    Note { text: "Delete “" + root.name + "” and its drafts?"; visible: root.confirm; color: Jade.amber }
    RowLayout {
        visible: root.confirm
        JadeButton { text: "Confirm delete"; onClicked: root.book.erase() }
        JadeButton { text: "Cancel"; onClicked: root.confirm = false }
    }
    Input {
        id: nameInput
        objectName: "profile-name"
        placeholderText: "Enter a profile name"
        maximumLength: 40
    }
    Flow {
        Layout.fillWidth: true; Layout.preferredWidth: 1; spacing: 6
        JadeButton {
            objectName: "new-profile"
            text: "New"
            enabled: !!nameInput.text.trim()
            onClicked: if (root.book.create(nameInput.text, false)) nameInput.clear()
        }
        JadeButton {
            objectName: "copy-profile"
            text: "Duplicate"
            enabled: !!nameInput.text.trim()
            onClicked: if (root.book.create(nameInput.text, true)) nameInput.clear()
        }
        JadeButton {
            text: "Rename"
            enabled: root.custom && !!nameInput.text.trim()
            onClicked: if (root.book.rename(nameInput.text)) nameInput.clear()
        }
    }
    Note {
        text: root.book.notice || "Activation selects the local profile. Hardware actions are inactive."
    }
    SavedRows { book: root.book; manage: true }
    Note {
        text: root.book.path ? "Qt profiles  ·  " + root.book.path
                             : "Session only  ·  profiles-v1.json is unused in simulation and fixtures."
    }
}
