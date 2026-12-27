import QtQuick
import io.github.zuusuuz.ntfly

/// A setting's name above its control, and an explanation below it.
Column {
    id: labelled

    property string name
    property string help
    default property alias content: slot.data

    spacing: 6
    Text {
        text: labelled.name
        color: Theme.card.text
        font.family: Theme.font
        font.pixelSize: Theme.textSize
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
        color: Theme.card.muted
        font.family: Theme.font
        font.pixelSize: Theme.smallSize
        wrapMode: Text.Wrap
    }
}
