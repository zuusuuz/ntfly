import QtQuick
import io.github.zuusuuz.ntfly

/// The surface of a message or a group of settings.
Item {
    id: card
    property Look look: Theme

    property color line: look.colors.cardLine
    property color fill: look.card.bg
    property int radius: look.shape.rc
    /// Corners of the lower and upper half, where they differ.
    property int topRadius: radius
    property int bottomRadius: radius
    /// Lies above everything else, like a menu.
    property bool floating: false
    readonly property bool even: topRadius === bottomRadius

    Shadow {
        visible: card.floating || card.look.colors.raised
        kind: card.floating ? "popup" : card.radius < 8 ? "4" : "12"
    }

    // The line belongs to the surface itself, so that both always end at the same pixel.
    Rectangle {
        visible: card.even
        anchors.fill: parent
        radius: card.topRadius
        color: card.fill
        border.width: card.line.a > 0 ? 1 : 0
        border.color: card.line
    }

    component Halves: Item {
        id: halves
        property color color
        property int inset
        anchors.fill: parent
        anchors.margins: inset
        visible: color.a > 0
        Rectangle {
            width: parent.width
            height: Math.round(parent.height / 2) + card.bottomRadius
            radius: Math.max(0, card.topRadius - halves.inset)
            color: halves.color
        }
        Rectangle {
            y: Math.round(parent.height / 2) - card.topRadius
            width: parent.width
            height: parent.height - y
            radius: Math.max(0, card.bottomRadius - halves.inset)
            color: halves.color
        }
    }
    Loader {
        active: !card.even
        anchors.fill: parent
        sourceComponent: Item {
            Halves { color: card.line }
            Halves { color: card.fill; inset: card.line.a > 0 ? 1 : 0 }
        }
    }
}
