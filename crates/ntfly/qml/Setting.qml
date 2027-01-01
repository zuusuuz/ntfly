import QtQuick
import io.github.zuusuuz.ntfly

/// A setting's name and explanation, with its control on the right, or below where there is no room.
Item {
    id: setting
    property string name
    property string help
    /// Whether the explanation has tags in it, such as <b>.
    property bool styled: false
    default property alias content: slot.data
    readonly property bool narrow: width < 520

    width: parent.width
    height: narrow ? words.height + 8 + slot.height : Math.max(words.height, slot.height)

    Column {
        id: words
        y: setting.narrow ? 0 : Math.round((parent.height - height) / 2)
        width: setting.narrow ? parent.width : parent.width - slot.width - 24
        Words { width: parent.width; text: setting.name }
        Words {
            visible: text !== ""
            width: parent.width
            text: setting.help
            textFormat: setting.styled ? Text.StyledText : Text.PlainText
            color: Theme.card.muted
            font.pixelSize: Theme.smallSize
        }
    }
    Row {
        id: slot
        x: setting.narrow ? 0 : parent.width - width
        y: setting.narrow ? words.height + 8 : Math.round((parent.height - height) / 2)
        spacing: 8
    }
}
