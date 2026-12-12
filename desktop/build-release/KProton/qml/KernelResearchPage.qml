import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Item {
    id: page
    required property var client
    property var caps: null
    property var scanRes: null
    property var detail: null
    property string errorText: ""
    readonly property var feasColor: ({ "user_mode_equivalent": "#6fd08c", "partial_analogue": "#e0b85a", "kernel_only": "#f0a070", "privileged_introspection": "#ff8a8a" })
    readonly property var feasText: ({ "user_mode_equivalent": "user-mode equivalent", "partial_analogue": "partial analogue", "kernel_only": "kernel only", "privileged_introspection": "privileged introspection" })

    function scan(dir) { scanRes = null; detail = null; client.requestWith("scan_drivers", { dir: dir }) }
    function analyze(path) { errorText = ""; client.requestWith("analyze_driver", { path: path }) }

    Component.onCompleted: client.request("kernel_capabilities")
    Connections {
        target: page.client
        function onResult(m, d) {
            if (m === "kernel_capabilities") { page.caps = d; if (d.wine_driver_dirs.length) { dirField.text = d.wine_driver_dirs[0]; page.scan(d.wine_driver_dirs[0]) } }
            else if (m === "scan_drivers") {
                page.scanRes = d
                const first = d.drivers.find(x => !x.error && x.kernel_imports > 0)
                if (first) page.analyze(first.path)
            }
            else if (m === "analyze_driver") page.detail = d
        }
        function onError(m, msg) { page.errorText = msg }
    }

    component Label2: Text { color: "#8b919a"; font.pixelSize: 12 }
    component Val: Text { color: "#c9cdd3"; font.pixelSize: 12; textFormat: Text.PlainText }

    ScrollView {
        anchors.fill: parent; anchors.margins: 24; contentWidth: availableWidth; clip: true
        ColumnLayout {
            width: parent.width; spacing: 14
            Text { text: "Kernel Research"; color: "#e6e8eb"; font.pixelSize: 22 }
            Text {
                Layout.fillWidth: true; wrapMode: Text.Wrap; color: "#8b919a"; font.pixelSize: 12
                text: "Static analysis only. KProton reads PE headers and import tables, and never loads or runs a Windows driver. The NT → Linux mapping is a research classification, not a translation layer."
            }

            // ---- Linux kernel capabilities
            Rectangle {
                Layout.fillWidth: true; radius: 6; color: "#1f2226"; border.color: "#2f333a"; implicitHeight: kc.implicitHeight + 24
                ColumnLayout {
                    id: kc; anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 12; spacing: 8
                    Text { text: "Linux kernel"; color: "#e6e8eb"; font.pixelSize: 15 }
                    GridLayout {
                        columns: 4; columnSpacing: 20; rowSpacing: 4; visible: page.caps !== null
                        Label2 { text: "Release" } Val { text: page.caps ? page.caps.release : "" }
                        Label2 { text: "Config" } Val { text: page.caps && page.caps.config_source ? page.caps.config_source : "not readable" }
                        Label2 { text: "Active LSMs" } Val { text: page.caps ? page.caps.active_lsms.join(", ") : "" }
                        Label2 { text: "Module sig enforced" } Val { text: page.caps ? String(page.caps.module_sig_enforce) : "" }
                        Label2 { text: "Yama ptrace_scope" } Val { text: page.caps ? String(page.caps.yama_ptrace_scope) : "" }
                        Label2 { text: "VM experiments" } Val { text: page.caps ? ("KVM " + (page.caps.kvm_available ? "yes" : "no") + ", QEMU " + (page.caps.qemu_available ? "yes" : "no")) : "" }
                    }
                    Flow {
                        Layout.fillWidth: true; spacing: 6
                        Repeater {
                            model: page.caps ? page.caps.options : []
                            Rectangle {
                                required property var modelData
                                readonly property bool on: modelData.value === "y" || modelData.value === "m"
                                radius: 4; height: 24; width: ot.implicitWidth + 14
                                color: on ? "#1c3324" : "#2c2f35"; border.color: on ? "#2f6a42" : "#3a3e46"
                                Text { id: ot; anchors.centerIn: parent; font.pixelSize: 11; color: parent.on ? "#8fdca6" : "#8b919a"
                                       text: modelData.name.replace("CONFIG_", "") + "=" + (modelData.value || "?") }
                                ToolTip.visible: hov.containsMouse; ToolTip.text: modelData.purpose
                                MouseArea { id: hov; anchors.fill: parent; hoverEnabled: true }
                            }
                        }
                    }
                }
            }

            // ---- driver scan
            RowLayout {
                Layout.fillWidth: true; spacing: 8
                TextField {
                    id: dirField; Layout.fillWidth: true; color: "#e6e8eb"; placeholderText: "Directory or .sys file (absolute path)"; placeholderTextColor: "#5b616a"
                    background: Rectangle { color: "#17191c"; radius: 4; border.color: dirField.activeFocus ? "#4a8fe7" : "#3a3e46" }
                    onAccepted: scanBtn.clicked()
                }
                Button {
                    id: scanBtn; text: "Analyse"
                    onClicked: dirField.text.toLowerCase().endsWith(".sys") || dirField.text.toLowerCase().endsWith(".exe") || dirField.text.toLowerCase().endsWith(".dll") ? page.analyze(dirField.text) : page.scan(dirField.text)
                    contentItem: Text { text: scanBtn.text; color: "#e6e8eb"; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                    background: Rectangle { implicitWidth: 90; implicitHeight: 32; radius: 5; color: scanBtn.hovered ? "#3d7fd6" : "#2b5ea3" }
                }
            }
            Text { visible: page.errorText.length; text: page.errorText; color: "#d9534f"; textFormat: Text.PlainText }

            RowLayout {
                Layout.fillWidth: true; spacing: 14; Layout.alignment: Qt.AlignTop
                // driver list
                Rectangle {
                    Layout.preferredWidth: 420; Layout.maximumWidth: 420; Layout.alignment: Qt.AlignTop
                    radius: 6; color: "#1f2226"; border.color: "#2f333a"; implicitHeight: Math.max(80, dl.implicitHeight + 16)
                    Column {
                        id: dl; anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 8
                        Text { text: page.scanRes ? page.scanRes.count + " .sys files" : "…"; color: "#8b919a"; font.pixelSize: 12; bottomPadding: 6 }
                        Repeater {
                            model: page.scanRes ? page.scanRes.drivers : []
                            Rectangle {
                                required property var modelData
                                width: dl.width; height: 40; radius: 4
                                color: page.detail && page.detail.path === modelData.path ? "#262a31" : (dm.containsMouse ? "#22252a" : "transparent")
                                Column {
                                    x: 8; anchors.verticalCenter: parent.verticalCenter
                                    Text { text: modelData.path.split("/").pop(); color: "#e6e8eb"; font.pixelSize: 13; textFormat: Text.PlainText }
                                    Text {
                                        font.pixelSize: 11; color: modelData.error ? "#d9534f" : "#8b919a"
                                        text: modelData.error ? modelData.error : (modelData.kind + " · " + modelData.models.join("+") + " · " + modelData.kernel_imports + " kernel imports" + (modelData.wine_exported !== null ? ", " + modelData.wine_exported + " in Wine" : ""))
                                    }
                                }
                                Rectangle { visible: !modelData.error && modelData.privileged_apis > 0; anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter
                                    width: 10; height: 10; radius: 5; color: "#ff8a8a" }
                                MouseArea { id: dm; anchors.fill: parent; hoverEnabled: true; onClicked: page.analyze(modelData.path) }
                            }
                        }
                    }
                }
                // detail
                Rectangle {
                    Layout.fillWidth: true; Layout.preferredWidth: 500; Layout.alignment: Qt.AlignTop
                    radius: 6; color: "#1f2226"; border.color: "#2f333a"; implicitHeight: Math.max(80, dd.implicitHeight + 24)
                    Text { visible: !page.detail; anchors.centerIn: parent; text: "Select a driver"; color: "#5b616a" }
                    ColumnLayout {
                        id: dd; visible: page.detail !== null
                        anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 12; spacing: 8
                        readonly property var a: page.detail ? page.detail.analysis : null
                        readonly property var r: page.detail ? page.detail.research : null
                        Text { text: page.detail ? page.detail.path.split("/").pop() : ""; color: "#e6e8eb"; font.pixelSize: 16; textFormat: Text.PlainText }
                        GridLayout {
                            columns: 4; columnSpacing: 16; rowSpacing: 4
                            Label2 { text: "Type" } Val { text: dd.a ? dd.a.kind + " (" + dd.a.subsystem_name + ")" : "" }
                            Label2 { text: "Model" } Val { text: dd.a ? dd.a.driver_models.join(", ") || "—" : "" }
                            Label2 { text: "Machine" } Val { text: dd.a ? dd.a.machine : "" }
                            Label2 { text: "Origin" } Val { text: dd.a ? (dd.a.origin === "wine_builtin" ? "Wine builtin" : "unknown") : "" }
                            Label2 { text: "Signature" } Val { text: dd.a ? (dd.a.has_embedded_signature ? "embedded (not verified)" : "none") : "" }
                            Label2 { text: "Integrity flag" } Val { text: dd.a ? String(dd.a.force_integrity) : "" }
                            Label2 { text: "Imports / exports" } Val { text: dd.a ? dd.a.import_count + " / " + dd.a.exports.length : "" }
                            Label2 { text: "W+X sections" } Val { text: dd.a ? (dd.a.wx_sections.join(", ") || "none") : "" }
                        }
                        Text {
                            visible: dd.r !== null; color: "#aab0b8"; font.pixelSize: 12; Layout.fillWidth: true; wrapMode: Text.Wrap
                            text: dd.r ? (dd.r.kernel_import_total + " kernel API imports; " + (dd.r.exported_by_wine_total !== null ? dd.r.exported_by_wine_total + " are exported by Wine's kernel builtins (exports may be stubs)." : "no Wine reference available.")) : ""
                        }
                        Text {
                            visible: dd.r && dd.r.privileged_introspection_apis.length > 0; color: "#ff8a8a"; font.pixelSize: 12; Layout.fillWidth: true; wrapMode: Text.Wrap
                            text: dd.r ? "Uses privileged introspection APIs: " + dd.r.privileged_introspection_apis.join(", ") + ". These inspect or control other processes or the kernel. Linux restricts this on purpose, so KProton will not emulate it." : ""
                        }
                        Repeater {
                            model: dd.r ? dd.r.families : []
                            Rectangle {
                                required property var modelData
                                Layout.fillWidth: true; radius: 4; color: "#17191c"; implicitHeight: fc.implicitHeight + 12
                                ColumnLayout {
                                    id: fc; anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 6; spacing: 2
                                    RowLayout {
                                        Text { text: modelData.family.description; color: "#c9cdd3"; font.pixelSize: 12; Layout.fillWidth: true; elide: Text.ElideRight }
                                        Text { text: page.feasText[modelData.family.feasibility]; color: page.feasColor[modelData.family.feasibility]; font.pixelSize: 11 }
                                        Text { text: modelData.apis.length + (modelData.exported_by_wine !== null ? " (" + modelData.exported_by_wine + " Wine)" : ""); color: "#8b919a"; font.pixelSize: 11 }
                                    }
                                    Text { text: "Linux: " + modelData.family.linux_analogue; color: "#6c727b"; font.pixelSize: 11 }
                                    Text { text: modelData.apis.join(", "); color: "#7f8790"; font.pixelSize: 10; font.family: "monospace"; wrapMode: Text.WrapAnywhere; Layout.fillWidth: true }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
