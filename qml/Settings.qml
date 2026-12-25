import QtQuick
import QtQuick.Layouts
import "."

ColumnLayout {
    id: root
    required property var session
    required property bool compact
    readonly property var bounds: session.panelGeometry
    spacing: compact ? 8 : 14
    Text { text: "Settings"; color: Jade.text; font.pixelSize: 24; font.weight: Font.DemiBold }
    ExecutionStatus { session: root.session }
    Loader {
        active: root.compact
        visible: active
        Layout.fillWidth: true
        sourceComponent: QuickSettings { session: root.session }
    }
    Loader {
        active: !root.compact
        visible: active
        Layout.fillWidth: true
        sourceComponent: GridLayout {
            columns: root.width >= 820 ? 2 : 1
            rowSpacing: 14; columnSpacing: 14
            ColumnLayout {
                Layout.fillWidth: true; Layout.preferredWidth: 1
                Layout.alignment: Qt.AlignTop
                spacing: 14
                ProfilePanel { book: root.session.book }
                Setup { session: root.session }
            }
            ColumnLayout {
                Layout.fillWidth: true; Layout.preferredWidth: 1
                Layout.alignment: Qt.AlignTop
                spacing: 14
                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: layout.implicitHeight + 36
                    radius: 10
                    color: Jade.panel
                    border.color: Jade.line
                    ColumnLayout {
                        id: layout
                        width: parent.width - 36
                        anchors.centerIn: parent
                        spacing: 14
                        Text { text: "Quick window"; font.pixelSize: 16; font.weight: Font.DemiBold; color: Jade.text }
                        Rectangle {
                            id: monitor
                            Layout.alignment: Qt.AlignHCenter
                            implicitHeight: 88
                            implicitWidth: height * (root.bounds.screenW ?? 16) / (root.bounds.screenH ?? 9)
                            color: Jade.background
                            border.color: Jade.line
                            radius: 4
                            readonly property real scaleFactor: height / (root.bounds.screenH ?? 1)
                            Rectangle {
                                width: (root.bounds.width ?? 0) * monitor.scaleFactor
                                height: (root.bounds.height ?? 0) * monitor.scaleFactor
                                y: (root.bounds.gap ?? 0) * monitor.scaleFactor
                                x: root.session.edge === 0 ? y : root.session.edge === 1
                                    ? (parent.width - width) / 2 : parent.width - width - y
                                radius: 3
                                color: Jade.mint
                                opacity: root.session.alpha / 100
                            }
                        }
                        Note {
                            text: "Screen uses the available height. Quick keeps its size across tabs. " +
                                  "The inset is limited to 4% of the shorter screen edge."
                        }
                        Note {
                            visible: !!root.bounds.width
                            text: "Effective  ·  " + root.bounds.width + " × " + root.bounds.height +
                                  " px  ·  " + root.bounds.gap + " px inset" +
                                  (root.bounds.gap !== root.session.margin ? " (" + root.session.margin + " requested)" : "")
                            objectName: "effectivePanel"
                            color: Jade.mint
                        }
                        Choice {
                            Layout.fillWidth: true
                            objectName: "anchor"
                            labels: ["Left", "Top center", "Right"]
                            selection: root.session.edge
                            enabled: root.session.placementAvailable
                            onChosen: index => root.session.edge = index
                        }
                        Text {
                            visible: !root.session.placementAvailable
                            text: "The desktop controls placement in this session."
                            color: Jade.muted
                            font.pixelSize: 12
                            Layout.fillWidth: true
                            wrapMode: Text.WordWrap
                        }
                        GridLayout {
                            Layout.fillWidth: true
                            columns: width > 430 ? 2 : 1
                            columnSpacing: 32
                            rowSpacing: 9
                            RangeRow {
                                Layout.fillWidth: true; Layout.preferredWidth: 1
                                label: "Width"; low: 360; high: 640; step: 10
                                objectName: "width"
                                current: root.session.panelWidth
                                onAdjusted: value => root.session.panelWidth = value
                            }
                            RangeRow {
                                Layout.fillWidth: true; Layout.preferredWidth: 1
                                label: "Maximum height"; low: 390; high: 1600; step: 10
                                valueLabel: current === 390 ? "Screen" : current + unit
                                objectName: "height"
                                current: root.session.panelHeight
                                onAdjusted: value => root.session.panelHeight = value
                            }
                            RangeRow {
                                Layout.fillWidth: true; Layout.preferredWidth: 1
                                label: "Margin"; low: 0; high: 64; step: 2
                                objectName: "margin"
                                current: root.session.margin
                                onAdjusted: value => root.session.margin = value
                            }
                            RangeRow {
                                Layout.fillWidth: true; Layout.preferredWidth: 1
                                label: "Opacity"; low: 50; high: 100; unit: "%"
                                objectName: "opacity"
                                current: root.session.alpha
                                onAdjusted: value => root.session.alpha = value
                            }
                        }
                    }
                }
                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: behavior.implicitHeight + 36
                    radius: 10
                    color: Jade.panel
                    border.color: Jade.line
                    ColumnLayout {
                        id: behavior
                        width: parent.width - 36
                        anchors.centerIn: parent
                        spacing: 14
                        RangeRow {
                            Layout.fillWidth: true
                            objectName: "sampling"
                            label: "Shared sensor sampling"; low: 1; high: 5; unit: " Hz"
                            current: root.session.rate
                            onAdjusted: value => root.session.rate = value
                        }
                        Rectangle { height: 1; Layout.fillWidth: true; color: Jade.line }
                        RowLayout {
                            Text {
                                text: root.session.shortcutAvailable ? "Quick shortcut · " + root.session.shortcut
                                    : "To toggle Quick, bind omaasus-qt --toggle in desktop settings."
                                Layout.fillWidth: true
                                wrapMode: Text.WordWrap
                                color: Jade.text
                                font.pixelSize: 13
                            }
                            JadeButton {
                                text: "Edit shortcut"
                                visible: root.session.shortcutAvailable
                                onClicked: root.session.editShortcut()
                            }
                        }
                        RowLayout {
                            Text {
                                text: root.session.trayAvailable ? "Click to toggle Quick. Middle-click opens Main. Right-click for profiles, windows and Quit. Closing windows keeps the tray running."
                                    : "Tray unavailable. Closing the last main window exits."
                                Layout.fillWidth: true
                                wrapMode: Text.WordWrap
                                color: Jade.muted
                                font.pixelSize: 12
                            }
                            JadeButton { text: "Quit"; onClicked: root.session.quit() }
                        }
                    }
                }
            }
        }
    }
    Note {
        visible: !root.compact
        text: "Detected hardware  ·  " + root.session.profiles[root.session.profile]
        font.weight: Font.DemiBold; font.pixelSize: 18; color: Jade.text
    }
    Note {
        visible: !root.compact
        text: "Ground-Master inventory  ·  " + (root.session.readings["system.config"]?.value ?? "Unavailable")
            + "  ·  Informational only. Qt uses its own profile store."
    }
    Sections {
        Layout.fillWidth: true
        session: root.session
        page: 5
        compact: root.compact
    }
}
