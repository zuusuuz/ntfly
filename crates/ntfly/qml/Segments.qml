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
    /// Same width for all. Otherwise each is as wide as its name, and they share what is left over or missing.
    property bool even: true
    signal picked(var value)
    readonly property string arrows: "list"
    /// Ready for the arrow keys.
    function focusPicked() {
        const at = choices.findIndex((c) => c.value === value)
        names.itemAt(Math.max(0, at))?.forceActiveFocus(Qt.TabFocusReason)
    }

    implicitHeight: look.control
    implicitWidth: natural + 2 * gap
    /// As wide as the names need it.
    readonly property real natural: {
        let sum = (names.count - 1) * gap
        for (let i = 0; i < names.count; i++) sum += names.itemAt(i)?.implicitWidth ?? 0
        return sum
    }
    /// Between the choices, and around them.
    readonly property int gap: 3
    // Some themes have fields of about the colour that marks things elsewhere.
    readonly property color field: on.field
    readonly property color soft: Math.abs(Qt.color(on.soft).hslLightness - field.hslLightness) < 0.04 && Qt.color(on.soft).hslSaturation < 0.1
        ? Qt.tint(field, Qt.alpha(on.text, 0.16)) : on.soft
    radius: look.r
    color: on.field
    border.width: look.shape.lines ? 1 : 0
    border.color: on.line
    Accessible.role: Accessible.Grouping

    Row {
        id: row
        anchors.fill: parent
        anchors.margins: segments.gap
        spacing: segments.gap
        Repeater {
            id: names
            model: segments.choices
            T.AbstractButton {
                id: choice
                required property var modelData
                readonly property bool isPicked: segments.value === modelData.value
                readonly property bool current: isPicked
                width: segments.even ? (row.width + row.spacing) / segments.choices.length - row.spacing
                    : Math.max(0, implicitWidth + (row.width - segments.natural) / names.count)
                height: row.height
                // As for the picked one, whose name is bolder, so that picking moves nothing.
                implicitWidth: widest.implicitWidth + 22
                Text { id: widest; visible: false; text: name.text; font.family: look.font; font.pixelSize: look.textSize; font.weight: Font.DemiBold }
                hoverEnabled: true
                focusPolicy: Qt.TabFocus
                Accessible.name: modelData.name
                Accessible.role: Accessible.RadioButton
                Accessible.checked: isPicked
                onClicked: segments.picked(modelData.value)
                background: Rectangle {
                    radius: Math.min(look.r, Math.max(2, look.r - segments.gap))
                    // The one under the mouse must not look like the one that is picked.
                    color: choice.isPicked ? segments.soft : choice.hovered ? Qt.alpha(segments.soft, 0.4) : "transparent"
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
