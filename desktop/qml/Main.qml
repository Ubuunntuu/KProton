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
    property int initialPage: 0
    DaemonClient { id: daemon }

    RowLayout {
        anchors.fill: parent; spacing: 0
        Rectangle {
            Layout.fillHeight: true; Layout.preferredWidth: 210; color: "#15171a"
            border.color: "#2a2d33"
            ListView {
                id: nav
                currentIndex: win.initialPage
                anchors.fill: parent; anchors.topMargin: 16
                // Pages beyond Dashboard are not implemented yet; they are listed
                // disabled rather than shown as working.
                model: [ {t: "Dashboard", ok: true}, {t: "Games", ok: true}, {t: "Anti-Cheat", ok: true},
                         {t: "Kernel Research", ok: true}, {t: "Runtimes", ok: false},
                         {t: "GPU & Performance", ok: false}, {t: "Logs", ok: false} ]
                delegate: Rectangle {
                    required property var modelData
                    required property int index
                    width: nav.width; height: 38
                    readonly property bool active: index === nav.currentIndex
                    color: active ? "#262a31" : (ma.containsMouse && modelData.ok ? "#1e2126" : "transparent")
                    Rectangle { visible: parent.active; width: 3; height: parent.height; color: win.accent }
                    Text {
                        anchors.verticalCenter: parent.verticalCenter; x: 18
                        text: modelData.t; textFormat: Text.PlainText
                        color: !modelData.ok ? "#5b616a" : (parent.active ? "#e6e8eb" : "#aab0b8")
                        font.pixelSize: 14
                    }
                    Text {
                        visible: !modelData.ok; anchors.verticalCenter: parent.verticalCenter
                        anchors.right: parent.right; anchors.rightMargin: 12
                        text: "planned"; color: "#4a4f57"; font.pixelSize: 11
                    }
                    MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; enabled: modelData.ok; onClicked: nav.currentIndex = index }
                }
            }
        }
        StackLayout {
            Layout.fillWidth: true; Layout.fillHeight: true
            currentIndex: nav.currentIndex
            DashboardPage { client: daemon }
            // Loader: page is only built (and only queries the daemon) when opened.
            Loader { active: nav.currentIndex === 1; sourceComponent: GamesPage { client: daemon } }
            Loader { active: nav.currentIndex === 2; sourceComponent: AntiCheatPage { client: daemon } }
            Loader { active: nav.currentIndex === 3; sourceComponent: KernelResearchPage { client: daemon } }
        }
    }
}
