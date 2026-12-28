import QtQuick
import QtQuick.Layouts
import org.kde.plasma.components as PlasmaComponents
import org.kde.kirigami as Kirigami

Item {
    id: compactRoot

    required property var metricsModel
    property bool ready: false
    required property bool useIcons
    required property bool useText
    required property int effectiveFontSize
    required property string fontFamily
    required property bool fontBold
    required property int iconSize
    required property color baseTextColor
    required property color labelColor
    required property color iconColor
    required property string layoutType
    required property real labelOpacity
    required property real separatorOpacity
    required property bool showSeparators
    required property string backgroundType
    required property bool isPlanar
    property bool isVerticalPanel: false
    property int panelPadding: 2

    readonly property bool isVertical: layoutType === "vertical"
    readonly property bool customFont: effectiveFontSize > 0
    readonly property int hPadding: isPlanar
        ? ((backgroundType !== "transparent" && backgroundType !== "shadow") ? Math.round(Kirigami.Units.gridUnit * 0.75) : 0)
        : (isVerticalPanel ? 0 : panelPadding)
    readonly property int vPadding: isPlanar
        ? ((backgroundType !== "transparent" && backgroundType !== "shadow") ? Math.round(Kirigami.Units.smallSpacing * 0.75) : 0)
        : (isVerticalPanel ? panelPadding : 0)

    property var _stickyWidths: ({})

    function stickyWidth(key, currentW) {
        var prev = _stickyWidths[key] || 0;
        if (currentW > prev) {
            _stickyWidths[key] = currentW;
            return currentW;
        }
        return prev > 0 ? prev : currentW;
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

    implicitWidth: Math.max(Kirigami.Units.gridUnit, compactRow.implicitWidth + (hPadding * 2))
    implicitHeight: Math.max(Kirigami.Units.gridUnit, compactRow.implicitHeight + (vPadding * 2))

    signal toggleExpanded()

    Rectangle {
        visible: compactRoot.isPlanar && compactRoot.backgroundType !== "transparent" && compactRoot.backgroundType !== "shadow"
        anchors.centerIn: compactRow
        width: compactRow.implicitWidth + (compactRoot.hPadding * 2)
        height: compactRow.implicitHeight + (compactRoot.vPadding * 2)
        radius: Math.round(height * 0.5)
        color: compactRoot.backgroundType === "translucent"
            ? Qt.rgba(Kirigami.Theme.backgroundColor.r, Kirigami.Theme.backgroundColor.g, Kirigami.Theme.backgroundColor.b, 0.45)
            : Qt.rgba(Kirigami.Theme.backgroundColor.r, Kirigami.Theme.backgroundColor.g, Kirigami.Theme.backgroundColor.b, 0.82)
        border.color: Qt.rgba(Kirigami.Theme.textColor.r, Kirigami.Theme.textColor.g, Kirigami.Theme.textColor.b, 0.16)
        border.width: 1
    }

    TapHandler {
        onTapped: compactRoot.toggleExpanded()
    }

    RowLayout {
        id: compactRow
        anchors.centerIn: parent
        spacing: Math.round(Kirigami.Units.gridUnit * 0.55)

        PlasmaComponents.Label {
            visible: !compactRoot.ready || !compactRoot.metricsModel || compactRoot.metricsModel.length === 0
            text: "Momo"
            font.pixelSize: compactRoot.customFont ? compactRoot.effectiveFontSize : -1
            font.family: compactRoot.fontFamily
            font.bold: true
            color: compactRoot.baseTextColor
            opacity: 0.75
        }

        Repeater {
            model: compactRoot.metricsModel || []
            delegate: compactRoot.isVertical ? verticalDelegate : horizontalDelegate
        }
    }

    Component {
        id: segmentsRowComp
        RowLayout {
            property var segments: []
            property string parentKey: ""
            spacing: 0

            Repeater {
                model: segments || []
                delegate: RowLayout {
                    required property var modelData
                    required property int index
                    spacing: 0

                    PlasmaComponents.Label {
                        visible: index > 0
                        text: " · "
                        font.pixelSize: compactRoot.customFont ? compactRoot.effectiveFontSize : -1
                        font.family: compactRoot.fontFamily
                        color: compactRoot.labelColor
                        opacity: compactRoot.labelOpacity * 0.7
                        Layout.alignment: Qt.AlignVCenter
                    }

                    PlasmaComponents.Label {
                        text: modelData.text || ""
                        font.pixelSize: compactRoot.customFont ? compactRoot.effectiveFontSize : -1
                        font.family: compactRoot.fontFamily
                        font.bold: compactRoot.fontBold
                        color: (modelData.color && modelData.color !== "") ? modelData.color : compactRoot.baseTextColor
                        Layout.preferredWidth: compactRoot.stickyWidth(parentKey + ":" + (modelData.key || index), implicitWidth)
                        horizontalAlignment: Text.AlignHCenter
                        Layout.alignment: Qt.AlignVCenter
                    }
                }
            }
        }
    }

    Component {
        id: horizontalDelegate
        RowLayout {
            required property var modelData
            required property int index
            spacing: Math.round(Kirigami.Units.smallSpacing * 0.75)

            Rectangle {
                visible: index > 0 && compactRoot.showSeparators && !modelData.hide_separator
                Layout.preferredWidth: 1
                Layout.preferredHeight: Math.max(10, compactRoot.iconSize)
                color: compactRoot.baseTextColor
                opacity: compactRoot.separatorOpacity
                Layout.rightMargin: Math.round(Kirigami.Units.smallSpacing * 0.35)
                Layout.alignment: Qt.AlignVCenter
            }

            Kirigami.Icon {
                visible: compactRoot.useIcons && modelData.icon && modelData.icon !== ""
                source: compactRoot.resolveIcon(modelData.icon)
                isMask: true
                color: compactRoot.iconColor
                implicitWidth: compactRoot.iconSize
                implicitHeight: compactRoot.iconSize
                Layout.alignment: Qt.AlignVCenter
            }

            PlasmaComponents.Label {
                visible: compactRoot.useText && modelData.label && modelData.label !== ""
                text: (modelData.label || "") + ":"
                font.pixelSize: compactRoot.customFont ? compactRoot.effectiveFontSize : -1
                font.family: compactRoot.fontFamily
                color: compactRoot.labelColor
                opacity: compactRoot.labelOpacity
                Layout.alignment: Qt.AlignVCenter
            }

            PlasmaComponents.Label {
                visible: !modelData.segments || modelData.segments.length === 0
                text: modelData.value || ""
                font.pixelSize: compactRoot.customFont ? compactRoot.effectiveFontSize : -1
                font.family: compactRoot.fontFamily
                font.bold: compactRoot.fontBold
                color: (modelData.color && modelData.color !== "") ? modelData.color : compactRoot.baseTextColor
                Layout.preferredWidth: compactRoot.stickyWidth(modelData.key || ("idx:" + index), implicitWidth)
                horizontalAlignment: Text.AlignHCenter
                Layout.alignment: Qt.AlignVCenter
            }

            Loader {
                id: segLoader
                active: !!(modelData.segments && modelData.segments.length > 0)
                visible: active
                sourceComponent: segmentsRowComp
                Layout.alignment: Qt.AlignVCenter
                onLoaded: {
                    segLoader.item.segments = modelData.segments;
                    segLoader.item.parentKey = modelData.key || ("idx:" + index);
                }
                Connections {
                    target: compactRoot
                    function onMetricsModelChanged() {
                        if (segLoader.item && modelData && modelData.segments) {
                            segLoader.item.segments = modelData.segments;
                        }
                    }
                }
            }
        }
    }

    Component {
        id: verticalDelegate
        RowLayout {
            required property var modelData
            required property int index
            spacing: Kirigami.Units.smallSpacing

            Rectangle {
                visible: index > 0 && compactRoot.showSeparators && !modelData.hide_separator
                Layout.preferredWidth: 1
                Layout.fillHeight: true
                color: compactRoot.baseTextColor
                opacity: compactRoot.separatorOpacity
            }

            ColumnLayout {
                spacing: 1
                Layout.alignment: Qt.AlignVCenter

                PlasmaComponents.Label {
                    visible: !modelData.segments || modelData.segments.length === 0
                    text: modelData.value || ""
                    font.pixelSize: compactRoot.customFont ? compactRoot.effectiveFontSize : -1
                    font.family: compactRoot.fontFamily
                    font.bold: compactRoot.fontBold
                    color: (modelData.color && modelData.color !== "") ? modelData.color : compactRoot.baseTextColor
                    horizontalAlignment: Text.AlignHCenter
                    Layout.alignment: Qt.AlignHCenter
                }

                Loader {
                    id: vertSegLoader
                    active: !!(modelData.segments && modelData.segments.length > 0)
                    visible: active
                    sourceComponent: segmentsRowComp
                    Layout.alignment: Qt.AlignHCenter
                    onLoaded: {
                        vertSegLoader.item.segments = modelData.segments;
                        vertSegLoader.item.parentKey = modelData.key || ("idx:" + index);
                    }
                    Connections {
                        target: compactRoot
                        function onMetricsModelChanged() {
                            if (vertSegLoader.item && modelData && modelData.segments) {
                                vertSegLoader.item.segments = modelData.segments;
                            }
                        }
                    }
                }

                RowLayout {
                    visible: compactRoot.useIcons || compactRoot.useText
                    spacing: 2
                    Layout.alignment: Qt.AlignHCenter

                    Kirigami.Icon {
                        visible: compactRoot.useIcons && modelData.icon && modelData.icon !== ""
                        source: compactRoot.resolveIcon(modelData.icon)
                        isMask: true
                        color: compactRoot.iconColor
                        implicitWidth: Math.round(compactRoot.iconSize * 0.85)
                        implicitHeight: Math.round(compactRoot.iconSize * 0.85)
                    }

                    PlasmaComponents.Label {
                        visible: compactRoot.useText && modelData.label && modelData.label !== ""
                        text: modelData.label || ""
                        font.pixelSize: compactRoot.customFont ? Math.max(8, compactRoot.effectiveFontSize - 2) : -1
                        font.family: compactRoot.fontFamily
                        color: compactRoot.labelColor
                        opacity: compactRoot.labelOpacity
                    }
                }
            }
        }
    }
}
