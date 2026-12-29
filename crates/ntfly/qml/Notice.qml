import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly

/// Tells the user something for a moment, with a way to take it back where there is one.
Rectangle {
    id: notice

    readonly property bool undoable: (App.notice?.button ?? "") !== ""

    visible: App.notice !== null
    width: Math.min(words.implicitWidth + (undoable ? action.width + 24 : 36), parent.width - 24)
    height: Math.max(44, words.implicitHeight + 20)
    radius: Math.min(Theme.shape.rb, 22)
    color: Theme.colors.tip.bg
    border.color: Theme.colors.tip.line
    Text {
        id: words
        x: 18
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width - (notice.undoable ? action.width + 24 : 36)
        text: App.notice?.text ?? ""
        color: Theme.colors.tip.text
        font.family: Theme.font
        font.pixelSize: Theme.textSize
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
        Accessible.role: Accessible.AlertMessage
    }
    T.AbstractButton {
        id: action
        visible: notice.undoable
        anchors { right: parent.right; rightMargin: 6 }
        width: label.implicitWidth + 28
        height: parent.height
        hoverEnabled: true
        focusPolicy: Qt.TabFocus
        Accessible.name: label.text
        onClicked: {
            const run = App.notice.run
            App.notice = null
            run()
        }
        contentItem: Text {
            id: label
            text: App.notice?.button ?? ""
            color: Theme.colors.tip.text
            font.family: Theme.font
            font.pixelSize: Theme.textSize
            font.weight: Font.Bold
            font.underline: action.hovered || action.visualFocus
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
        }
    }
}
