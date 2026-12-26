import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kcmutils as KCM

KCM.SimpleKCM {
    id: page

    property string cfg_metricOrder: "cpu,ram,swap,temp,gpu,bat,net,disk,fan,uptime"

    property var names: ({
        cpu: "CPU",
        ram: "RAM",
        swap: "Swap",
        temp: "System Temperature",
        gpu: "GPU",
        bat: "Battery",
        net: "Network",
        disk: "Disk",
        fan: "Fan",
        uptime: "Uptime"
    })

    function orderList() {
        var raw = (cfg_metricOrder || "cpu,ram,swap,temp,gpu,bat,net,disk,fan,uptime").split(",");
        var out = [];
        for (var i = 0; i < raw.length; i++) {
            var k = raw[i].trim();
            if (k && out.indexOf(k) < 0) out.push(k);
        }
        return out;
    }

    function moveItem(index, delta) {
        var list = orderList();
        var target = index + delta;
        if (target < 0 || target >= list.length) return;
        var tmp = list[index];
        list[index] = list[target];
        list[target] = tmp;
        cfg_metricOrder = list.join(",");
    }

    ColumnLayout {
        spacing: Kirigami.Units.smallSpacing

        Label {
            text: i18n("Reorder metric categories in the panel and popup:")
            opacity: 0.75
            wrapMode: Text.Wrap
            Layout.fillWidth: true
        }

        ListView {
            Layout.fillWidth: true
            Layout.preferredHeight: 380
            clip: true
            model: page.orderList()

            delegate: ItemDelegate {
                required property string modelData
                required property int index
                width: ListView.view.width

                contentItem: RowLayout {
                    spacing: Kirigami.Units.smallSpacing

                    Label {
                        text: (index + 1) + ". " + (page.names[modelData] || modelData)
                        Layout.fillWidth: true
                    }

                    ToolButton {
                        icon.name: "go-up"
                        enabled: index > 0
                        onClicked: page.moveItem(index, -1)
                    }

                    ToolButton {
                        icon.name: "go-down"
                        enabled: index < page.orderList().length - 1
                        onClicked: page.moveItem(index, 1)
                    }
                }
            }
        }
    }
}
