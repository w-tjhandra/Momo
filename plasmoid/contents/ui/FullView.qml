import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import org.kde.plasma.components as PlasmaComponents
import org.kde.kirigami as Kirigami

ColumnLayout {
    id: fullView
    spacing: 0

    required property var groupsModel
    required property color baseTextColor
    required property color labelColor
    required property color iconColor
    required property bool fontBold
    required property bool pinned
    property var profiles: []
    property string activeProfileId: "default"
    property string activeProfileName: "Default"

    signal togglePinned()
    signal toggleMetricPin(string metricId)
    signal refreshRequested()
    signal openSystemMonitorRequested()
    signal activateProfile(string id)

    property var expandedGroups: ({ cpu: true, ram: true, gpu: true })

    function isGroupExpanded(key) {
        return Boolean(expandedGroups[key]);
    }

    function toggleGroup(key) {
        var copy = Object.assign({}, expandedGroups);
        copy[key] = !copy[key];
        expandedGroups = copy;
    }

    function resolveIcon(name) {
        if (!name) return Qt.resolvedUrl("../icons/system-symbolic.svg");
        var str = String(name);
        var bundled = [
            "cpu-symbolic", "memory-symbolic", "temperature-symbolic",
            "gpu-symbolic", "battery-symbolic", "voltage-symbolic",
            "network-symbolic", "storage-symbolic", "fan-symbolic",
            "system-symbolic"
        ];
        if (bundled.indexOf(str) >= 0) {
            return Qt.resolvedUrl("../icons/" + str + ".svg");
        }
        return str;
    }

    // Header toolbar
    RowLayout {
        Layout.fillWidth: true
        Layout.margins: Kirigami.Units.smallSpacing * 2
        spacing: Kirigami.Units.smallSpacing

        Kirigami.Icon {
            source: Qt.resolvedUrl("../icons/momo.svg")
            implicitWidth: Kirigami.Units.iconSizes.smallMedium
            implicitHeight: Kirigami.Units.iconSizes.smallMedium
        }

        PlasmaComponents.Label {
            text: "Momo"
            font.bold: true
            font.pointSize: Kirigami.Theme.defaultFont.pointSize + 1
            Layout.fillWidth: true
        }

        PlasmaComponents.ToolButton {
            icon.name: "view-refresh"
            PlasmaComponents.ToolTip.text: i18n("Rescan hardware sensors")
            PlasmaComponents.ToolTip.visible: hovered
            onClicked: fullView.refreshRequested()
        }

        PlasmaComponents.ToolButton {
            icon.name: "utilities-system-monitor"
            PlasmaComponents.ToolTip.text: i18n("Open System Monitor")
            PlasmaComponents.ToolTip.visible: hovered
            onClicked: fullView.openSystemMonitorRequested()
        }

        PlasmaComponents.ToolButton {
            icon.name: fullView.pinned ? "window-pin" : "window-unpin"
            checked: fullView.pinned
            PlasmaComponents.ToolTip.text: fullView.pinned ? i18n("Unpin popup") : i18n("Keep popup open")
            PlasmaComponents.ToolTip.visible: hovered
            onClicked: fullView.togglePinned()
        }
    }

    Kirigami.Separator {
        Layout.fillWidth: true
    }

    // Categorized accordion list
    ScrollView {
        Layout.fillWidth: true
        Layout.fillHeight: true
        clip: true
        contentWidth: availableWidth
        ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

        Column {
            width: parent.width
            spacing: 0

            Repeater {
                model: fullView.groupsModel || []

                delegate: Column {
                    id: groupBlock
                    required property var modelData
                    width: parent.width

                    readonly property string groupKey: modelData.key || ""
                    readonly property bool isExpanded: fullView.isGroupExpanded(groupKey)

                    PlasmaComponents.ItemDelegate {
                        width: parent.width
                        height: Math.round(Kirigami.Units.gridUnit * 1.9)
                        onClicked: fullView.toggleGroup(groupBlock.groupKey)

                        contentItem: RowLayout {
                            spacing: Kirigami.Units.smallSpacing

                            Kirigami.Icon {
                                source: fullView.resolveIcon(groupBlock.modelData.icon)
                                isMask: true
                                color: fullView.iconColor
                                implicitWidth: Kirigami.Units.iconSizes.small
                                implicitHeight: Kirigami.Units.iconSizes.small
                            }

                            PlasmaComponents.Label {
                                text: groupBlock.modelData.group_label || ""
                                font.bold: true
                                color: fullView.labelColor
                                Layout.fillWidth: true
                                elide: Text.ElideRight
                            }

                            PlasmaComponents.Label {
                                text: groupBlock.modelData.aggregate_value || ""
                                color: (groupBlock.modelData.aggregate_color && groupBlock.modelData.aggregate_color !== "")
                                    ? groupBlock.modelData.aggregate_color
                                    : fullView.baseTextColor
                                font.bold: fullView.fontBold
                            }

                            Kirigami.Icon {
                                source: groupBlock.isExpanded ? "arrow-down" : "arrow-right"
                                implicitWidth: 12
                                implicitHeight: 12
                                opacity: 0.65
                            }
                        }
                    }

                    Column {
                        width: parent.width
                        visible: groupBlock.isExpanded

                        Repeater {
                            model: groupBlock.modelData.items || []

                            delegate: PlasmaComponents.ItemDelegate {
                                required property var modelData
                                width: parent.width
                                height: Math.round(Kirigami.Units.gridUnit * 1.55)
                                enabled: Boolean(modelData.pinnable)
                                onClicked: {
                                    if (modelData.pinnable && modelData.id) {
                                        fullView.toggleMetricPin(modelData.id);
                                    }
                                }

                                contentItem: RowLayout {
                                    spacing: Kirigami.Units.smallSpacing

                                    Item { width: Kirigami.Units.gridUnit * 0.9 }

                                    PlasmaComponents.Label {
                                        text: modelData.label || ""
                                        color: fullView.labelColor
                                        opacity: 0.82
                                        Layout.fillWidth: true
                                        elide: Text.ElideRight
                                    }

                                    PlasmaComponents.Label {
                                        text: modelData.value || ""
                                        color: (modelData.color && modelData.color !== "")
                                            ? modelData.color
                                            : fullView.baseTextColor
                                        font.family: "monospace"
                                        font.bold: fullView.fontBold
                                    }

                                    Kirigami.Icon {
                                        visible: Boolean(modelData.pinnable)
                                        source: modelData.pinned ? "pin" : "window-pin"
                                        implicitWidth: 12
                                        implicitHeight: 12
                                        opacity: modelData.pinned ? 1.0 : 0.25
                                    }
                                }
                            }
                        }
                    }

                    Kirigami.Separator {
                        width: parent.width
                        opacity: 0.45
                    }
                }
            }
        }
    }

    // Footer profile switcher
    Kirigami.Separator {
        Layout.fillWidth: true
        visible: fullView.profiles && fullView.profiles.length > 0
    }

    RowLayout {
        visible: fullView.profiles && fullView.profiles.length > 0
        Layout.fillWidth: true
        Layout.margins: Kirigami.Units.smallSpacing * 2
        spacing: Kirigami.Units.smallSpacing

        PlasmaComponents.Label {
            text: i18n("Profile:")
            opacity: 0.7
            font.pointSize: Kirigami.Theme.smallFont.pointSize
        }

        PlasmaComponents.ComboBox {
            Layout.fillWidth: true
            model: fullView.profiles
            textRole: "name"
            valueRole: "id"
            currentIndex: {
                for (var i = 0; i < fullView.profiles.length; i++) {
                    if (fullView.profiles[i].id === fullView.activeProfileId) return i;
                }
                return 0;
            }
            onActivated: function(idx) {
                if (idx >= 0 && idx < fullView.profiles.length) {
                    fullView.activateProfile(fullView.profiles[idx].id);
                }
            }
        }
    }
}
