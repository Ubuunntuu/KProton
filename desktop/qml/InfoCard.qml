import QtQuick
import QtQuick.Layouts

Rectangle {
    property string label
    property string value: "—"
    radius: 6; color: "#22252a"; border.color: "#2f333a"
    implicitHeight: 72
    ColumnLayout {
        anchors.fill: parent; anchors.margins: 12; spacing: 4
        Text { text: label; color: "#8b919a"; font.pixelSize: 12 }
        Text { text: value; color: "#e6e8eb"; font.pixelSize: 15; elide: Text.ElideRight; Layout.fillWidth: true }
    }
}
