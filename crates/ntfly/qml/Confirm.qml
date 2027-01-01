import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly

/// Asks before something that is hard to take back.
T.Popup {
    id: confirm

    property string title
    property string text
    property string yes
    property var run: null
    property bool harmless: false

    function ask(question) {
        title = question.title
        text = question.text
        yes = question.yes
        run = question.run
        harmless = question.harmless === true
        open()
    }

    parent: T.Overlay.overlay
    x: Math.round((parent.width - width) / 2)
    y: Math.round((parent.height - height) / 2)
    width: Math.min(420, parent.width - 48)
    height: column.height + 44
    modal: true
    focus: true
    closePolicy: T.Popup.CloseOnEscape | T.Popup.CloseOnPressOutside
    onOpened: no.forceActiveFocus(Qt.TabFocusReason)

    T.Overlay.modal: Rectangle { color: "#80000000"; radius: App.round }
    background: Card {
        line: Theme.card.line
        radius: Math.min(14, Theme.shape.rc)
        floating: true
    }
    contentItem: Item {
        Accessible.role: Accessible.AlertMessage
        Accessible.name: `${confirm.title} ${confirm.text}`
        Column {
            id: column
            x: 22
            y: 22
            width: parent.width - 44
            spacing: 10
            Text {
                width: parent.width
                text: confirm.title
                color: Theme.card.text
                font.family: Theme.font
                font.pixelSize: 17
                font.weight: Font.DemiBold
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
            }
            Text {
                width: parent.width
                text: confirm.text
                color: Theme.card.muted
                font.family: Theme.font
                font.pixelSize: Theme.textSize
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
            }
            Row {
                anchors.right: parent.right
                topPadding: 8
                spacing: 8
                Btn {
                    id: no
                    text: "Cancel"
                    pad: 18
                    onClicked: confirm.close()
                    Keys.onReturnPressed: clicked()
                }
                Btn {
                    text: confirm.yes
                    pad: 18
                    weight: Font.DemiBold
                    ink: confirm.harmless ? Theme.card.text : Theme.colors.hot
                    onClicked: { confirm.close(); confirm.run() }
                    Keys.onReturnPressed: clicked()
                }
            }
        }
    }
}
