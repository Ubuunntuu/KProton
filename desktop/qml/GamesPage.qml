import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Item {
    id: page
    required property var client
    property var games: []
    property var selected: null
    property var profile: null
    property var plan: null
    property string status: ""
    property string errorText: ""
    property var ac: null
    property var reports: null
    property var runs: []
    readonly property var statuses: ["fully_supported", "supported_with_developer_configuration", "partially_supported", "unsupported", "unknown"]

    function fmtBytes(b) {
        if (b === null || b === undefined) return "—"
        const u = ["B", "KiB", "MiB", "GiB", "TiB"]; let i = 0
        while (b >= 1024 && i < u.length - 1) { b /= 1024; i++ }
        return b.toFixed(i ? 1 : 0) + " " + u[i]
    }
    function select(g) {
        selected = g; profile = null; plan = null; ac = null; status = ""; errorText = ""
        client.requestWith("anti_cheat", { appid: g.appid })
        reports = null; runs = []
        client.requestWith("compat_reports", { appid: g.appid })
        client.requestWith("test_runs", { appid: g.appid })
        client.requestWith("get_profile", { id: g.profile_id })
    }
    function envText(env) { return Object.keys(env).map(k => k + "=" + env[k]).join("\n") }
    function parseEnv(t) {
        const o = {}
        t.split("\n").map(l => l.trim()).filter(l => l.length).forEach(l => {
            const i = l.indexOf("="); if (i > 0) o[l.slice(0, i).trim()] = l.slice(i + 1)
        })
        return o
    }
    function collect() {
        const p = JSON.parse(JSON.stringify(profile))
        p.graphics.enable_nvapi = nvapi.checked
        p.graphics.use_wined3d = wined3d.checked
        p.graphics.dxvk_hud = hud.text.trim().length ? hud.text.trim() : null
        p.args = argsField.text.trim().length ? argsField.text.trim().split(/\s+/) : []
        p.env = parseEnv(envField.text)
        return p
    }

    Component.onCompleted: client.request("games")
    Connections {
        target: page.client
        function onResult(m, d) {
            if (m === "games") { page.games = d; if (d.length && !page.selected) page.select(d[0]) }
            else if (m === "get_profile") { page.profile = d; page.client.requestWith("plan_launch", { id: d.id }) }
            else if (m === "save_profile") { page.status = "Profile saved"; page.client.requestWith("plan_launch", { id: page.profile.id }); page.client.request("games") }
            else if (m === "plan_launch") page.plan = d
            else if (m === "anti_cheat") page.ac = d
            else if (m === "compat_reports") page.reports = d
            else if (m === "test_runs") page.runs = d
            else if (m === "add_report") { page.status = "Report saved (community, unverified)"; notesField.text = ""
                page.client.requestWith("compat_reports", { appid: page.selected.appid }); page.client.request("games") }
            else if (m === "launch") page.status = "Started (pid " + d.launched.pid + "), log: " + d.launched.log
        }
        function onError(m, msg) { page.errorText = m + ": " + msg }
    }

    RowLayout {
        anchors.fill: parent; anchors.margins: 24; spacing: 16

        // ---- game list
        ColumnLayout {
            Layout.preferredWidth: 340; Layout.maximumWidth: 340; Layout.fillHeight: true; spacing: 12
            RowLayout {
                Text { text: "Games"; color: "#e6e8eb"; font.pixelSize: 22; Layout.fillWidth: true }
                Text { text: page.games.length + " installed"; color: "#8b919a" }
            }
            Rectangle {
                Layout.fillWidth: true; Layout.fillHeight: true; radius: 6; color: "#1f2226"; border.color: "#2f333a"; clip: true
                ListView {
                    id: list; anchors.fill: parent; anchors.margins: 1; model: page.games
                    delegate: Rectangle {
                        required property var modelData
                        width: list.width; height: 58
                        readonly property bool sel: page.selected && page.selected.appid === modelData.appid
                        color: sel ? "#262a31" : (ma.containsMouse ? "#22252a" : "transparent")
                        Rectangle { visible: parent.sel; width: 3; height: parent.height; color: "#4a8fe7" }
                        Column {
                            x: 14; anchors.verticalCenter: parent.verticalCenter; spacing: 3
                            Text { text: modelData.name; color: "#e6e8eb"; font.pixelSize: 14; textFormat: Text.PlainText }
                            Text {
                                color: "#8b919a"; font.pixelSize: 11
                                text: "App " + modelData.appid + " · " + page.fmtBytes(modelData.size_on_disk) + (modelData.has_profile ? " · profile" : "")
                            }
                        }
                        MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; onClicked: page.select(modelData) }
                    }
                }
                Text { anchors.centerIn: parent; visible: page.games.length === 0; color: "#8b919a"; text: "No installed Steam games found" }
            }
        }

        // ---- detail / profile editor
        Rectangle {
            Layout.fillWidth: true; Layout.preferredWidth: 600; Layout.fillHeight: true; radius: 6; color: "#1f2226"; border.color: "#2f333a"
            ScrollView {
                anchors.fill: parent; anchors.margins: 20; contentWidth: availableWidth
                visible: page.selected !== null
                ColumnLayout {
                    width: parent.width; spacing: 14
                    Text { text: page.selected ? page.selected.name : ""; color: "#e6e8eb"; font.pixelSize: 20; textFormat: Text.PlainText }
                    GridLayout {
                        columns: 2; columnSpacing: 24; rowSpacing: 6
                        Text { text: "Install dir"; color: "#8b919a" }
                        Text { text: page.selected ? page.selected.install_dir : ""; color: "#c9cdd3"; elide: Text.ElideMiddle; Layout.fillWidth: true; textFormat: Text.PlainText }
                        Text { text: "Shader cache"; color: "#8b919a" }
                        Text { text: page.selected ? page.fmtBytes(page.selected.shader_cache_bytes) : ""; color: "#c9cdd3" }
                        Text { text: "Steam compat tool"; color: "#8b919a" }
                        Text { text: page.selected && page.selected.steam_compat_tool ? page.selected.steam_compat_tool : "Steam default / native"; color: "#c9cdd3" }
                        Text { text: "Compatibility"; color: "#8b919a" }
                        RowLayout {
                            StatusBadge { status: page.selected && page.selected.compat ? page.selected.compat.status : "unknown" }
                            Text {
                                color: "#8b919a"; font.pixelSize: 12
                                text: { const c = page.selected ? page.selected.compat : null
                                        if (!c || !c.source) return "no reports in local database"
                                        return "from " + c.source.replace("_", " ") + " · " + c.verified + " verified, " + c.community + " community" }
                            }
                        }
                        Text { text: "Anti-cheat"; color: "#8b919a" }
                        RowLayout {
                            StatusBadge { visible: page.ac && page.ac.overall !== null; status: page.ac && page.ac.overall ? page.ac.overall : "unknown" }
                            Text {
                                color: "#c9cdd3"; font.pixelSize: 12
                                text: !page.ac ? "scanning…" : page.ac.assessments.length ? page.ac.assessments.map(a => a.name).join(", ") : "none detected in game files"
                            }
                        }
                    }
                    Rectangle { Layout.fillWidth: true; height: 1; color: "#2f333a" }
                    Text { text: "Profile"; color: "#e6e8eb"; font.pixelSize: 16 }
                    Toggle { id: nvapi; text: "Enable NVAPI (DLSS / Reflex on NVIDIA)"; checked: page.profile ? page.profile.graphics.enable_nvapi : false }
                    Toggle { id: wined3d; text: "Use WineD3D instead of DXVK / VKD3D-Proton"; checked: page.profile ? page.profile.graphics.use_wined3d : false }
                    component Field: TextField {
                        color: "#e6e8eb"; placeholderTextColor: "#5b616a"; Layout.fillWidth: true
                        background: Rectangle { color: "#17191c"; radius: 4; border.color: parent.activeFocus ? "#4a8fe7" : "#3a3e46" }
                    }
                    Text { text: "DXVK HUD"; color: "#8b919a" }
                    Field { id: hud; placeholderText: "e.g. fps,frametimes"; text: page.profile && page.profile.graphics.dxvk_hud ? page.profile.graphics.dxvk_hud : "" }
                    Text { text: "Game arguments"; color: "#8b919a" }
                    Field { id: argsField; placeholderText: "e.g. -novid"; text: page.profile ? page.profile.args.join(" ") : "" }
                    Text { text: "Environment (KEY=value per line)"; color: "#8b919a" }
                    TextArea {
                        id: envField; Layout.fillWidth: true; Layout.preferredHeight: 80; color: "#e6e8eb"
                        text: page.profile ? page.envText(page.profile.env) : ""
                        background: Rectangle { color: "#17191c"; radius: 4; border.color: envField.activeFocus ? "#4a8fe7" : "#3a3e46" }
                    }
                    RowLayout {
                        spacing: 10
                        component Btn: Button {
                            id: b; property bool primary: false
                            contentItem: Text { text: b.text; color: "#e6e8eb"; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                            background: Rectangle { implicitWidth: 110; implicitHeight: 34; radius: 5
                                color: b.primary ? (b.down ? "#2f6fc0" : b.hovered ? "#3d7fd6" : "#2b5ea3") : (b.hovered ? "#30343b" : "#272a30")
                                border.color: b.primary ? "transparent" : "#3a3e46" }
                        }
                        Btn { text: "Save profile"; enabled: page.profile !== null; onClicked: { page.errorText = ""; page.client.requestWith("save_profile", { profile: page.collect() }) } }
                        Btn { text: "Launch"; primary: true; enabled: page.profile !== null; onClicked: { page.errorText = ""; page.client.requestWith("launch", { id: page.profile.id }) } }
                    }
                    Text { visible: page.status.length; text: page.status; color: "#5cb85c"; wrapMode: Text.Wrap; Layout.fillWidth: true; textFormat: Text.PlainText }
                    Text { visible: page.errorText.length; text: page.errorText; color: "#d9534f"; wrapMode: Text.Wrap; Layout.fillWidth: true; textFormat: Text.PlainText }

                    Rectangle { Layout.fillWidth: true; height: 1; color: "#2f333a" }
                    Text { text: "Compatibility reports"; color: "#e6e8eb"; font.pixelSize: 16 }
                    Text {
                        visible: page.reports && page.reports.reports.length === 0; color: "#8b919a"; font.pixelSize: 12
                        text: "No reports yet. The database ships empty, and KProton never invents compatibility data."
                    }
                    Repeater {
                        model: page.reports ? page.reports.reports : []
                        Rectangle {
                            required property var modelData
                            Layout.fillWidth: true; radius: 4; color: "#17191c"; implicitHeight: rc.implicitHeight + 12
                            ColumnLayout {
                                id: rc; anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 6; spacing: 2
                                RowLayout {
                                    StatusBadge { status: modelData.status }
                                    Text {
                                        font.pixelSize: 11; Layout.fillWidth: true
                                        color: modelData.source === "verified_test" ? "#6fd08c" : "#8b919a"
                                        text: (modelData.source === "verified_test" ? "Verified test (run #" + modelData.test_run_id + ")"
                                              : modelData.origin === "imported" ? "Imported community report from " + modelData.signer.slice(0, 16) + (modelData.original_source ? " (was " + modelData.original_source.replace("_", " ") + " there)" : "")
                                              : modelData.source + " report") + " · " + new Date(modelData.created_at * 1000).toLocaleDateString()
                                    }
                                }
                                Text { text: modelData.notes; color: "#c9cdd3"; font.pixelSize: 12; wrapMode: Text.Wrap; Layout.fillWidth: true; textFormat: Text.PlainText }
                                Text { text: [modelData.distro, modelData.kernel, modelData.gpu, modelData.gpu_driver].filter(x => x).join(" · "); color: "#6c727b"; font.pixelSize: 10; Layout.fillWidth: true; elide: Text.ElideRight; textFormat: Text.PlainText }
                            }
                        }
                    }
                    Text { visible: page.runs.length > 0; text: "Test runs"; color: "#8b919a"; font.pixelSize: 12 }
                    Repeater {
                        model: page.runs
                        Text {
                            required property var modelData
                            font.pixelSize: 11; color: modelData.outcome === "pass" ? "#6fd08c" : modelData.outcome === "fail" ? "#ff8a8a" : "#e0b85a"
                            text: "#" + modelData.id + " " + modelData.outcome + " — " + (modelData.notes || "") + (modelData.verified_report ? " · verified" : " · not verified (kproton verify " + modelData.id + " …)")
                            textFormat: Text.PlainText
                        }
                    }
                    Text { text: "Submit a community report (unverified; your distro, kernel and GPU are added automatically)"; color: "#8b919a"; font.pixelSize: 12; wrapMode: Text.Wrap; Layout.fillWidth: true }
                    RowLayout {
                        Layout.fillWidth: true; spacing: 8
                        ComboBox {
                            id: statusBox; model: page.statuses; Layout.preferredWidth: 230
                            displayText: currentText.replace(/_/g, " ")
                            contentItem: Text { leftPadding: 10; text: statusBox.displayText; color: "#e6e8eb"; font.pixelSize: 13; verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight }
                            background: Rectangle { implicitHeight: 32; radius: 4; color: "#17191c"; border.color: statusBox.activeFocus ? "#4a8fe7" : "#3a3e46" }
                        }
                        Field { id: notesField; placeholderText: "What did you test and what happened?" }
                        Btn {
                            id: submitBtn; text: "Submit"; primary: true; opacity: enabled ? 1 : 0.5; enabled: notesField.text.trim().length > 0 && page.selected !== null
                            onClicked: { page.errorText = ""; page.client.requestWith("add_report", { report: {
                                steam_appid: page.selected.appid, game_name: page.selected.name, source: "community",
                                status: statusBox.currentText, notes: notesField.text.trim() } }) }
                        }
                    }

                    // Launch plan: honest about what Steam will and won't apply.
                    Rectangle {
                        visible: page.plan !== null; Layout.fillWidth: true; radius: 5; color: "#17191c"; border.color: "#2f333a"
                        implicitHeight: planCol.implicitHeight + 24
                        ColumnLayout {
                            id: planCol; anchors.fill: parent; anchors.margins: 12; spacing: 6
                            Text { text: "Launch plan"; color: "#8b919a" }
                            Text { text: page.plan ? page.plan.program + " " + page.plan.args.join(" ") : ""; color: "#c9cdd3"; font.family: "monospace"; wrapMode: Text.WrapAnywhere; Layout.fillWidth: true; textFormat: Text.PlainText }
                            Repeater { model: page.plan ? page.plan.notes : []
                                Text { required property var modelData; text: "• " + modelData; color: "#8b919a"; wrapMode: Text.Wrap; Layout.fillWidth: true } }
                            RowLayout {
                                visible: page.plan && page.plan.steam_launch_options; Layout.fillWidth: true
                                TextField { id: lo; readOnly: true; Layout.fillWidth: true; color: "#e6e8eb"; font.family: "monospace"
                                    text: page.plan && page.plan.steam_launch_options ? page.plan.steam_launch_options : ""
                                    background: Rectangle { color: "#101214"; radius: 4; border.color: "#3a3e46" } }
                                Button { text: "Copy"; onClicked: { lo.selectAll(); lo.copy(); lo.deselect(); page.status = "Launch options copied — paste into Steam › Properties › Launch Options" } }
                            }
                        }
                    }
                }
            }
        }
    }
}
