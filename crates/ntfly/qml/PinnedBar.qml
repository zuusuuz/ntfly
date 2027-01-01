import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly

/// The pinned messages of a topic, above the others. Each is a line that opens with a click.
Item {
    id: bar
    property Look look: Theme
    property int side: 24
    /// How high it may become.
    property int most: 300
    readonly property int count: App.pinned.count
    /// The key of the message that is open.
    property string open

    implicitHeight: Math.min(most, column.height + 24)

    Flickable {
        id: flick
        anchors { fill: parent; topMargin: 12 }
        contentHeight: column.height + 4
        clip: true
        interactive: contentHeight > height
        boundsBehavior: Flickable.StopAtBounds
        T.ScrollBar.vertical: ScrollBar { look: bar.look }

        Column {
            id: column
            readonly property string arrows: "list"
            x: Math.round((parent.width - width) / 2)
            width: Math.min(820, bar.width - 2 * bar.side)
            spacing: 6

            Repeater {
                model: App.pinned
                Column {
                    id: entry
                    required property string key
                    required property string json
                    readonly property var message: JSON.parse(json)
                    readonly property bool opened: bar.open === key
                    width: column.width
                    spacing: 6

                    T.AbstractButton {
                        id: line
                        width: parent.width
                        height: 36
                        hoverEnabled: true
                        focusPolicy: Qt.TabFocus
                        Accessible.name: `Pinned: ${entry.message.brief}`
                        onClicked: bar.open = entry.opened ? "" : entry.key
                        background: Card {
                            look: bar.look
                            line: line.visualFocus ? look.accent : look.colors.cardLine
                            fill: line.hovered || entry.opened ? look.card.soft : look.card.bg
                            radius: Math.min(18, look.shape.rc)
                        }
                        contentItem: Item {
                            Icon {
                                x: 14
                                anchors.verticalCenter: parent.verticalCenter
                                size: 15
                                stroke: 1.5
                                color: bar.look.accent
                                path: "M6.500 2.500h5l-.7 5 2.700 2.500h-9L7.200 7.500zM9 10v5.500"
                            }
                            Text {
                                x: 38
                                anchors.verticalCenter: parent.verticalCenter
                                width: when.x - x - 12
                                text: entry.message.brief
                                color: bar.look.card.text
                                font.family: bar.look.font
                                font.pixelSize: bar.look.textSize
                                elide: Text.ElideRight
                                maximumLineCount: 1
                                textFormat: Text.PlainText
                            }
                            Text {
                                id: when
                                anchors { right: parent.right; rightMargin: 38; verticalCenter: parent.verticalCenter }
                                text: App.timeText(entry.message.time)
                                color: bar.look.card.muted
                                font.family: bar.look.font
                                font.pixelSize: bar.look.smallSize
                                textFormat: Text.PlainText
                            }
                        }
                        Btn {
                            look: bar.look
                            anchors { right: parent.right; rightMargin: 6; verticalCenter: parent.verticalCenter }
                            implicitHeight: 26
                            plain: true
                            path: "M5 5l8 8M13 5l-8 8"
                            stroke: 1.5
                            ink: look.card.muted
                            Accessible.name: "Unpin"
                            onClicked: {
                                const message = entry.message
                                App.pin(message, false)
                                App.say("Unpinned", "Undo", () => App.pin(message, true))
                            }
                        }
                    }
                    Loader {
                        id: whole
                        active: entry.opened
                        visible: active
                        width: parent.width
                        readonly property var shown: entry.message
                        sourceComponent: MessageCard {
                            look: bar.look
                            message: whole.shown
                            first: true
                            last: true
                        }
                    }
                }
            }
        }
    }
    Rectangle {
        anchors.bottom: parent.bottom
        width: parent.width
        height: 1
        color: bar.look.page.line
    }
}
