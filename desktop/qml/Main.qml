import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import KProton

ApplicationWindow {
    id: win
    width: 1200; height: 760; visible: true
    title: "KProton Control Center"
    color: "#1b1d21"
    readonly property color accent: "#4a8fe7"
    DaemonClient { id: daemon }

    RowLayout {
        anchors.fill: parent; spacing: 0
        Rectangle {
            Layout.fillHeight: true; Layout.preferredWidth: 210; color: "#15171a"
            border.color: "#2a2d33"
            ListView {
                id: nav
                anchors.fill: parent; anchors.topMargin: 16
                // Pages beyond Dashboard are not implemented yet; they are listed
                // disabled rather than shown as working.
                model: [ {t: "Dashboard", ok: true}, {t: "Games", ok: false}, {t: "Anti-Cheat", ok: false},
                         {t: "Kernel Research", ok: false}, {t: "Runtimes", ok: false},
                         {t: "GPU & Performance", ok: false}, {t: "Logs", ok: false} ]
                delegate: ItemDelegate {
                    width: nav.width; enabled: modelData.ok
                    text: modelData.t + (modelData.ok ? "" : "  (planned)")
                    highlighted: index === nav.currentIndex
                    onClicked: nav.currentIndex = index
                }
            }
        }
        DashboardPage { Layout.fillWidth: true; Layout.fillHeight: true; client: daemon }
    }
}
