import QtQuick
import QtQuick.Layouts
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.components as PlasmaComponents
import org.kde.kirigami as Kirigami

PlasmaCore.Dialog {
    id: popup
    flags: Qt.Popup | Qt.FramelessWindowHint
    hideOnWindowDeactivate: true
    location: PlasmaCore.Types.Floating

    property var profiles: []
    property string activeProfileId: "default"
    signal profileSelected(string id)

    function open() {
        visible = true;
    }

    function close() {
        visible = false;
    }

    mainItem: ColumnLayout {
        Layout.minimumWidth: Kirigami.Units.gridUnit * 12
        spacing: 2

        PlasmaComponents.Label {
            text: i18n("Switch Momo Profile")
            font.bold: true
            Layout.margins: Kirigami.Units.smallSpacing
        }

        Kirigami.Separator {
            Layout.fillWidth: true
        }

        Repeater {
            model: popup.profiles || []
            delegate: PlasmaComponents.ItemDelegate {
                required property var modelData
                Layout.fillWidth: true
                text: modelData.name || modelData.id
                highlighted: modelData.id === popup.activeProfileId
                onClicked: {
                    popup.profileSelected(modelData.id);
                    popup.close();
                }
            }
        }
    }
}
