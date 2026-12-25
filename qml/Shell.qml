pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import QtQuick.Controls.Basic
import QtQuick.Window
import "."

Window {
    id: root
    required property bool compact
    required property var session
    property int page: 0
    readonly property int inset: compact ? 12 : 26
    readonly property bool narrow: width < 700
    objectName: compact ? "quick" : "main"
    title: compact ? "OmaAsus Quick" : "OmaAsus · FA617NT"
    color: compact ? "transparent" : Jade.background
    flags: compact ? Qt.Tool | Qt.FramelessWindowHint : Qt.Window
    visible: false
    width: compact ? 560 : Math.min(1180, Screen.desktopAvailableWidth - 32)
    height: compact ? 700 : Math.min(1010, Screen.desktopAvailableHeight - 56)
    minimumWidth: compact ? 0 : 640
    minimumHeight: compact ? 0 : 420
    onClosing: event => {
        event.accepted = false
        session.hideWindow(compact)
    }
    Shortcut {
        sequence: "Escape"
        enabled: root.compact
        onActivated: root.session.hideWindow(true)
    }
    Shortcut {
        sequence: "Ctrl+Q"
        onActivated: root.session.quit()
    }
    Rectangle {
        anchors.fill: parent
        objectName: "surface"
        radius: root.compact ? 9 : 0
        color: Jade.background
        border.color: root.compact ? "#466155" : "transparent"
        // Opacity on the content also works on Wayland without setWindowOpacity.
        opacity: root.compact ? root.session.alpha / 100 : 1
        layer.enabled: root.compact && root.session.alpha < 100

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: root.compact ? 1 : 0
            spacing: 0
            RowLayout {
                Layout.leftMargin: root.inset
                Layout.rightMargin: root.inset
                Layout.preferredHeight: root.compact ? 54 : 72
                spacing: root.compact ? 7 : 12
                Image {
                    source: "qrc:/resources/omaasus.svg"
                    Layout.preferredHeight: root.compact ? 24 : 32
                    Layout.preferredWidth: Layout.preferredHeight
                }
                Text {
                    text: "OmaAsus"
                    color: Jade.text
                    font.pixelSize: root.compact ? 15 : 21
                    font.weight: Font.DemiBold
                }
                Text {
                    visible: !root.narrow
                    text: "FA617NT"
                    color: Jade.muted
                    font.pixelSize: 12
                    font.letterSpacing: 1.4
                }
                Item { Layout.fillWidth: true }
                ColumnLayout {
                    spacing: 2
                    Text {
                        text: root.session.sourceName
                        color: Jade.mint
                        font.pixelSize: root.compact ? 11 : 13
                        font.weight: Font.DemiBold
                        Layout.alignment: Qt.AlignRight
                    }
                    Text {
                        objectName: "helperStatus"
                        readonly property var helper: root.session.overview["system.helper"]
                        text: "Helper · " + (helper?.stale ? "Stale"
                              : helper?.value === "Ready (simulated)" ? "Ready" : (helper?.value ?? "Unknown"))
                        textFormat: Text.PlainText
                        Layout.maximumWidth: root.compact ? 115 : 160
                        elide: Text.ElideRight
                        color: Jade.muted
                        font.pixelSize: 11
                        Layout.alignment: Qt.AlignRight
                    }
                }
                JadeButton {
                    objectName: "expandOrQuick"
                    glyph: root.compact ? "expand" : "quick"
                    text: root.compact ? "" : "Quick"
                    ToolTip.text: root.compact ? "Open main window" : "Toggle Quick"
                    onClicked: root.compact ? root.session.expand(root.page) : root.session.toggleQuick()
                }
                JadeButton {
                    objectName: "hideQuick"
                    visible: root.compact
                    glyph: "close"
                    ToolTip.text: "Hide Quick"
                    onClicked: root.session.hideWindow(true)
                }
            }
            GridLayout {
                objectName: "tabs"
                Layout.leftMargin: root.inset
                Layout.rightMargin: root.inset
                Layout.fillWidth: true
                columnSpacing: 2
                rowSpacing: 2
                columns: root.width < (root.compact ? 535 : 700) ? 3 : 6
                Repeater {
                    model: Jade.names
                    JadeButton {
                        required property int index
                        required property string modelData
                        objectName: "tab-" + index
                        text: modelData
                        glyph: root.compact || root.width < 435 || (root.width >= 700 && root.width < 825)
                               ? "" : Jade.glyphs[index]
                        font.pixelSize: root.compact ? 12 : 14
                        Layout.fillWidth: true
                        Layout.preferredWidth: 1
                        implicitHeight: root.compact ? 33 : 42
                        tab: true
                        selected: root.page === index
                        Accessible.role: Accessible.PageTab
                        Accessible.selected: selected
                        onClicked: root.page = index
                    }
                }
            }
            Rectangle { Layout.fillWidth: true; height: 1; color: Jade.line }
            Flickable {
                id: view
                objectName: "pageScroll"
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                contentWidth: width
                contentHeight: content.implicitHeight + root.inset * 2
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
                Loader {
                    id: content
                    x: root.inset
                    y: root.inset
                    width: view.width - root.inset * 2
                    property real position: 0
                    property bool detailsOpen: false
                    property bool sourcesOpen: false
                    // Load only the requested page. Release the hidden Dashboard
                    // and retain its expansion/scroll state, including on remap.
                    function loadPage() {
                        if (!root.visible || root.visibility === Window.Minimized) {
                            if (item && root.page === 0 && item.detailsOpen !== undefined) {
                                detailsOpen = item.detailsOpen
                                sourcesOpen = item.sourcesOpen
                                position = view.contentY
                                source = ""
                            }
                            return
                        }
                        if (item) return
                        const props = {compact: root.compact, session: root.session}
                        if (root.page === 0) {
                            props.detailsOpen = detailsOpen
                            props.sourcesOpen = sourcesOpen
                            setSource("Dashboard.qml", props)
                            view.contentY = position
                        } else if (root.page === 5) {
                            setSource("Settings.qml", props)
                        } else {
                            props.page = root.page
                            setSource("DevicePage.qml", props)
                        }
                    }
                }
            }
        }
    }
    onVisibilityChanged: content.loadPage()
    onPageChanged: {
        content.source = ""
        content.position = 0
        content.detailsOpen = false
        content.sourcesOpen = false
        view.contentY = 0
        content.loadPage()
    }
}
