import QtQuick
import QtQuick.Controls
import org.kde.kirigami as Kirigami
import org.kde.kcmutils as KCM

KCM.SimpleKCM {
    id: page

    property alias cfg_useCustomColors: useCustomCheck.checked
    property alias cfg_iconColor: iconColorField.text
    property alias cfg_labelColor: labelColorField.text
    property alias cfg_fontColor: fontColorField.text
    property alias cfg_enableThresholdColors: thresholdCheck.checked
    property alias cfg_warningColor: warnColorField.text
    property alias cfg_criticalColor: critColorField.text

    property alias cfg_cpuWarningThreshold: cpuWarn.value
    property alias cfg_cpuCriticalThreshold: cpuCrit.value
    property alias cfg_tempWarningThreshold: tempWarn.value
    property alias cfg_tempCriticalThreshold: tempCrit.value
    property alias cfg_ramWarningThreshold: ramWarn.value
    property alias cfg_ramCriticalThreshold: ramCrit.value
    property alias cfg_gpuWarningThreshold: gpuWarn.value
    property alias cfg_gpuCriticalThreshold: gpuCrit.value
    property alias cfg_gpuTempWarningThreshold: gpuTempWarn.value
    property alias cfg_gpuTempCriticalThreshold: gpuTempCrit.value
    property alias cfg_diskWarningThreshold: diskWarn.value
    property alias cfg_diskCriticalThreshold: diskCrit.value
    property alias cfg_batteryLowWarningThreshold: batWarn.value
    property alias cfg_batteryLowCriticalThreshold: batCrit.value

    Kirigami.FormLayout {
        CheckBox {
            id: useCustomCheck
            text: i18n("Override Plasma theme colors")
        }
        TextField {
            id: iconColorField
            Kirigami.FormData.label: i18n("Icon color (hex):")
            enabled: useCustomCheck.checked
            placeholderText: "#eff0f1"
        }
        TextField {
            id: labelColorField
            Kirigami.FormData.label: i18n("Label color (hex):")
            enabled: useCustomCheck.checked
            placeholderText: "#eff0f1"
        }
        TextField {
            id: fontColorField
            Kirigami.FormData.label: i18n("Value color (hex):")
            enabled: useCustomCheck.checked
            placeholderText: "#eff0f1"
        }

        Kirigami.Separator {
            Kirigami.FormData.isSection: true
            Kirigami.FormData.label: i18n("Threshold Colors")
        }

        CheckBox {
            id: thresholdCheck
            text: i18n("Color values by warning/critical thresholds")
        }
        TextField {
            id: warnColorField
            Kirigami.FormData.label: i18n("Warning color:")
            enabled: thresholdCheck.checked
        }
        TextField {
            id: critColorField
            Kirigami.FormData.label: i18n("Critical color:")
            enabled: thresholdCheck.checked
        }

        SpinBox { id: cpuWarn; Kirigami.FormData.label: i18n("CPU warn (%):"); from: 1; to: 100 }
        SpinBox { id: cpuCrit; Kirigami.FormData.label: i18n("CPU crit (%):"); from: 1; to: 100 }
        SpinBox { id: tempWarn; Kirigami.FormData.label: i18n("CPU temp warn (°C):"); from: 20; to: 110 }
        SpinBox { id: tempCrit; Kirigami.FormData.label: i18n("CPU temp crit (°C):"); from: 20; to: 110 }
        SpinBox { id: ramWarn; Kirigami.FormData.label: i18n("RAM warn (%):"); from: 1; to: 100 }
        SpinBox { id: ramCrit; Kirigami.FormData.label: i18n("RAM crit (%):"); from: 1; to: 100 }
        SpinBox { id: gpuWarn; Kirigami.FormData.label: i18n("GPU warn (%):"); from: 1; to: 100 }
        SpinBox { id: gpuCrit; Kirigami.FormData.label: i18n("GPU crit (%):"); from: 1; to: 100 }
        SpinBox { id: gpuTempWarn; Kirigami.FormData.label: i18n("GPU temp warn (°C):"); from: 20; to: 110 }
        SpinBox { id: gpuTempCrit; Kirigami.FormData.label: i18n("GPU temp crit (°C):"); from: 20; to: 110 }
        SpinBox { id: diskWarn; Kirigami.FormData.label: i18n("Disk warn (%):"); from: 1; to: 100 }
        SpinBox { id: diskCrit; Kirigami.FormData.label: i18n("Disk crit (%):"); from: 1; to: 100 }
        SpinBox { id: batWarn; Kirigami.FormData.label: i18n("Battery low warn (%):"); from: 1; to: 100 }
        SpinBox { id: batCrit; Kirigami.FormData.label: i18n("Battery low crit (%):"); from: 1; to: 100 }
    }
}
