pragma Singleton
import QtQuick

QtObject {
    readonly property color background: "#0e1514"
    readonly property color panel: "#16211f"
    readonly property color lifted: "#1a2b26"
    readonly property color line: "#30453e"
    readonly property color mint: "#85e5bd"
    readonly property color amber: "#ecc389"
    readonly property color blue: "#95cee5"
    readonly property color text: "#edf4ef"
    readonly property color muted: "#a6beb4"
    readonly property var names: ["Dashboard", "Processor", "Graphics", "Cooling", "ASUS", "Settings"]
    readonly property var glyphs: ["dashboard", "processor", "graphics", "cooling", "asus", "settings"]
}
