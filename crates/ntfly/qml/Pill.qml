import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly

/// Something that was set for the message: a click changes it, the cross takes it away.
Btn {
    id: pill
    property string what
    property bool used: false
    signal removed()

    visible: used
    selected: true
    implicitHeight: 30
    width: Math.min(implicitWidth + 20, 280)
    rightPadding: 20
    pad: 10
    font.pixelSize: look.smallSize

    T.AbstractButton {
        id: cross
        anchors { right: parent.right; top: parent.top; bottom: parent.bottom }
        width: 28
        hoverEnabled: true
        focusPolicy: Qt.TabFocus
        Accessible.name: `Remove the ${pill.what}`
        Accessible.role: Accessible.Button
        onClicked: pill.removed()
        background: Rectangle {
            anchors.fill: parent
            anchors.margins: 3
            radius: Math.max(0, look.r - 3)
            color: cross.hovered || cross.down ? look.card.line : "transparent"
            border.width: cross.visualFocus ? 2 : 0
            border.color: look.accent
        }
        contentItem: Text {
            text: "×"
            color: pill.ink
            font.family: look.font
            font.pixelSize: look.textSize
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
        }
    }
}
