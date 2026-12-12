import QtQuick
import QtQuick.Controls

CheckBox {
    id: cb
    contentItem: Text { text: cb.text; color: "#c9cdd3"; font.pixelSize: 13; leftPadding: cb.indicator.width + 8; verticalAlignment: Text.AlignVCenter }
    indicator: Rectangle {
        implicitWidth: 18; implicitHeight: 18; radius: 3; y: (cb.height - height) / 2
        color: cb.checked ? "#2b5ea3" : "#1b1d21"; border.color: cb.checked ? "#4a8fe7" : "#3a3e46"
        Text { anchors.centerIn: parent; text: "✓"; color: "white"; visible: cb.checked; font.pixelSize: 12 }
    }
}
