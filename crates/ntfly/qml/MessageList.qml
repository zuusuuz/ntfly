import QtQuick
import io.github.zuusuuz.ntfly

/// The messages of the open topic, with the newest at the bottom or at the top.
Item {
    id: area
    property Look look: Theme

    readonly property int side: width < 600 ? 12 : 24
    /// Whether the newest message is at the top.
    readonly property bool down: App.prefs.order === "down"
    onDownChanged: App.jumpToNewest()

    // What the search menu limits the list to.
    Item {
        id: span
        visible: App.when !== null
        width: parent.width
        height: visible ? 44 : 0
        Btn {
            look: area.look
            x: Math.round((parent.width - Math.min(820, parent.width - 2 * area.side)) / 2)
            y: 12
            implicitHeight: 30
            pad: 12
            on: look.page
            line: look.page.line
            font.pixelSize: look.smallSize
            text: `${App.whenText}   ×`
            Accessible.name: `Show all again, not only ${App.whenText}`
            onClicked: App.when = null
        }
    }

    ListView {
        id: list
        // Few messages start at the top. More of them fill the area and stay at the newest.
        y: span.height
        width: parent.width
        height: Math.min(parent.height - y, Math.max(112, wanted))
        // Set a moment later, because the height decides in turn which messages are made.
        property real wanted: 0
        function fit() { wanted = contentHeight }
        function show(index) {
            atNewest = false
            positionViewAtIndex(index, ListView.Contain)
        }
        clip: true
        verticalLayoutDirection: area.down ? ListView.TopToBottom : ListView.BottomToTop
        boundsBehavior: Flickable.StopAtBounds
        model: App.messages
        spacing: look.shape.gap
        // The reply bar keeps a distance of its own.
        header: Item { height: area.down ? 24 : App.all ? 20 : 10 }
        footer: Item { height: area.down ? 20 : 24 }
        section.property: "day"
        cacheBuffer: 400
        property bool atNewest: true
        readonly property bool isAtNewest: area.down ? atYBeginning : atYEnd
        readonly property bool isAtOldest: area.down ? atYEnd : atYBeginning
        onMovementEnded: atNewest = isAtNewest
        onIsAtOldestChanged: if (isAtOldest && count > 0 && !isAtNewest) App.loadOlder()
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
            required property string key
            readonly property bool isOnScreen: y + height > list.contentY && y < list.contentY + list.height
            // Only the topmost message of a day has the day above it.
            readonly property string above: area.down ? ListView.previousSection : ListView.nextSection
            readonly property string below: area.down ? ListView.nextSection : ListView.previousSection
            readonly property bool grouped: App.prefs.days === true
            readonly property bool startsDay: grouped && ListView.section !== above
            width: list.width
            height: message.y + message.height
            // Hints reach over the next card.
            z: hover.hovered ? 1 : 0
            HoverHandler { id: hover }
            // A player that opens would otherwise push itself out of view.
            onHeightChanged: {
                bar.report(key, height)
                if (App.watching !== "" && App.watching === message.message.server + message.message.topic + message.message.sequence) Qt.callLater(list.show, index)
            }
            Component.onCompleted: bar.report(key, height)
            Text {
                visible: row.startsDay
                x: message.x + 4
                y: row.above === "" ? 0 : 14
                height: 28
                text: visible ? App.dayText(row.ListView.section) : ""
                color: look.page.text
                font.family: look.font
                font.pixelSize: look.textSize
                font.weight: Font.DemiBold
                textFormat: Text.PlainText
                Accessible.role: Accessible.Heading
            }
            MessageCard {
                id: message
                y: !row.startsDay ? 0 : row.above === "" ? 30 : 44
                underDay: row.grouped
                look: area.look
                x: Math.round((parent.width - width) / 2)
                width: Math.min(820, parent.width - 2 * area.side)
                message: JSON.parse(row.json)
                playing: row.isOnScreen
                room: Math.floor(list.contentY + list.height - row.y - y)
                first: row.startsDay || row.index === (area.down ? 0 : list.count - 1)
                last: row.grouped && row.ListView.section !== row.below || row.index === (area.down ? list.count - 1 : 0)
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

    MessageScroll {
        id: bar
        look: area.look
        list: list
        orientation: Qt.Vertical
        x: parent.width - width
        y: list.y
        height: list.height
        // Dragging it is no movement of the list either. Without this, the list would go back to the
        // newest message whenever another one is made on the way.
        onPressedChanged: list.atNewest = !pressed && list.isAtNewest
    }

    // The mouse wheel ends no movement, so the list looks where it left it.
    WheelHandler {
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        onWheel: (event) => {
            const step = event.pixelDelta.y !== 0 ? event.pixelDelta.y : event.angleDelta.y / 120 * 80
            const top = list.originY, bottom = list.originY + list.contentHeight - list.height
            list.contentY = Math.max(top, Math.min(Math.max(top, bottom), list.contentY - step))
            list.atNewest = list.isAtNewest
        }
    }

    // Many themes have buttons that let through what is behind, which here are messages.
    Rectangle {
        // At the right end of the messages.
        x: Math.round((parent.width + Math.min(820, parent.width - 2 * area.side)) / 2) - width - 10
        y: area.down ? list.y + 10 : parent.height - height - (App.notice ? 64 : 10)
        width: newest.width
        height: newest.height
        // The panels of the reply bar open in the same place.
        visible: !list.atNewest && !list.isAtNewest && !App.panelOpen
        radius: look.r
        color: look.page.bg
        Btn {
            id: newest
            look: area.look
            text: "Newest"
            on: look.page
            line: look.page.line
            onClicked: App.jumpToNewest()
        }
    }

    Text {
        anchors.horizontalCenter: parent.horizontalCenter
        y: 72
        visible: App.loaded && App.messages.count === 0
        text: App.when ? `No messages ${App.search !== "" ? `with “${App.search}” ` : ""}from this time.`
            : App.search !== "" ? "No messages match your search." : "No messages yet."
        color: look.page.muted
        font.family: look.font
        font.pixelSize: look.textSize
    }
}
