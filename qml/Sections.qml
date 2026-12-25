pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import "."
import "Readings.js" as Readings

// A route is just ordered section names and field IDs. Keep those models
// stable across publications. Both surfaces resolve IDs against one snapshot.
ColumnLayout {
    id: root
    required property var session
    required property int page
    required property bool compact
    property bool sources: false
    readonly property string route: compact && page === 0 ? "quick" : String(page)
    property var summaryKeys: []
    readonly property var readings: session.readings
    // Keep failed card readings in the detail list so the reason is visible
    // even before Sources is opened. A stable key list avoids delegate churn.
    readonly property string failedCards: summaryKeys.filter(
        key => readings[key]?.error || readings[key]?.stale).join(",")
    readonly property var groups: {
        const all = session.routes[route] ?? []
        if (sources || !summaryKeys.length) return all
        const failures = failedCards.split(",")
        const result = []
        for (const group of all) {
            const keys = group.keys.filter(key => !summaryKeys.includes(key) || failures.includes(key))
            if (keys.length) result.push({name: group.name, keys})
        }
        return result
    }
    readonly property bool narrow: width < 690
    spacing: 12

    RowLayout {
        Layout.fillWidth: true
        Text {
            Layout.fillWidth: true
            text: root.page < 2 ? Readings.reportAge(root.session.report)
                                 : "Sensor readings"
            color: root.page < 2 && root.session.report.apuStale ? Jade.amber : Jade.muted
            font.pixelSize: 13
            wrapMode: Text.Wrap
        }
        JadeButton {
            objectName: "sources"
            text: root.sources ? "Hide sources" : "Sources"
            onClicked: root.sources = !root.sources
        }
    }
    Text {
        visible: !root.session.routes[root.route]
        text: "Waiting for the first sample…"
        color: Jade.muted
    }
    Repeater {
        model: root.groups
        Rectangle {
            id: section
            required property var modelData
            Layout.fillWidth: true
            implicitHeight: body.implicitHeight + 32
            color: Jade.panel
            border.color: Jade.line
            radius: 10
            ColumnLayout {
                id: body
                x: 16
                y: 16
                width: parent.width - 32
                spacing: 13
                Text {
                    Layout.fillWidth: true
                    text: section.modelData.name
                    color: Jade.text
                    font.pixelSize: 16
                    font.weight: Font.DemiBold
                    wrapMode: Text.Wrap
                }
                GridLayout {
                    Layout.fillWidth: true
                    columns: root.narrow ? 1 : 2
                    rowSpacing: 12
                    columnSpacing: 24
                    Repeater {
                        model: section.modelData.keys
                        ColumnLayout {
                            id: row
                            required property string modelData
                            readonly property string key: modelData
                            readonly property var field: root.readings[key]
                            readonly property bool preferred: key.endsWith(".preferred") && field?.value === "Yes" && !field.stale
                            readonly property bool missing: field?.value === undefined
                            readonly property bool fan: key === "fan.cpu.rpm" || key === "fan.gpu.rpm"
                            readonly property bool load: key.endsWith(".load") || key.endsWith(".busy")
                            Layout.fillWidth: true
                            Layout.preferredWidth: 1
                            Layout.alignment: Qt.AlignTop
                            spacing: 4
                            Rectangle { Layout.fillWidth: true; height: 1; color: Jade.line }
                            Text {
                                Layout.fillWidth: true
                                text: row.field?.label ?? row.key
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                font.pixelSize: 12
                                color: Jade.muted
                            }
                            Text {
                                objectName: "field-" + row.key
                                Layout.fillWidth: true
                                text: (row.preferred ? "★ " : "") + Readings.detail(row.key, row.field)
                                textFormat: Text.PlainText
                                color: row.field?.stale ? Jade.amber : row.missing ? Jade.muted : Jade.mint
                                font.pixelSize: text.length > 60 ? 12 : 15
                                font.weight: Font.Medium
                                wrapMode: Text.Wrap
                            }
                            Loader {
                                active: row.key === "asus.gpu_mode"
                                visible: active
                                Layout.fillWidth: true
                                sourceComponent: Choice {
                                    objectName: "gpuMode"
                                    enabled: false
                                    opacity: 1
                                    labels: ["Integrated", "Hybrid", "Ultimate"]
                                    selection: row.field?.stale ? -1 : labels.indexOf(row.field?.value)
                                }
                            }
                            Loader {
                                active: row.fan || row.load
                                visible: active
                                Layout.fillWidth: true
                                sourceComponent: Meter { field: row.field }
                            }
                            Text {
                                objectName: "error-" + row.key
                                Layout.fillWidth: true
                                visible: text.length > 0
                                text: row.field?.error ?? ""
                                textFormat: Text.PlainText
                                color: Jade.amber
                                font.pixelSize: 11
                                wrapMode: Text.Wrap
                            }
                            Text {
                                Layout.fillWidth: true
                                visible: text.length > 0
                                text: row.field?.stale && row.field.lastGood >= 0
                                      ? "Last good sample  " + Readings.age(row.field.lastGood) : ""
                                color: Jade.amber
                                font.pixelSize: 11
                                wrapMode: Text.Wrap
                            }
                            Text {
                                objectName: "source-" + row.key
                                Layout.fillWidth: true
                                visible: root.sources || row.key.endsWith(".status") || row.key === "asus.gpu_mode"
                                text: visible && row.field ? (root.sources ? row.field.source + " · " : "")
                                      + Readings.age(row.field.age) : ""
                                textFormat: Text.PlainText
                                color: Jade.muted
                                font.pixelSize: 11
                                wrapMode: Text.Wrap
                            }
                        }
                    }
                }
            }
        }
    }
}
