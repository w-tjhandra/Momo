import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kcmutils as KCM

KCM.SimpleKCM {
    id: page

    property string cfg_displayMode: "icons"
    property string cfg_layoutType: "horizontal"
    property alias cfg_iconSize: iconSizeSpin.value
    property alias cfg_mergeFamilyMetrics: mergeCheck.checked
    property alias cfg_showSeparators: sepCheck.checked
    property string cfg_backgroundType: "default"
    property alias cfg_panelPadding: padSpin.value
    property alias cfg_fontFamily: fontField.text
    property alias cfg_fontSize: fontSizeSpin.value
    property alias cfg_fontBold: fontBoldCheck.checked
    property alias cfg_updateInterval: intervalSpin.value
    property string cfg_memoryUnit: "gib"
    property alias cfg_allowWakeSuspendedGpu: wakeGpuCheck.checked

    Kirigami.FormLayout {
        ComboBox {
            id: displayModeCombo
            Kirigami.FormData.label: i18n("Display mode:")
            textRole: "label"
            valueRole: "value"
            model: [
                { label: i18n("Icons only"), value: "icons" },
                { label: i18n("Text labels only"), value: "text" },
                { label: i18n("Icons + text"), value: "both" }
            ]
            currentIndex: Math.max(0, indexOfValue(page.cfg_displayMode))
            onActivated: page.cfg_displayMode = currentValue
        }

        ComboBox {
            id: layoutTypeCombo
            Kirigami.FormData.label: i18n("Panel layout:")
            textRole: "label"
            valueRole: "value"
            model: [
                { label: i18n("Horizontal"), value: "horizontal" },
                { label: i18n("Vertical"), value: "vertical" }
            ]
            currentIndex: Math.max(0, indexOfValue(page.cfg_layoutType))
            onActivated: page.cfg_layoutType = currentValue
        }

        ComboBox {
            id: bgCombo
            Kirigami.FormData.label: i18n("Desktop background:")
            textRole: "label"
            valueRole: "value"
            model: [
                { label: i18n("Default"), value: "default" },
                { label: i18n("Translucent"), value: "translucent" },
                { label: i18n("Shadow only"), value: "shadow" },
                { label: i18n("Transparent"), value: "transparent" }
            ]
            currentIndex: Math.max(0, indexOfValue(page.cfg_backgroundType))
            onActivated: page.cfg_backgroundType = currentValue
        }

        SpinBox {
            id: iconSizeSpin
            Kirigami.FormData.label: i18n("Icon size (px):")
            from: 8
            to: 32
        }

        SpinBox {
            id: padSpin
            Kirigami.FormData.label: i18n("Panel padding (px):")
            from: 0
            to: 24
        }

        CheckBox {
            id: mergeCheck
            text: i18n("Merge family metrics (e.g. CPU: 24% · 3.2GHz · 55°C)")
        }

        CheckBox {
            id: sepCheck
            text: i18n("Show vertical separators between groups")
        }

        Kirigami.Separator {
            Kirigami.FormData.isSection: true
            Kirigami.FormData.label: i18n("Typography")
        }

        TextField {
            id: fontField
            Kirigami.FormData.label: i18n("Font family:")
            placeholderText: "monospace"
        }

        SpinBox {
            id: fontSizeSpin
            Kirigami.FormData.label: i18n("Font size (0 = auto):")
            from: 0
            to: 32
        }

        CheckBox {
            id: fontBoldCheck
            text: i18n("Bold values")
        }

        Kirigami.Separator {
            Kirigami.FormData.isSection: true
            Kirigami.FormData.label: i18n("Engine & Units")
        }

        SpinBox {
            id: intervalSpin
            Kirigami.FormData.label: i18n("Update interval (ms):")
            from: 500
            to: 10000
            stepSize: 250
        }

        ComboBox {
            id: memUnitCombo
            Kirigami.FormData.label: i18n("Memory unit:")
            textRole: "label"
            valueRole: "value"
            model: [
                { label: "GiB (1024)", value: "gib" },
                { label: "GB (1000)", value: "gb" }
            ]
            currentIndex: Math.max(0, indexOfValue(page.cfg_memoryUnit))
            onActivated: page.cfg_memoryUnit = currentValue
        }

        CheckBox {
            id: wakeGpuCheck
            text: i18n("Allow waking runtime-suspended NVIDIA dGPU (uses more battery)")
        }
    }
}
