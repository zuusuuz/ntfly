import QtQuick
import io.github.zuusuuz.ntfly

/// The surface of a message or a group of settings.
Item {
    id: card
    property Look look: Theme

    property color line: look.colors.cardLine
    property int lineWidth: 1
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
        border.width: card.line.a > 0 ? card.lineWidth : 0
        border.color: card.line
    }

    component Halves: Item {
        id: halves
        property color color
        property int inset
        anchors.fill: parent
        anchors.margins: inset
        visible: color.a > 0
        // No higher than their corners, so that neither shows at the other end of a low card.
        readonly property real upper: Math.max(0, Math.min(card.topRadius - inset, height / 2))
        readonly property real lower: Math.max(0, Math.min(card.bottomRadius - inset, height / 2))
        Rectangle {
            width: parent.width
            height: 2 * radius
            radius: halves.upper
            color: halves.color
        }
        Rectangle {
            y: halves.upper
            width: parent.width
            height: Math.max(0, parent.height - y - halves.lower)
            color: halves.color
        }
        Rectangle {
            y: parent.height - height
            width: parent.width
            height: 2 * radius
            radius: halves.lower
            color: halves.color
        }
    }
    Loader {
        active: !card.even
        anchors.fill: parent
        sourceComponent: Item {
            Halves { color: card.line }
            Halves { color: card.fill; inset: card.line.a > 0 ? card.lineWidth : 0 }
        }
    }
}
