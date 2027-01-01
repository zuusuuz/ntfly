import QtQuick
import io.github.zuusuuz.ntfly
import QtQuick.Templates as T
import QtQuick.Window

/// A button with a text, an icon or both.
T.AbstractButton {
    id: control
    property Look look: Theme

    /// The part of the window that it is on: look.page, side, head or card.
    property var on: look.card
    property string path
    property real stroke: 1.8
    /// A button without a surface of its own until the mouse is over it.
    property bool plain: false
    property bool primary: false
    property bool selected: false
    /// Where the focus begins among several, see keys.h.
    readonly property bool current: selected
    /// It destroys a lot.
    property bool danger: false
    property color ink: danger ? "#ffffff" : primary ? look.colors.onAccent : on.text
    property color line: plain ? "transparent" : on === look.head && look.shape.outline ? on.line : look.colors.chipLine
    property int weight: Font.Normal
    property int pad: 14
    readonly property real textWidth: label.implicitWidth
    /// Icons after the text, and more text after them. Emoji need a font of their own.
    property string emoji
    property string tail
    /// What an icon button does, shown while the mouse rests on it.
    property string tip
    /// The address that it opens, shown at the edge of the window.
    property string link
    /// The text that it copies, shown there too.
    property string copies
    readonly property bool pointed: (link !== "" || copies !== "") && enabled && (hovered || visualFocus)
    onPointedChanged: App.pointAt(control, pointed ? link : "", pointed ? copies : "")

    implicitHeight: look.control
    implicitWidth: path !== "" ? implicitHeight : (emoji !== "" ? parts.implicitWidth : label.implicitWidth) + 2 * pad
    hoverEnabled: true
    focusPolicy: Qt.TabFocus
    opacity: enabled ? 1 : 0.5
    font.family: look.font
    font.pixelSize: look.textSize
    font.weight: weight
    Accessible.name: tip !== "" ? tip : text
    Accessible.role: Accessible.Button

    background: Rectangle {
        radius: look.r
        color: control.danger ? control.hovered || control.down ? "#a82a38" : "#861d29"
            : control.primary ? look.accent
            : control.selected || control.hovered || control.down ? control.on.soft
            : control.plain ? "transparent" : control.on.chip
        opacity: control.primary && (control.hovered || control.down) ? 0.88 : 1
        border.width: control.visualFocus ? 2 : look.shape.lines || control.selected ? 1 : 0
        border.color: control.visualFocus ? look.accent : control.primary || control.danger ? "transparent" : control.line
    }
    contentItem: Item {
        Icon {
            visible: control.path !== ""
            anchors.centerIn: parent
            path: control.path
            stroke: control.stroke
            color: control.ink
        }
        Text {
            id: label
            anchors.fill: parent
            text: control.text
            visible: control.emoji === ""
            color: control.ink
            font: control.font
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
            textFormat: Text.PlainText
        }
        Row {
            id: parts
            visible: control.emoji !== ""
            anchors.centerIn: parent
            spacing: 6
            Repeater {
                model: [control.text, control.emoji, control.tail]
                Text {
                    required property string modelData
                    required property int index
                    visible: text !== ""
                    anchors.verticalCenter: parent.verticalCenter
                    text: modelData
                    color: control.ink
                    font.family: index === 1 ? control.look.emojiFont : control.font.family
                    font.pixelSize: control.font.pixelSize
                    textFormat: Text.PlainText
                }
            }
        }
    }

    Rectangle {
        id: hint
        visible: control.hovered && control.tip !== "" && tipDelay.done && !control.used
        z: 10
        // Where the button is, once the hint shows.
        readonly property point at: visible ? control.mapToItem(null, 0, 0) : Qt.point(0, 0)
        // Inside the window, and never under its header.
        x: Math.max(8 - at.x, Math.min(Math.round((parent.width - width) / 2), control.Window.width - 8 - width - at.x))
        y: at.y < 64 + height + 10 ? parent.height + 6 : -height - 6
        width: tipLabel.implicitWidth + 16
        height: tipLabel.implicitHeight + 8
        radius: Math.min(look.r, 6)
        color: look.colors.tip.bg
        border.color: look.colors.tip.line
        Text {
            id: tipLabel
            anchors.centerIn: parent
            text: control.tip
            color: look.colors.tip.text
            font.family: look.font
            font.pixelSize: 12
        }
    }
    Timer {
        id: tipDelay
        property bool done: false
        interval: 600
        running: control.hovered
        onTriggered: done = true
    }
    onHoveredChanged: if (!hovered) tipDelay.done = used = false
    // Whoever clicks it knows what it does, and wants to see what happens beside it.
    property bool used: false
    onPressed: used = true
}
