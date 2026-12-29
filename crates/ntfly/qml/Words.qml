import QtQuick
import io.github.zuusuuz.ntfly

/// Plain text on a card.
Text {
    color: Theme.card.text
    font.family: Theme.font
    font.pixelSize: Theme.textSize
    wrapMode: Text.Wrap
    textFormat: Text.PlainText
}
