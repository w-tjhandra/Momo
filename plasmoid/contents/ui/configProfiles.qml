import QtQuick
import QtQuick.Controls
import org.kde.kirigami as Kirigami
import org.kde.kcmutils as KCM

KCM.SimpleKCM {
    id: page

    property string cfg_activeProfileId: "default"
    property alias cfg_configuredShortcut: shortcutField.text

    Kirigami.FormLayout {
        ComboBox {
            id: activeProfileCombo
            Kirigami.FormData.label: i18n("Active profile:")
            textRole: "label"
            valueRole: "value"
            model: [
                { label: "Default", value: "default" },
                { label: "Minimal", value: "minimal" },
                { label: "Gaming", value: "gaming" },
                { label: "Battery Saver", value: "battery" }
            ]
            currentIndex: Math.max(0, indexOfValue(page.cfg_activeProfileId))
            onActivated: page.cfg_activeProfileId = currentValue
        }

        TextField {
            id: shortcutField
            Kirigami.FormData.label: i18n("Quick switcher shortcut:")
            placeholderText: "Meta+Shift+V"
        }

        Label {
            text: i18n("Profiles are stored at ~/.config/momo/profiles.json and can be switched quickly from the popup footer or global shortcut.")
            opacity: 0.72
            wrapMode: Text.Wrap
        }
    }
}
