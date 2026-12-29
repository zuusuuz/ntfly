import QtQuick
import io.github.zuusuuz.ntfly
import QtQuick.Templates as T

/// A row of choices, of which one is picked.
Rectangle {
    id: segments
    property Look look: Theme

    /// [{ value, name }, ...]
    property var choices: []
    property var value
    property var on: look.card
    /// Same width for all, instead of as wide as their names.
    property bool even: true
    signal picked(var value)

    implicitHeight: look.control
    implicitWidth: row.implicitWidth
    radius: look.r
    color: on.field
    border.color: on.line
    Accessible.role: Accessible.Grouping

    Row {
        id: row
        anchors.fill: parent
        anchors.margins: 1
        Repeater {
            model: segments.choices
            T.AbstractButton {
                id: choice
                required property var modelData
                readonly property bool isPicked: segments.value === modelData.value
                width: segments.even ? row.width / segments.choices.length : implicitWidth
                height: row.height
                implicitWidth: name.implicitWidth + 22
                hoverEnabled: true
                focusPolicy: Qt.TabFocus
                Accessible.name: modelData.name
                Accessible.role: Accessible.RadioButton
                Accessible.checked: isPicked
                onClicked: segments.picked(modelData.value)
                background: Rectangle {
                    radius: Math.max(0, look.r - 1)
                    color: choice.isPicked || choice.hovered ? segments.on.soft : "transparent"
                    border.width: choice.visualFocus ? 2 : 0
                    border.color: look.accent
                }
                contentItem: Text {
                    id: name
                    text: choice.modelData.name
                    color: segments.on.text
                    font.family: look.font
                    font.pixelSize: look.textSize
                    font.weight: choice.isPicked ? Font.DemiBold : Font.Normal
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                    elide: Text.ElideRight
                }
            }
        }
    }
}
