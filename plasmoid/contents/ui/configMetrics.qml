import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kcmutils as KCM

KCM.SimpleKCM {
    id: page

    property bool cfg_cpuEnabled: true
    property string cfg_cpuVisibility: "both"
    property string cfg_cpuSubMetrics: "usage,freq,temp"
    property bool cfg_ramEnabled: true
    property string cfg_ramVisibility: "both"
    property string cfg_ramSubMetrics: "percentage"
    property bool cfg_swapEnabled: false
    property string cfg_swapVisibility: "popup"
    property string cfg_swapSubMetrics: "percent,used"
    property bool cfg_tempEnabled: true
    property string cfg_tempVisibility: "both"
    property string cfg_tempSubMetrics: "system"
    property bool cfg_gpuEnabled: true
    property string cfg_gpuVisibility: "both"
    property string cfg_gpuSubMetrics: "usage,vram,temp"
    property bool cfg_batEnabled: true
    property string cfg_batVisibility: "both"
    property string cfg_batSubMetrics: "percentage,power"
    property bool cfg_netEnabled: true
    property string cfg_netVisibility: "both"
    property string cfg_netSubMetrics: "down,up"
    property bool cfg_diskEnabled: true
    property string cfg_diskVisibility: "both"
    property string cfg_diskSubMetrics: "read,write"
    property bool cfg_fanEnabled: true
    property string cfg_fanVisibility: "popup"
    property string cfg_fanSubMetrics: "speed"
    property bool cfg_uptimeEnabled: true
    property string cfg_uptimeVisibility: "popup"
    property string cfg_uptimeSubMetrics: "uptime"
    property string cfg_primaryTempSensor: ""
    property string cfg_gpuLabels: ""

    readonly property var groupsMeta: [
        { id: "cpu", title: "CPU", subs: ["usage", "freq", "temp", "load1", "load5", "load15", "core"] },
        { id: "ram", title: "RAM", subs: ["percentage", "used", "temp"] },
        { id: "swap", title: "Swap", subs: ["percent", "used"] },
        { id: "temp", title: "System Temperature", subs: ["system", "coolant"] },
        { id: "gpu", title: "GPU", subs: ["usage", "vram", "temp", "freq", "power"] },
        { id: "bat", title: "Battery", subs: ["percentage", "power", "health"] },
        { id: "net", title: "Network", subs: ["down", "up", "totalDown", "totalUp", "signal", "ip"] },
        { id: "disk", title: "Disk", subs: ["read", "write", "usage", "space", "temp"] },
        { id: "fan", title: "Fan", subs: ["speed"] },
        { id: "uptime", title: "Uptime", subs: ["uptime"] }
    ]

    function hasSub(groupId, sub) {
        var raw = String(page["cfg_" + groupId + "SubMetrics"] || "");
        var list = raw.split(",").map(function(s) { return s.trim(); });
        return list.indexOf(sub) >= 0;
    }

    function toggleSub(groupId, sub) {
        var raw = String(page["cfg_" + groupId + "SubMetrics"] || "");
        var list = raw.split(",").map(function(s) { return s.trim(); }).filter(function(s) { return s.length > 0; });
        var idx = list.indexOf(sub);
        if (idx >= 0) {
            list.splice(idx, 1);
        } else {
            list.push(sub);
        }
        page["cfg_" + groupId + "SubMetrics"] = list.join(",");
    }

    ColumnLayout {
        spacing: Kirigami.Units.largeSpacing

        Label {
            text: i18n("Disabled sensors and popup-only sensors (when closed) perform zero syscalls.")
            opacity: 0.72
            wrapMode: Text.Wrap
            Layout.fillWidth: true
        }

        Repeater {
            model: page.groupsMeta

            delegate: GroupBox {
                required property var modelData
                readonly property string gid: modelData.id
                title: modelData.title
                Layout.fillWidth: true

                ColumnLayout {
                    anchors.fill: parent
                    spacing: Kirigami.Units.smallSpacing

                    RowLayout {
                        Layout.fillWidth: true
                        CheckBox {
                            text: i18n("Enabled")
                            checked: Boolean(page["cfg_" + gid + "Enabled"])
                            onToggled: page["cfg_" + gid + "Enabled"] = checked
                        }
                        Item { Layout.fillWidth: true }
                        Label { text: i18n("Visibility:") }
                        ComboBox {
                            textRole: "label"
                            valueRole: "value"
                            model: [
                                { label: i18n("Panel + Popup"), value: "both" },
                                { label: i18n("Panel only"), value: "panel" },
                                { label: i18n("Popup only"), value: "popup" },
                                { label: i18n("Disabled"), value: "disabled" }
                            ]
                            currentIndex: {
                                var v = String(page["cfg_" + gid + "Visibility"] || "both");
                                if (v === "panel") return 1;
                                if (v === "popup") return 2;
                                if (v === "disabled") return 3;
                                return 0;
                            }
                            onActivated: function(idx) {
                                var vals = ["both", "panel", "popup", "disabled"];
                                page["cfg_" + gid + "Visibility"] = vals[idx] || "both";
                            }
                        }
                    }

                    Flow {
                        Layout.fillWidth: true
                        spacing: Kirigami.Units.smallSpacing

                        Repeater {
                            model: modelData.subs
                            delegate: CheckBox {
                                required property string modelData
                                text: modelData
                                checked: page.hasSub(gid, modelData)
                                onToggled: page.toggleSub(gid, modelData)
                            }
                        }
                    }
                }
            }
        }
    }
}
