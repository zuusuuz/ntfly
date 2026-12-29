import QtQuick
import io.github.zuusuuz.ntfly
import QtQuick.Templates as T

/// A setting that is on or off, with its explanation.
T.AbstractButton {
    id: toggle
    property Look look: Theme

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
                color: look.card.text
                font.family: look.font
                font.pixelSize: look.textSize
                wrapMode: Text.Wrap
            }
            Text {
                width: parent.width
                visible: text !== ""
                text: toggle.help
                color: look.card.muted
                font.family: look.font
                font.pixelSize: look.smallSize
                wrapMode: Text.Wrap
            }
        }
        Rectangle {
            id: track
            // Windows draws an empty track with a small knob, Breeze a thin one, and libadwaita always a white knob.
            readonly property string kind: toggle.look.shape.switches ?? ""
            readonly property int knob: ({ windows: 12, breeze: 18 })[kind] ?? 20
            readonly property int gap: (height - knob) / 2
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            width: ({ windows: 40, breeze: 38 })[kind] ?? 44
            height: ({ windows: 20, breeze: 18 })[kind] ?? 26
            radius: height / 2
            color: toggle.value ? kind === "breeze" ? toggle.look.card.soft : toggle.look.accent
                : kind === "windows" ? "transparent" : kind === "breeze" ? toggle.look.card.field : toggle.look.card.line
            border.width: toggle.visualFocus ? 2 : kind === "windows" && !toggle.value || kind === "breeze" ? 1 : 0
            border.color: toggle.visualFocus ? toggle.look.card.text : kind === "windows" ? toggle.look.card.under
                : toggle.value ? toggle.look.accent : toggle.look.card.line
            Rectangle {
                x: toggle.value ? track.width - width - track.gap : track.gap
                y: track.gap
                width: track.knob
                height: track.knob
                radius: height / 2
                color: track.kind === "adwaita" ? "#ffffff"
                    : track.kind === "breeze" ? toggle.look.card.chip
                    : toggle.value ? toggle.look.colors.onAccent : toggle.look.card.muted
                border.width: track.kind === "breeze" ? 1 : 0
                border.color: toggle.value ? toggle.look.accent : toggle.look.card.under
                Behavior on x { NumberAnimation { duration: 90 } }
            }
        }
    }
}
