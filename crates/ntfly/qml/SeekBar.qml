import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly

/// Shows how far a video or sound is, and goes elsewhere in it.
T.Slider {
    id: seek
    property Look look: Theme
    property color ink: look.accent
    property color groove: look.card.line
    property color ring: look.card.text
    /// Both in milliseconds.
    property real at: 0
    property real length: 0
    signal sought(real to)

    height: 24
    to: Math.max(1, length)
    value: at
    Accessible.name: "Position"
    onMoved: {
        sought(value)
        value = Qt.binding(() => seek.at)
    }
    background: Rectangle {
        y: 10
        width: seek.width
        height: 4
        radius: 2
        color: seek.groove
        Rectangle {
            width: seek.visualPosition * parent.width
            height: 4
            radius: 2
            color: seek.ink
        }
    }
    handle: Rectangle {
        x: seek.visualPosition * (seek.width - width)
        y: 5
        width: 14
        height: 14
        radius: 7
        color: seek.ink
        border.width: seek.visualFocus ? 2 : 0
        border.color: seek.ring
    }
}
