import QtQuick
import QtQuick.Controls
import org.kde.kirigami as Kirigami
import org.kde.kcmutils as KCM

KCM.SimpleKCM {
    id: page

    property alias cfg_cpuIcon: cpuIcon.text
    property alias cfg_ramIcon: ramIcon.text
    property alias cfg_swapIcon: swapIcon.text
    property alias cfg_tempIcon: tempIcon.text
    property alias cfg_gpuIcon: gpuIcon.text
    property alias cfg_batIcon: batIcon.text
    property alias cfg_netIcon: netIcon.text
    property alias cfg_diskIcon: diskIcon.text
    property alias cfg_fanIcon: fanIcon.text
    property alias cfg_uptimeIcon: uptimeIcon.text

    property alias cfg_cpuLabel: cpuLabel.text
    property alias cfg_ramLabel: ramLabel.text
    property alias cfg_swapLabel: swapLabel.text
    property alias cfg_tempLabel: tempLabel.text
    property alias cfg_gpuLabel: gpuLabel.text
    property alias cfg_batLabel: batLabel.text
    property alias cfg_netLabel: netLabel.text
    property alias cfg_diskLabel: diskLabel.text
    property alias cfg_fanLabel: fanLabel.text
    property alias cfg_uptimeLabel: uptimeLabel.text

    Kirigami.FormLayout {
        Kirigami.Separator { Kirigami.FormData.isSection: true; Kirigami.FormData.label: i18n("Labels") }
        TextField { id: cpuLabel; Kirigami.FormData.label: "CPU:" }
        TextField { id: ramLabel; Kirigami.FormData.label: "RAM:" }
        TextField { id: swapLabel; Kirigami.FormData.label: "Swap:" }
        TextField { id: tempLabel; Kirigami.FormData.label: "Temp:" }
        TextField { id: gpuLabel; Kirigami.FormData.label: "GPU:" }
        TextField { id: batLabel; Kirigami.FormData.label: "Battery:" }
        TextField { id: netLabel; Kirigami.FormData.label: "Network:" }
        TextField { id: diskLabel; Kirigami.FormData.label: "Disk:" }
        TextField { id: fanLabel; Kirigami.FormData.label: "Fan:" }
        TextField { id: uptimeLabel; Kirigami.FormData.label: "Uptime:" }

        Kirigami.Separator { Kirigami.FormData.isSection: true; Kirigami.FormData.label: i18n("Icons (bundled symbolic or theme icon name)") }
        TextField { id: cpuIcon; Kirigami.FormData.label: "CPU icon:" }
        TextField { id: ramIcon; Kirigami.FormData.label: "RAM icon:" }
        TextField { id: swapIcon; Kirigami.FormData.label: "Swap icon:" }
        TextField { id: tempIcon; Kirigami.FormData.label: "Temp icon:" }
        TextField { id: gpuIcon; Kirigami.FormData.label: "GPU icon:" }
        TextField { id: batIcon; Kirigami.FormData.label: "Battery icon:" }
        TextField { id: netIcon; Kirigami.FormData.label: "Network icon:" }
        TextField { id: diskIcon; Kirigami.FormData.label: "Disk icon:" }
        TextField { id: fanIcon; Kirigami.FormData.label: "Fan icon:" }
        TextField { id: uptimeIcon; Kirigami.FormData.label: "Uptime icon:" }
    }
}
