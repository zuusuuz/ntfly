import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly

/// Saved replies: messages that the user sends often. A click sends one to the open topic.
Flyout {
    id: saved

    /// What is in the reply bar: { title, message, tags, priority }, or null if it is empty.
    property var written: null
    readonly property var list: App.prefs.saved ?? []
    /// The user wants to change it before sending.
    signal edited(var message)

    onOpenedChanged: if (opened) Qt.callLater(() => (rows.itemAtIndex(0) ?? (save.enabled ? save : saved)).forceActiveFocus(Qt.TabFocusReason))

    function send(message) {
        const at = App.current
        close()
        App.ask({
            do: "publish", server: at.server, topic: at.topic, title: message.title, message: message.message,
            tags: message.tags, priority: message.priority === 3 ? 0 : message.priority
        }, (ok, why) => {
            if (!ok) return App.say(`The message was not sent: ${why}`)
            App.jumpToNewest()
        })
    }
    function remove(index) {
        const before = list
        App.setPref("saved", list.filter((m, i) => i !== index))
        App.say("Saved reply removed", "Undo", () => App.setPref("saved", before))
    }

    Text {
        width: parent.width
        text: saved.list.length > 0 ? `Click a saved reply to send it to ${App.currentLabel}.`
            : "Keep replies here that you send often, and send them again with one click. Write one in the box below, then save it."
        color: look.card.muted
        font.family: look.font
        font.pixelSize: look.smallSize
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
    }
    ListView {
        id: rows
        readonly property string arrows: "list"
        keyNavigationEnabled: false
        visible: count > 0
        width: parent.width
        height: Math.min(contentHeight, 260)
        clip: true
        spacing: 4
        boundsBehavior: Flickable.StopAtBounds
        T.ScrollBar.vertical: ScrollBar { look: saved.look; on: look.card }
        model: saved.list
        delegate: T.AbstractButton {
            id: row
            required property var modelData
            required property int index
            readonly property string body: modelData.message.replace(/\s+/g, " ")
            width: rows.width
            height: 40
            hoverEnabled: true
            focusPolicy: Qt.TabFocus
            Accessible.name: `Send “${modelData.title || body}”`
            onClicked: saved.send(modelData)
            background: Rectangle {
                radius: saved.look.r
                color: row.hovered ? saved.look.card.soft : saved.look.card.chip
                border.width: row.visualFocus ? 2 : 1
                border.color: row.visualFocus ? saved.look.accent : saved.look.colors.chipLine
            }
            contentItem: Text {
                leftPadding: 12
                rightPadding: 72
                verticalAlignment: Text.AlignVCenter
                text: [row.modelData.title, row.body].filter((t) => t !== "").join(": ")
                color: saved.look.card.text
                font.family: saved.look.font
                font.pixelSize: saved.look.textSize
                elide: Text.ElideRight
                maximumLineCount: 1
                textFormat: Text.PlainText
            }
            Row {
                anchors { right: parent.right; rightMargin: 6; verticalCenter: parent.verticalCenter }
                Btn {
                    look: saved.look
                    implicitHeight: 28
                    plain: true
                    stroke: 1.5
                    ink: look.card.muted
                    path: "M3 15l.8-3.500L12 3.300l2.700 2.700-8.200 8.200zM10.500 4.800l2.700 2.700"
                    Accessible.name: "Change before sending"
                    onClicked: {
                        const message = row.modelData
                        saved.close()
                        saved.edited(message)
                    }
                }
                Btn {
                    look: saved.look
                    implicitHeight: 28
                    plain: true
                    stroke: 1.5
                    ink: look.card.muted
                    path: "M5 5l8 8M13 5l-8 8"
                    Accessible.name: "Remove"
                    onClicked: saved.remove(row.index)
                }
            }
        }
    }
    Btn {
        id: save
        look: saved.look
        text: "Save what is in the box"
        enabled: saved.written !== null && !saved.list.some((m) => JSON.stringify(m) === JSON.stringify(saved.written))
        onClicked: App.setPref("saved", [...saved.list, saved.written])
    }
}
