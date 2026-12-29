import QtQuick
import io.github.zuusuuz.ntfly

/// A group of settings with its name above.
Column {
    id: section
    property string name
    default property alias content: inner.data
    width: parent.width
    spacing: 12
    Text {
        text: section.name
        color: Theme.page.text
        font.family: Theme.font
        font.pixelSize: 17
        font.weight: Font.DemiBold
        Accessible.role: Accessible.Heading
    }
    Card {
        width: parent.width
        height: inner.height + 36
        Column {
            id: inner
            x: 18
            y: 18
            width: parent.width - 36
            spacing: 20
        }
    }
}
