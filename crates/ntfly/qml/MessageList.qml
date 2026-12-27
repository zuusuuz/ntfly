import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly

/// The messages of the open topic, with the newest at the bottom.
Item {
    id: area

    readonly property int side: width < 600 ? 12 : 24

    ListView {
        id: list
        // Few messages start at the top. More of them fill the area and stay at the newest.
        width: parent.width
        height: Math.min(parent.height, Math.max(112, wanted))
        // Set a moment later, because the height decides in turn which messages are made.
        property real wanted: 0
        function fit() { wanted = contentHeight }
        clip: true
        verticalLayoutDirection: ListView.BottomToTop
        boundsBehavior: Flickable.StopAtBounds
        model: App.messages
        spacing: Theme.shape.gap
        header: Item { height: 20 }
        footer: Item { height: 24 }
        cacheBuffer: 400
        T.ScrollBar.vertical: ScrollBar {}

        property bool atNewest: true
        onMovementEnded: atNewest = atYEnd
        onAtYBeginningChanged: if (atYBeginning && count > 0 && !atYEnd) App.loadOlder()
        onContentHeightChanged: {
            Qt.callLater(fit)
            if (atNewest) Qt.callLater(positionViewAtBeginning)
        }
        onHeightChanged: if (atNewest) Qt.callLater(positionViewAtBeginning)

        delegate: MessageCard {
            required property int index
            required property string json
            x: Math.max(area.side, (list.width - width) / 2)
            width: Math.min(820, list.width - 2 * area.side)
            message: JSON.parse(json)
            readonly property bool isOnScreen: y + height > list.contentY && y < list.contentY + list.height
            playing: isOnScreen && App.windowActive
            first: index === list.count - 1
            last: index === 0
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

    Rectangle {
        id: undo
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 10 }
        visible: App.removal.running
        z: 1
        width: undoText.width + undoButton.width + 24
        height: 44
        radius: Math.min(Theme.shape.rb, 22)
        color: Theme.page.text
        Text {
            id: undoText
            x: 18
            anchors.verticalCenter: parent.verticalCenter
            text: App.removed?.sequence === null ? "All messages deleted" : "Message deleted"
            color: Theme.page.bg
            font.family: Theme.font
            font.pixelSize: Theme.textSize
            Accessible.role: Accessible.AlertMessage
        }
        T.AbstractButton {
            id: undoButton
            anchors { right: parent.right; rightMargin: 6 }
            width: undoLabel.implicitWidth + 28
            height: parent.height
            hoverEnabled: true
            focusPolicy: Qt.TabFocus
            Accessible.name: "Undo"
            onClicked: App.undoRemoval()
            contentItem: Text {
                id: undoLabel
                text: "Undo"
                color: Theme.page.bg
                font.family: Theme.font
                font.pixelSize: Theme.textSize
                font.weight: Font.Bold
                font.underline: undoButton.hovered || undoButton.visualFocus
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
            }
        }
    }

    Btn {
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: undo.visible ? 64 : 10 }
        visible: !list.atNewest && !list.atYEnd
        text: "Newest"
        on: Theme.page
        line: Theme.page.line
        onClicked: App.jumpToNewest()
    }

    Text {
        anchors.horizontalCenter: parent.horizontalCenter
        y: 72
        visible: App.loaded && App.messages.count === 0
        text: App.search !== "" ? "No messages match your search." : "No messages yet."
        color: Theme.page.muted
        font.family: Theme.font
        font.pixelSize: Theme.textSize
    }
}
