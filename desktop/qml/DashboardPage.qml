import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Item {
    required property var client
    property var sys: ({}); property var gfx: ({}); property var rt: ({}); property int games: -1
    function refresh() { ["system_report", "graphics_report", "runtimes", "games"].forEach(m => client.request(m)) }
    Component.onCompleted: if (client.connected) refresh()
    Connections {
        target: client
        function onConnectedChanged() { if (client.connected) refresh() }
        function onResult(m, d) {
            if (m === "system_report") sys = d; else if (m === "graphics_report") gfx = d;
            else if (m === "runtimes") rt = d; else if (m === "games") games = d.length
        }
    }
    ColumnLayout {
        anchors.fill: parent; anchors.margins: 24; spacing: 16
        RowLayout {
            Text { text: "Dashboard"; color: "#e6e8eb"; font.pixelSize: 22; Layout.fillWidth: true }
            Text { text: client.connected ? "● kprotond connected" : "● kprotond not running"
                   color: client.connected ? "#5cb85c" : "#d9534f" }
            Button { text: client.connected ? "Refresh" : "Retry"; onClicked: client.connected ? refresh() : client.reconnect() }
        }
        GridLayout {
            columns: 3; columnSpacing: 12; rowSpacing: 12; Layout.fillWidth: true
            InfoCard { Layout.fillWidth: true; label: "Distribution"; value: sys.os ? sys.os.pretty_name : "—" }
            InfoCard { Layout.fillWidth: true; label: "Kernel"; value: sys.kernel ? sys.kernel.release : "—" }
            InfoCard { Layout.fillWidth: true; label: "Session"; value: sys.session ? (sys.session.session_type + " / " + sys.session.desktop) : "—" }
            InfoCard { Layout.fillWidth: true; label: "GPU"; value: gfx.gpus && gfx.gpus.length ? gfx.gpus.map(g => g.vendor + " " + g.device_id.toString(16)).join(", ") : "—" }
            InfoCard { Layout.fillWidth: true; label: "NVIDIA driver"; value: gfx.nvidia_driver || "not detected" }
            InfoCard { Layout.fillWidth: true; label: "Vulkan ICDs"; value: gfx.vulkan_icds ? gfx.vulkan_icds.length + " installed" : "—" }
            InfoCard { Layout.fillWidth: true; label: "Wine"; value: rt.wine && rt.wine.length ? rt.wine.map(w => w.version).join(", ") : "—" }
            InfoCard { Layout.fillWidth: true; label: "Proton"; value: rt.proton ? rt.proton.map(p => p.display_name).join(", ") : "—" }
            InfoCard { Layout.fillWidth: true; label: "Installed Steam games"; value: games >= 0 ? games : "—" }
        }
        Item { Layout.fillHeight: true }
    }
}
