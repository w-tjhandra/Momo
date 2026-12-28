import QtQuick
import QtQuick.Layouts
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid
import org.kde.kirigami as Kirigami
import org.momo.monitor 1.0

PlasmoidItem {
    id: root

    preferredRepresentation: compactRepresentation
    hideOnWindowDeactivate: !root.pinned

    property bool pinned: false
    property var profilesStore: ({ active_id: "default", profiles: [] })

    readonly property bool isPlanar: Plasmoid.formFactor === PlasmaCore.Types.Planar
    readonly property bool isVerticalPanel: Plasmoid.formFactor === PlasmaCore.Types.Vertical

    readonly property string displayMode: Plasmoid.configuration.displayMode
    readonly property bool useIcons: displayMode === "icons" || displayMode === "both"
    readonly property bool useText: displayMode === "text" || displayMode === "both"
    readonly property string layoutType: Plasmoid.configuration.layoutType
    readonly property string backgroundType: Plasmoid.configuration.backgroundType
    readonly property int panelPadding: Plasmoid.configuration.panelPadding
    readonly property int effectiveFontSize: Plasmoid.configuration.fontSize
    readonly property string fontFamily: Plasmoid.configuration.fontFamily
    readonly property bool fontBold: Plasmoid.configuration.fontBold
    readonly property int iconSize: Plasmoid.configuration.iconSize
    readonly property bool showSeparators: Plasmoid.configuration.showSeparators

    readonly property color baseTextColor: (Plasmoid.configuration.useCustomColors && Plasmoid.configuration.fontColor !== "")
        ? Plasmoid.configuration.fontColor
        : Kirigami.Theme.textColor
    readonly property color resolvedLabelColor: (Plasmoid.configuration.useCustomColors && Plasmoid.configuration.labelColor !== "")
        ? Plasmoid.configuration.labelColor
        : Kirigami.Theme.textColor
    readonly property color resolvedIconColor: (Plasmoid.configuration.useCustomColors && Plasmoid.configuration.iconColor !== "")
        ? Plasmoid.configuration.iconColor
        : Kirigami.Theme.textColor

    function splitCsv(raw) {
        if (!raw || String(raw).trim() === "") {
            return [];
        }
        return String(raw).split(",").map(function(s) { return s.trim(); }).filter(function(s) { return s.length > 0; });
    }

    function parseGpuLabels(raw) {
        var out = {};
        if (!raw) return out;
        var pairs = String(raw).split(",");
        for (var i = 0; i < pairs.length; i++) {
            var idx = pairs[i].indexOf("=");
            if (idx > 0) {
                var k = pairs[i].slice(0, idx).trim();
                var v = pairs[i].slice(idx + 1).trim();
                if (k && v) out[k] = v;
            }
        }
        return out;
    }

    function groupCfg(id) {
        var c = Plasmoid.configuration;
        return {
            enabled: Boolean(c[id + "Enabled"]),
            visibility: String(c[id + "Visibility"] || "both"),
            sub_metrics: splitCsv(c[id + "SubMetrics"]),
            label: String(c[id + "Label"] || id.toUpperCase()),
            icon: String(c[id + "Icon"] || "system-symbolic")
        };
    }

    readonly property string builtConfigJson: {
        var c = Plasmoid.configuration;
        var order = splitCsv(c.metricOrder);
        if (order.length === 0) {
            order = ["cpu", "ram", "swap", "temp", "gpu", "bat", "net", "disk", "fan", "uptime"];
        }
        return JSON.stringify({
            update_interval_ms: c.updateInterval,
            memory_unit: c.memoryUnit === "gb" ? "gb" : "gib",
            merge_family_metrics: c.mergeFamilyMetrics,
            metric_order: order,
            pinned_metrics: splitCsv(c.pinnedMetrics),
            primary_temp_sensor: c.primaryTempSensor || "",
            gpu_labels: parseGpuLabels(c.gpuLabels),
            enable_threshold_colors: c.enableThresholdColors,
            warning_color: c.warningColor || "#e5a50a",
            critical_color: c.criticalColor || "#da4453",
            allow_wake_suspended_gpu: c.allowWakeSuspendedGpu,
            thresholds: {
                cpu_warn: c.cpuWarningThreshold,
                cpu_crit: c.cpuCriticalThreshold,
                temp_warn: c.tempWarningThreshold,
                temp_crit: c.tempCriticalThreshold,
                system_warn: c.systemWarningThreshold,
                system_crit: c.systemCriticalThreshold,
                ram_warn: c.ramWarningThreshold,
                ram_crit: c.ramCriticalThreshold,
                swap_warn: c.swapWarningThreshold,
                swap_crit: c.swapCriticalThreshold,
                ram_temp_warn: c.ramTempWarningThreshold,
                ram_temp_crit: c.ramTempCriticalThreshold,
                gpu_warn: c.gpuWarningThreshold,
                gpu_crit: c.gpuCriticalThreshold,
                gpu_temp_warn: c.gpuTempWarningThreshold,
                gpu_temp_crit: c.gpuTempCriticalThreshold,
                bat_low_warn: c.batteryLowWarningThreshold,
                bat_low_crit: c.batteryLowCriticalThreshold,
                disk_warn: c.diskWarningThreshold,
                disk_crit: c.diskCriticalThreshold,
                disk_temp_warn: c.diskTempWarningThreshold,
                disk_temp_crit: c.diskTempCriticalThreshold
            },
            groups: {
                cpu: groupCfg("cpu"),
                ram: groupCfg("ram"),
                swap: groupCfg("swap"),
                temp: groupCfg("temp"),
                gpu: groupCfg("gpu"),
                bat: groupCfg("bat"),
                net: groupCfg("net"),
                disk: groupCfg("disk"),
                fan: groupCfg("fan"),
                uptime: groupCfg("uptime")
            }
        });
    }

    function toggleMetricPin(metricId) {
        var list = splitCsv(Plasmoid.configuration.pinnedMetrics);
        var idx = list.indexOf(metricId);
        if (idx >= 0) {
            list.splice(idx, 1);
        } else {
            list.push(metricId);
        }
        Plasmoid.configuration.pinnedMetrics = list.join(",");
        Plasmoid.configuration.writeConfig();
    }

    function reloadProfiles() {
        try {
            var parsed = JSON.parse(momoEngine.loadProfilesJson());
            if (parsed && Array.isArray(parsed.profiles)) {
                root.profilesStore = parsed;
            }
        } catch (e) {}
    }

    function activateProfile(profileId) {
        var list = root.profilesStore.profiles || [];
        for (var i = 0; i < list.length; i++) {
            if (list[i].id === profileId) {
                var patch = list[i].config || {};
                for (var key in patch) {
                    if (Object.prototype.hasOwnProperty.call(patch, key) && key in Plasmoid.configuration) {
                        Plasmoid.configuration[key] = patch[key];
                    }
                }
                Plasmoid.configuration.activeProfileId = profileId;
                Plasmoid.configuration.writeConfig();
                root.profilesStore.active_id = profileId;
                momoEngine.saveProfilesJson(JSON.stringify(root.profilesStore));
                break;
            }
        }
    }

    function activeProfileName() {
        var list = root.profilesStore.profiles || [];
        var active = Plasmoid.configuration.activeProfileId || root.profilesStore.active_id;
        for (var i = 0; i < list.length; i++) {
            if (list[i].id === active) return list[i].name;
        }
        return "Default";
    }

    MomoMonitor {
        id: momoEngine
        popupOpen: root.expanded
        configJson: root.builtConfigJson
    }

    Component.onCompleted: {
        root.reloadProfiles();
        momoEngine.configJson = root.builtConfigJson;
        Plasmoid.backgroundHints = root.isPlanar
            ? (root.backgroundType === "shadow" ? PlasmaCore.Types.ShadowBackground
                : (root.backgroundType === "transparent" ? PlasmaCore.Types.NoBackground : PlasmaCore.Types.DefaultBackground))
            : PlasmaCore.Types.DefaultBackground;
        if (Plasmoid.configuration.configuredShortcut && Plasmoid.configuration.configuredShortcut !== "none") {
            Plasmoid.globalShortcut = Plasmoid.configuration.configuredShortcut;
        }
    }

    compactRepresentation: CompactView {
        metricsModel: momoEngine.compactItems
        ready: momoEngine.ready
        layoutType: root.layoutType
        backgroundType: root.backgroundType
        panelPadding: root.panelPadding
        isPlanar: root.isPlanar
        isVerticalPanel: root.isVerticalPanel
        useIcons: root.useIcons
        useText: root.useText
        effectiveFontSize: root.effectiveFontSize
        fontFamily: root.fontFamily
        fontBold: root.fontBold
        iconSize: root.iconSize
        baseTextColor: root.baseTextColor
        labelColor: root.resolvedLabelColor
        iconColor: root.resolvedIconColor
        labelOpacity: 0.78
        separatorOpacity: 0.25
        showSeparators: root.showSeparators
        onToggleExpanded: root.expanded = !root.expanded

        Layout.preferredWidth: implicitWidth
        Layout.preferredHeight: implicitHeight
        Layout.minimumWidth: implicitWidth
        Layout.minimumHeight: implicitHeight
    }

    fullRepresentation: Loader {
        id: fullRepLoader
        Layout.preferredWidth: Kirigami.Units.gridUnit * 19
        Layout.preferredHeight: Kirigami.Units.gridUnit * 23
        Layout.minimumWidth: Kirigami.Units.gridUnit * 15
        Layout.maximumWidth: Kirigami.Units.gridUnit * 26
        Layout.minimumHeight: Kirigami.Units.gridUnit * 10
        Layout.maximumHeight: Kirigami.Units.gridUnit * 38

        active: root.expanded
        sourceComponent: FullView {
            groupsModel: momoEngine.popupGroups
            baseTextColor: root.baseTextColor
            labelColor: root.resolvedLabelColor
            iconColor: root.resolvedIconColor
            fontBold: root.fontBold
            pinned: root.pinned
            profiles: root.profilesStore.profiles || []
            activeProfileId: Plasmoid.configuration.activeProfileId || root.profilesStore.active_id || "default"
            activeProfileName: root.activeProfileName()
            onTogglePinned: root.pinned = !root.pinned
            onToggleMetricPin: function(metricId) { root.toggleMetricPin(metricId); }
            onRefreshRequested: momoEngine.rescan()
            onOpenSystemMonitorRequested: momoEngine.openSystemMonitor()
            onActivateProfile: function(id) { root.activateProfile(id); }
        }
    }

    Connections {
        target: Plasmoid
        function onActivated() {
            if (profileSwitcher.visible) {
                profileSwitcher.close();
                return;
            }
            root.reloadProfiles();
            root.expanded = false;
            profileSwitcher.open();
        }
    }

    ProfileSwitcherPopup {
        id: profileSwitcher
        visualParent: root.compactRepresentationItem || root
        profiles: root.profilesStore.profiles || []
        activeProfileId: Plasmoid.configuration.activeProfileId || root.profilesStore.active_id || "default"
        onProfileSelected: function(id) { root.activateProfile(id); }
    }

    toolTipMainText: "Momo"
    toolTipSubText: "Rust-powered live system vitals"
}
