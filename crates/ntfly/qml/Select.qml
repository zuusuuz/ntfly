import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly

/// One choice out of several, behind a button that shows the current one.
T.ComboBox {
    id: select
    property Look look: Theme

    /// [{ value, name, detail }, ...]. The detail is a quiet word after the name.
    property var choices: []
    property var value
    signal picked(var value)

    readonly property var choice: choices.find((c) => c.value === value) ?? null

    implicitHeight: look.control
    implicitWidth: 240
    hoverEnabled: true
    // The arrow keys and Escape work after a click as well.
    focusPolicy: Qt.StrongFocus
    model: choices
    textRole: "name"
    currentIndex: choices.indexOf(choice)
    onActivated: (index) => {
        const wanted = choices[index].value
        // The value itself changes once the setting has.
        currentIndex = Qt.binding(() => choices.indexOf(choice))
        picked(wanted)
    }
    Accessible.name: choice?.name ?? ""

    component Line: Item {
        id: line
        property var of
        Text {
            id: name
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, parent.width)
            text: line.of?.name ?? ""
            color: select.look.card.text
            font.family: select.look.font
            font.pixelSize: select.look.textSize
            elide: Text.ElideRight
            textFormat: Text.PlainText
        }
        Text {
            anchors.verticalCenter: parent.verticalCenter
            x: name.width + 8
            width: Math.max(0, parent.width - x)
            text: line.of?.detail ?? ""
            color: select.look.card.muted
            font.family: select.look.font
            font.pixelSize: select.look.textSize
            elide: Text.ElideRight
            textFormat: Text.PlainText
        }
    }

    background: Rectangle {
        radius: select.look.r
        color: select.hovered || select.down ? select.look.card.soft : select.look.card.chip
        border.width: select.visualFocus ? 2 : 1
        border.color: select.visualFocus ? select.look.accent : select.look.colors.chipLine
    }
    leftPadding: 12
    rightPadding: 34
    contentItem: Line { of: select.choice }
    indicator: Icon {
        x: select.width - width - 10
        y: (select.height - height) / 2
        size: 14
        color: select.look.card.muted
        path: "M4 7l5 5 5-5"
    }
    delegate: T.ItemDelegate {
        id: option
        required property var modelData
        required property int index
        width: ListView.view?.width ?? 0
        height: 36
        hoverEnabled: true
        highlighted: select.highlightedIndex === index
        Accessible.name: modelData.name
        background: Rectangle {
            radius: Math.min(select.look.r, Math.max(2, select.look.r - 2))
            color: option.highlighted || option.hovered ? select.look.card.soft : "transparent"
        }
        leftPadding: 10
        rightPadding: 30
        contentItem: Line { of: option.modelData }
        Icon {
            visible: option.modelData.value === select.value
            x: option.width - width - 10
            anchors.verticalCenter: parent.verticalCenter
            size: 14
            color: select.look.accent
            path: "M3 9.500l4 4 8-9"
        }
    }
    popup: T.Popup {
        // Wider than the button by what the tick takes, so that no text is cut off.
        x: select.width - width
        y: select.height + 4
        width: select.width + 20
        height: Math.min(320, list.contentHeight + 12)
        margins: 8
        padding: 6
        contentItem: ListView {
            id: list
            clip: true
            model: select.popup.visible ? select.delegateModel : null
            currentIndex: select.highlightedIndex
            boundsBehavior: Flickable.StopAtBounds
            T.ScrollBar.vertical: ScrollBar { look: select.look; on: select.look.card }
        }
        background: Card {
            look: select.look
            radius: Math.min(12, select.look.shape.rc)
            line: select.look.card.line
            floating: true
        }
    }
}
