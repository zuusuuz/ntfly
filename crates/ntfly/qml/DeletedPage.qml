import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly

/// What was deleted here, topic by topic, until it is removed for good.
Item {
    id: page
    readonly property int side: width < 600 ? 12 : 24

    ListView {
        id: list
        readonly property string arrows: "list"
        keyNavigationEnabled: false
        anchors.fill: parent
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        model: App.deleted
        spacing: Theme.shape.gap
        cacheBuffer: 400
        T.ScrollBar.vertical: ScrollBar {}
        header: Item { height: 8 }
        footer: Item { height: 24 }

        section.property: "place"
        section.delegate: Item {
            id: heading
            required property string section
            readonly property var place: section.split(" ")
            width: list.width
            height: 56
            Item {
                x: Math.round((parent.width - width) / 2)
                width: Math.min(820, parent.width - 2 * page.side)
                height: parent.height
                Text {
                    anchors { left: parent.left; right: buttons.left; rightMargin: 12; verticalCenter: parent.verticalCenter }
                    text: App.labelOf(heading.place[0], heading.place[1])
                        + (App.servers.length > 1 ? `  ·  ${heading.place[0].replace(/^https?:\/\//, "")}` : "")
                    color: Theme.page.text
                    font.family: Theme.font
                    font.pixelSize: 16
                    font.weight: Font.DemiBold
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                    Accessible.role: Accessible.Heading
                }
                Row {
                    id: buttons
                    anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                    spacing: 4
                    Btn {
                        on: Theme.page
                        plain: true
                        text: "Restore all"
                        onClicked: App.restore(heading.place[0], heading.place[1], null)
                    }
                    Btn {
                        on: Theme.page
                        plain: true
                        path: "M3 4.500h12M7 4.500V3h4v1.500M4.500 4.500l.7 10.500h7.600l.7-10.500M7.500 7.500v4.500M10.500 7.500v4.500"
                        stroke: 1.5
                        tip: "Permanently remove deleted messages from this topic"
                        onClicked: App.confirm({
                            title: `Permanently delete these messages from ${App.labelOf(heading.place[0], heading.place[1])}?`,
                            text: "These messages cannot be restored afterwards.", yes: "Delete permanently",
                            run: () => App.purge(heading.place[0], heading.place[1], null)
                        })
                    }
                }
            }
        }
        delegate: Item {
            id: row
            required property string json
            readonly property bool isOnScreen: y + height > list.contentY && y < list.contentY + list.height
            width: list.width
            height: message.height
            MessageCard {
                id: message
                x: Math.round((parent.width - width) / 2)
                width: Math.min(820, parent.width - 2 * page.side)
                message: JSON.parse(row.json)
                deleted: true
                playing: row.isOnScreen
            }
        }
    }
    Text {
        anchors.horizontalCenter: parent.horizontalCenter
        y: 72
        visible: App.deletedLoaded && App.deleted.count === 0
        text: "Nothing here. Messages that you delete can be restored from here."
        color: Theme.page.muted
        font.family: Theme.font
        font.pixelSize: Theme.textSize
    }
}
