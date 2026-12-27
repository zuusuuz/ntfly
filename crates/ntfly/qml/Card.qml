import QtQuick
import io.github.zuusuuz.ntfly

/// The surface of a message or a group of settings.
Item {
    id: card

    property color line: Theme.colors.cardLine
    property color fill: Theme.card.bg
    property int radius: Theme.shape.rc
    /// Corners of the lower and upper half, where they differ.
    property int topRadius: radius
    property int bottomRadius: radius

    // A soft shadow from two faint outlines, which costs nothing to draw.
    Repeater {
        model: Theme.colors.raised ? 2 : 0
        Rectangle {
            required property int index
            x: -1
            y: index
            width: card.width + 2
            height: card.height + 1
            radius: card.radius + 1
            color: Theme.dark ? "#40000000" : "#10000006"
        }
    }

    component Halves: Item {
        id: halves
        property color color
        property int inset
        anchors.fill: parent
        anchors.margins: inset
        visible: color.a > 0
        Rectangle {
            anchors.fill: parent
            anchors.bottomMargin: card.topRadius === card.bottomRadius ? 0 : parent.height / 2 - card.bottomRadius
            radius: Math.max(0, card.topRadius - halves.inset)
            color: halves.color
        }
        Rectangle {
            visible: card.topRadius !== card.bottomRadius
            anchors.fill: parent
            anchors.topMargin: parent.height / 2 - card.topRadius
            radius: Math.max(0, card.bottomRadius - halves.inset)
            color: halves.color
        }
    }
    Halves { color: card.line }
    Halves { color: card.fill; inset: card.line.a > 0 ? 1 : 0 }
}
