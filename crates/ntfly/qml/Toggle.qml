import QtQuick
import io.github.zuusuuz.ntfly
import QtQuick.Templates as T

/// A setting that is on or off, with its explanation.
T.AbstractButton {
    id: toggle

    property string help
    /// Whether it is on. Clicking asks for a change through `flipped`.
    property bool value
    signal flipped(bool value)

    implicitHeight: words.implicitHeight + 24
    hoverEnabled: true
    focusPolicy: Qt.TabFocus
    Accessible.role: Accessible.CheckBox
    Accessible.name: text
    Accessible.checked: value
    onClicked: flipped(!value)

    background: Item {}
    contentItem: Item {
        Column {
            id: words
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - 60
            Text {
                width: parent.width
                text: toggle.text
                color: Theme.card.text
                font.family: Theme.font
                font.pixelSize: Theme.textSize
                wrapMode: Text.Wrap
            }
            Text {
                width: parent.width
                visible: text !== ""
                text: toggle.help
                color: Theme.card.muted
                font.family: Theme.font
                font.pixelSize: Theme.smallSize
                wrapMode: Text.Wrap
            }
        }
        Rectangle {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            width: 44
            height: 26
            radius: 13
            color: toggle.value ? Theme.accent : Theme.card.line
            border.width: toggle.visualFocus ? 2 : 0
            border.color: Theme.card.text
            Rectangle {
                x: toggle.value ? 21 : 3
                y: 3
                width: 20
                height: 20
                radius: 10
                color: toggle.value ? Theme.colors.onAccent : Theme.card.muted
                Behavior on x { NumberAnimation { duration: 90 } }
            }
        }
    }
}
