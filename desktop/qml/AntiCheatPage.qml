import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Item {
    id: page
    required property var client
    property var rows: []
    property bool loading: true
    readonly property var basisText: ({
        "verified_test": "Verified test", "developer_manifest": "Developer declaration",
        "community": "Community report (unverified)", "vendor_architecture": "Vendor architecture (not tested per game)", "none": "No evidence"
    })

    Component.onCompleted: client.request("anti_cheat_all")
    Connections {
        target: page.client
        function onResult(m, d) { if (m === "anti_cheat_all") { page.rows = d; page.loading = false } }
        function onError(m, msg) { if (m === "anti_cheat_all") { page.loading = false; err.text = msg } }
    }

    ColumnLayout {
        anchors.fill: parent; anchors.margins: 24; spacing: 14
        RowLayout {
            Text { text: "Anti-Cheat"; color: "#e6e8eb"; font.pixelSize: 22; Layout.fillWidth: true }
            Text { text: page.rows.filter(r => r.assessments.length).length + " of " + page.rows.length + " games use detected anti-cheat"; color: "#8b919a" }
        }
        Text {
            Layout.fillWidth: true; wrapMode: Text.Wrap; color: "#8b919a"; font.pixelSize: 12
            text: "KProton finds anti-cheat from game files and reports support only when there is evidence for it. It never bypasses, disables or hides from anti-cheat. Server-side and built-in systems (VAC, RICOCHET) can't be found from files."
        }
        Text { id: err; visible: text.length; color: "#d9534f" }
        BusyIndicator { visible: page.loading; running: visible }

        ScrollView {
            Layout.fillWidth: true; Layout.fillHeight: true; contentWidth: availableWidth; clip: true
            ColumnLayout {
                width: parent.width; spacing: 10
                Repeater {
                    model: page.rows
                    delegate: Rectangle {
                        required property var modelData
                        Layout.fillWidth: true; radius: 6; color: "#1f2226"
                        border.color: modelData.overall === "unsupported" ? "#7a2a2e" : "#2f333a"
                        implicitHeight: col.implicitHeight + 24
                        ColumnLayout {
                            id: col; anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 12; spacing: 8
                            RowLayout {
                                Layout.fillWidth: true
                                Text { text: modelData.name; color: "#e6e8eb"; font.pixelSize: 15; textFormat: Text.PlainText; Layout.fillWidth: true }
                                Text { visible: modelData.developer_manifest; text: "developer manifest"; color: "#7fb2f0"; font.pixelSize: 11 }
                                StatusBadge { visible: modelData.overall !== null; status: modelData.overall || "unknown" }
                            }
                            Text {
                                visible: modelData.assessments.length === 0; color: "#8b919a"; font.pixelSize: 12
                                text: "No file-detectable anti-cheat found (" + modelData.entries_scanned + " entries scanned" + (modelData.scan_truncated ? ", scan limit reached" : "") + ")"
                            }
                            Text { visible: !!modelData.manifest_error; text: "Invalid kproton-anticheat.toml: " + modelData.manifest_error; color: "#d9534f"; font.pixelSize: 12; textFormat: Text.PlainText }
                            Repeater {
                                model: modelData.assessments
                                delegate: Rectangle {
                                    required property var modelData
                                    Layout.fillWidth: true; radius: 5; color: "#17191c"; border.color: "#2a2d33"
                                    implicitHeight: inner.implicitHeight + 20
                                    ColumnLayout {
                                        id: inner; anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 10; spacing: 5
                                        RowLayout {
                                            Text { text: modelData.name; color: "#c9cdd3"; font.pixelSize: 14; font.bold: true }
                                            StatusBadge { status: modelData.status }
                                            Text { text: page.basisText[modelData.basis]; color: "#6c727b"; font.pixelSize: 11; Layout.fillWidth: true }
                                        }
                                        Text { text: modelData.explanation; color: "#aab0b8"; wrapMode: Text.Wrap; Layout.fillWidth: true; font.pixelSize: 12; textFormat: Text.PlainText }
                                        Text { visible: modelData.requirements.length; text: "Requires: " + modelData.requirements.join(" · "); color: "#8b919a"; wrapMode: Text.Wrap; Layout.fillWidth: true; font.pixelSize: 12 }
                                        Repeater {
                                            model: modelData.diagnostics
                                            Text {
                                                required property var modelData
                                                text: (modelData.level === "error" ? "✖ " : modelData.level === "warning" ? "⚠ " : "ℹ ") + modelData.message
                                                color: modelData.level === "error" ? "#ff8a8a" : modelData.level === "warning" ? "#e0b85a" : "#7f8790"
                                                wrapMode: Text.Wrap; Layout.fillWidth: true; font.pixelSize: 12
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
