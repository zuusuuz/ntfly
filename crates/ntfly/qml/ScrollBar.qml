import QtQuick
import io.github.zuusuuz.ntfly
import QtQuick.Templates as T

T.ScrollBar {
    id: bar
    property Look look: Theme
    property var on: look.page

    implicitWidth: 10
    implicitHeight: 10
    padding: 2
    policy: size < 1 ? T.ScrollBar.AlwaysOn : T.ScrollBar.AlwaysOff
    visible: policy === T.ScrollBar.AlwaysOn
    minimumSize: 0.06
    contentItem: Rectangle {
        implicitWidth: 6
        implicitHeight: 6
        radius: 3
        color: bar.pressed || bar.hovered ? bar.on.muted : bar.on.line
    }
}
