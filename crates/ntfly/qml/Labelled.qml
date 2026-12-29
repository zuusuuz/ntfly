import QtQuick
import io.github.zuusuuz.ntfly

/// A setting's name above its control, and an explanation below it.
Column {
    id: labelled
    property Look look: Theme

    property string name
    property string help
    default property alias content: slot.data

    spacing: 6
    Text {
        text: labelled.name
        color: look.card.text
        font.family: look.font
        font.pixelSize: look.textSize
    }
    Item {
        id: slot
        width: parent.width
        height: childrenRect.height
    }
    Text {
        width: parent.width
        visible: text !== ""
        text: labelled.help
        color: look.card.muted
        font.family: look.font
        font.pixelSize: look.smallSize
        wrapMode: Text.Wrap
    }
}
