import QtQuick
import io.github.zuusuuz.ntfly
import QtQuick.Templates as T

/// A button with a text, an icon or both.
T.AbstractButton {
    id: control

    /// The part of the window that it is on: Theme.page, side, head or card.
    property var on: Theme.card
    property string path
    property real stroke: 1.8
    /// A button without a surface of its own until the mouse is over it.
    property bool plain: false
    property bool primary: false
    property bool selected: false
    property color ink: primary ? Theme.colors.onAccent : on.text
    property color line: plain ? "transparent" : on === Theme.head && Theme.shape.outline ? on.line : Theme.colors.chipLine
    property int pad: 14
    readonly property real textWidth: label.implicitWidth
    /// Icons after the text, and more text after them. Emoji need a font of their own.
    property string emoji
    property string tail
    /// What an icon button does, shown while the mouse rests on it.
    property string tip

    implicitHeight: Theme.control
    implicitWidth: path !== "" ? implicitHeight : (emoji !== "" ? parts.implicitWidth : label.implicitWidth) + 2 * pad
    hoverEnabled: true
    focusPolicy: Qt.TabFocus
    opacity: enabled ? 1 : 0.5
    font.family: Theme.font
    font.pixelSize: Theme.textSize
    Accessible.name: tip !== "" ? tip : text
    Accessible.role: Accessible.Button

    background: Rectangle {
        radius: Theme.r
        color: control.primary ? Theme.accent
            : control.selected || control.hovered || control.down ? control.on.soft
            : control.plain ? "transparent" : control.on.chip
        opacity: control.primary && (control.hovered || control.down) ? 0.88 : 1
        border.width: control.visualFocus ? 2 : 1
        border.color: control.visualFocus ? Theme.accent : control.primary ? "transparent" : control.line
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
                    font.family: index === 1 ? "Noto Color Emoji" : control.font.family
                    font.pixelSize: control.font.pixelSize
                    textFormat: Text.PlainText
                }
            }
        }
    }

    Rectangle {
        visible: control.hovered && control.tip !== "" && tipDelay.done
        z: 10
        x: Math.round((parent.width - width) / 2)
        y: control.on === Theme.head ? parent.height + 6 : -height - 6
        width: tipLabel.implicitWidth + 16
        height: tipLabel.implicitHeight + 8
        radius: Math.min(Theme.r, 6)
        color: Theme.page.text
        Text {
            id: tipLabel
            anchors.centerIn: parent
            text: control.tip
            color: Theme.page.bg
            font.family: Theme.font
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
    onHoveredChanged: if (!hovered) tipDelay.done = false
}
