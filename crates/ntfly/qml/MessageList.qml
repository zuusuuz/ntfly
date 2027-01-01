import QtQuick
import io.github.zuusuuz.ntfly

/// The messages of the open topic, with the newest at the bottom or at the top.
Item {
    id: area
    property Look look: Theme

    readonly property int side: width < 600 ? 12 : 24
    /// Whether the newest message is at the top.
    readonly property bool down: App.prefs.order === "down"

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

    MessageRows {
        id: list
        look: area.look
        y: span.height
        width: parent.width
        space: parent.height - y
        cardWidth: Math.min(820, parent.width - 2 * area.side)
        messages: App.messages
        down: area.down
        Connections {
            target: App
            function onJumpToNewest() { list.toNewest() }
            function onJumpTo(key) { list.goTo(key) }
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
        visible: !list.atNewest && !App.panelOpen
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
        visible: App.loaded && App.messages.length === 0
        text: App.when ? `No messages ${App.search !== "" ? `with “${App.search}” ` : ""}from this time.`
            : App.search !== "" ? "No messages match your search." : "No messages yet."
        color: look.page.muted
        font.family: look.font
        font.pixelSize: look.textSize
    }
}
