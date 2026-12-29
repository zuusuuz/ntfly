import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly

/// The messages of the open topic, with the newest at the bottom.
Item {
    id: area
    property Look look: Theme

    readonly property int side: width < 600 ? 12 : 24

    ListView {
        id: list
        // Few messages start at the top. More of them fill the area and stay at the newest.
        width: parent.width
        height: Math.min(parent.height, Math.max(112, wanted))
        // Set a moment later, because the height decides in turn which messages are made.
        property real wanted: 0
        function fit() { wanted = contentHeight }
        function show(index) {
            atNewest = false
            positionViewAtIndex(index, ListView.Contain)
        }
        clip: true
        verticalLayoutDirection: ListView.BottomToTop
        boundsBehavior: Flickable.StopAtBounds
        model: App.messages
        spacing: look.shape.gap
        header: Item { height: 20 }
        footer: Item { height: 24 }
        cacheBuffer: 400
        T.ScrollBar.vertical: ScrollBar { look: area.look }

        property bool atNewest: true
        onMovementEnded: atNewest = atYEnd
        onAtYBeginningChanged: if (atYBeginning && count > 0 && !atYEnd) App.loadOlder()
        onContentHeightChanged: {
            Qt.callLater(fit)
            if (atNewest) Qt.callLater(positionViewAtBeginning)
        }
        onHeightChanged: if (atNewest) Qt.callLater(positionViewAtBeginning)

        // As wide as the list, which sets the x of what it holds. So the card inside has to find the middle.
        delegate: Item {
            id: row
            required property int index
            required property string json
            readonly property bool isOnScreen: y + height > list.contentY && y < list.contentY + list.height
            width: list.width
            height: message.height
            // Hints reach over the next card.
            z: hover.hovered ? 1 : 0
            HoverHandler { id: hover }
            // A player that opens would otherwise push itself out of view.
            onHeightChanged: if (App.watching !== "" && App.watching === message.message.server + message.message.topic + message.message.sequence) Qt.callLater(list.show, index)
            MessageCard {
                id: message
                look: area.look
                x: Math.round((parent.width - width) / 2)
                width: Math.min(820, parent.width - 2 * area.side)
                message: JSON.parse(row.json)
                playing: row.isOnScreen
                first: row.index === list.count - 1
                last: row.index === 0
            }
        }

        Connections {
            target: App
            function onJumpToNewest() {
                list.atNewest = true
                list.positionViewAtBeginning()
            }
        }
    }

    // The mouse wheel ends no movement, so the list looks where it left it.
    WheelHandler {
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        onWheel: (event) => {
            const step = event.pixelDelta.y !== 0 ? event.pixelDelta.y : event.angleDelta.y / 120 * 80
            const top = list.originY, bottom = list.originY + list.contentHeight - list.height
            list.contentY = Math.max(top, Math.min(Math.max(top, bottom), list.contentY - step))
            list.atNewest = list.atYEnd
        }
    }

    Btn {
        look: area.look
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: App.notice ? 64 : 10 }
        visible: !list.atNewest && !list.atYEnd
        text: "Newest"
        on: look.page
        line: look.page.line
        onClicked: App.jumpToNewest()
    }

    Text {
        anchors.horizontalCenter: parent.horizontalCenter
        y: 72
        visible: App.loaded && App.messages.count === 0
        text: App.search !== "" ? "No messages match your search." : "No messages yet."
        color: look.page.muted
        font.family: look.font
        font.pixelSize: look.textSize
    }
}
