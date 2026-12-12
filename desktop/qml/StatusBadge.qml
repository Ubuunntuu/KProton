import QtQuick

// Colour-coded five-state support badge. Unsupported is deliberately loud.
Rectangle {
    property string status: "unknown"
    readonly property var map: ({
        "fully_supported": ["Fully supported", "#1f4d2e", "#6fd08c"],
        "supported_with_developer_configuration": ["Needs developer config", "#1f3a5c", "#7fb2f0"],
        "partially_supported": ["Partially supported", "#4d3d1a", "#e0b85a"],
        "unsupported": ["Unsupported", "#5a1f22", "#ff8a8a"],
        "unknown": ["Unknown", "#2c2f35", "#a4aab3"]
    })
    readonly property var m: map[status] || map["unknown"]
    implicitWidth: t.implicitWidth + 16; implicitHeight: 22; radius: 11
    color: m[1]; border.color: Qt.darker(m[2], 1.6)
    Text { id: t; anchors.centerIn: parent; text: parent.m[0]; color: parent.m[2]; font.pixelSize: 11; font.bold: true }
}
