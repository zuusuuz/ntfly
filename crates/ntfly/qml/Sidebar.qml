import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly

/// The servers with their topics.
Pane {
    id: sidebar
    color: Theme.side.bg
    atLeft: true
    atBottom: true

    component Entry: T.AbstractButton {
        id: entry
        property bool open: false
        /// It is being dragged, over others.
        property bool lifted: false
        width: parent.width
        height: Theme.shape.row
        hoverEnabled: true
        focusPolicy: Qt.TabFocus
        Accessible.name: text
        background: Rectangle {
            radius: Theme.r
            color: entry.lifted ? Qt.tint(Theme.side.bg, Theme.side.soft) : entry.open || entry.hovered ? Theme.side.soft : "transparent"
            border.width: entry.visualFocus ? 2 : entry.open && Theme.shape.ring && Theme.outlines ? 1 : 0
            border.color: Theme.accent
            opacity: entry.hovered && !entry.open && Theme.shape.ring ? 0.6 : 1
            Rectangle {
                visible: entry.open && Theme.shape.mark === true
                y: (parent.height - height) / 2
                width: 3
                height: 16
                radius: 2
                color: Theme.accent
            }
        }
    }
    component Label: Text {
        color: Theme.side.text
        font.family: Theme.font
        font.pixelSize: Theme.textSize
        elide: Text.ElideRight
        textFormat: Text.PlainText
        verticalAlignment: Text.AlignVCenter
    }

    Rectangle {
        anchors.right: parent.right
        width: 1
        height: parent.height
        color: Theme.colors.sideEdge
    }

    /// The menu of a topic: at its button, or where the user clicked.
    function showMenu(server, topic, item, x, y) {
        menu.server = server
        menu.topic = topic
        menu.popup(item, x, y)
    }
    Menu {
        id: menu
        property string server
        property var topic: ({})
        // Most of what can be done with a locked topic needs the PIN first.
        entries: topic.closed ? [
            { name: "Unlock", path: App.openLockPath, run: () => App.open(server, topic.name) },
            { name: "Mark as read", path: "M2 9.500l3.500 3.500 6.500-8M8.500 12l1 1 6.500-8", run: () => App.ask({ do: "mark_read", server: server, topic: topic.name }) },
            { name: "Send test notification", path: "M2.500 9L15.500 3l-4 12.500-3-5zM8.500 10.500L15.500 3", run: () => App.sendTest(server, topic.name) }
        ] : [
            { name: "Mark as read", path: "M2 9.500l3.500 3.500 6.500-8M8.500 12l1 1 6.500-8", run: () => App.ask({ do: "mark_read", server: server, topic: topic.name }) },
            { name: "Send test notification", path: "M2.500 9L15.500 3l-4 12.500-3-5zM8.500 10.500L15.500 3", run: () => App.sendTest(server, topic.name) },
            null,
            { name: "Change friendly name", path: "M3 15l.8-3.500L12 3.300l2.700 2.700-8.200 8.200zM10.500 4.800l2.700 2.700", run: () => App.showOptions(server, topic.name, "label") },
            { name: "Change icon", path: "M3 3h5v5H3zM12.500 3a2.500 2.500 0 1 0 0 5 2.500 2.500 0 0 0 0-5zM5.500 10.500L8.500 15.500h-6zM10.500 10.500h4.500v4.500h-4.500z", run: () => App.showOptions(server, topic.name, "icon") },
            { name: "Edit topic", path: "M7 3L5.500 15M12.500 3L11 15M3.500 7h12M2.500 11h12", run: () => App.showOptions(server, topic.name, "name") },
            topic.quiet
                ? { name: "Unmute", path: "M9 2.500a4.500 4.500 0 0 0-4.500 4.500c0 4-1.500 5.500-1.500 5.500h12s-1.500-1.500-1.500-5.500A4.500 4.500 0 0 0 9 2.500zM7.500 15a1.700 1.700 0 0 0 3 0", run: () => App.mute(server, topic, 0) }
                : { name: "Mute", path: "M5 5.500c-.3.500-.5 1-.5 1.500 0 4-1.500 5.500-1.500 5.500h9.500M6.500 3.300A4.500 4.500 0 0 1 13.500 7c0 1.500.2 2.600.5 3.500M7.500 15a1.700 1.700 0 0 0 3 0M2.500 2.500l13 13", run: () => App.mute(server, topic) },
            ...(topic.quiet ? [] : [{ name: "Mute for 1 hour", path: "M9 2.500a6.500 6.500 0 1 0 0 13 6.500 6.500 0 0 0 0-13zM9 5.500V9l2.500 1.500", run: () => App.mute(server, topic, 3600) },
                { name: "Mute for…", path: "M9 2.500a6.500 6.500 0 1 0 0 13 6.500 6.500 0 0 0 0-13zM5.500 9h.01M9 9h.01M12.500 9h.01", run: () => App.askToMute(server, topic.name) }]),
            topic.locked ? { name: "Lock now", path: App.lockPath, run: () => App.ask({ do: "lock" }) }
                : { name: "Lock with a PIN", path: App.lockPath, run: () => App.lockTopic(server, topic.name) },
            { name: "Copy address", path: "M6.500 6.500h8v8h-8zM11.500 6.500v-3h-8v8h3", run: () => App.copyText(`${server}/${topic.name}`) },
            { name: "Options", path: "M3 5h7M14 5h1M3 13h1M8 13h7M12 3v4M6 11v4", run: () => App.showOptions(server, topic.name) },
            null,
            { name: "Delete all messages", bad: true, path: "M3 4.500h12M7 4.500V3h4v1.500M4.500 4.500l.7 10.500h7.600l.7-10.500", run: () => App.askToDeleteAll(server, topic.name) },
            { name: "Unsubscribe", bad: true, path: "M7 3H3.500v12H7M11 5.500L14.500 9 11 12.500M14.500 9H7", run: () => App.askToLeave(server, topic.name) }
        ]
    }

    /// Whether the mouse holds a topic.
    property bool held: false
    /// Which way the list goes while a topic is dragged to its edge.
    property int towards: 0
    Timer {
        interval: 16
        repeat: true
        running: sidebar.towards !== 0
        onTriggered: flick.contentY = Math.max(0, Math.min(flick.contentHeight - flick.height, flick.contentY + 7 * sidebar.towards))
    }

    Flickable {
        id: flick
        anchors { left: parent.left; right: parent.right; top: parent.top; bottom: foot.top }
        contentHeight: list.height + 20
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        // The mouse moves topics instead.
        interactive: !sidebar.held
        T.ScrollBar.vertical: ScrollBar { on: Theme.side }

        Column {
            id: list
            x: 12
            y: 12
            width: flick.width - 24
            spacing: 20

            Entry {
                visible: App.topicCount > 1
                text: "All notifications"
                open: App.view === "topic" && App.all
                onClicked: App.open("", "")
                contentItem: Label {
                    leftPadding: Theme.shape.icons !== undefined ? 42 : 12
                    text: "All notifications"
                    font.weight: parent.open ? Font.DemiBold : Font.Normal
                    Icon {
                        visible: Theme.shape.icons !== undefined
                        x: 12
                        anchors.verticalCenter: parent.verticalCenter
                        size: 16
                        color: Theme.side.muted
                        path: "M9 2.500a4.500 4.500 0 0 0-4.500 4.500c0 4-1.500 5.500-1.500 5.500h12s-1.500-1.500-1.500-5.500A4.500 4.500 0 0 0 9 2.500zM7.500 15a1.700 1.700 0 0 0 3 0"
                    }
                }
            }

            Repeater {
                // By number, so that news changes what is here instead of making all of it anew.
                model: App.servers.length
                Column {
                    id: group
                    required property int index
                    readonly property var modelData: App.servers[index] ?? ({ server: { url: "" }, topics: [], problem: null })
                    readonly property var server: modelData.server
                    width: list.width
                    spacing: 2
                    // Which topic is being dragged, how far, and where it would go.
                    property int from: -1
                    property real way: 0
                    readonly property real step: Theme.shape.row + spacing
                    readonly property int to: Math.max(0, Math.min(modelData.topics.length - 1, from + Math.round(way / step)))

                    Item {
                        width: parent.width
                        height: 28
                        Label {
                            id: serverName
                            x: 12
                            width: Math.min(implicitWidth, parent.width - 38 - (low.visible ? low.width + 8 : 0))
                            height: parent.height
                            text: group.server.url.replace(/^https?:\/\//, "")
                            color: Theme.side.muted
                            font.pixelSize: Theme.smallSize
                            font.weight: Font.DemiBold
                        }
                        Btn {
                            id: low
                            readonly property var count: App.sentToday[group.server.url]
                            readonly property string amount: App.countText(count?.left ?? 0)
                            visible: App.runsLow(count)
                            anchors.verticalCenter: parent.verticalCenter
                            x: serverName.x + serverName.width + 8
                            on: Theme.side
                            implicitHeight: 22
                            pad: 7
                            ink: Theme.colors.hot
                            line: Theme.colors.hot
                            font.pixelSize: 12
                            // Shorter beside a long address.
                            text: count?.left === 0 ? "Limit reached" : serverName.implicitWidth > 80 ? `${amount} left` : count?.left === 1 ? "1 message left" : `${amount} messages left`
                            Accessible.name: `Messages you can still send to ${serverName.text} today: ${amount}`
                            onClicked: {
                                App.settingsTab = "Servers"
                                App.view = "settings"
                            }
                        }
                        Rectangle {
                            visible: Theme.shape.join === true && width > 16
                            anchors.verticalCenter: parent.verticalCenter
                            x: low.visible ? low.x + low.width + 10 : serverName.x + serverName.width + 10
                            width: parent.width - x - 28
                            height: 1
                            color: Theme.side.line
                        }
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.right: parent.right
                            anchors.rightMargin: 8
                            width: 8
                            height: 8
                            radius: 4
                            visible: group.modelData.topics.length > 0
                            color: !group.modelData.problem ? "#8fbf7f"
                                : group.modelData.problem === "connecting" ? Theme.side.muted : Theme.colors.hot
                            Accessible.role: Accessible.Indicator
                            Accessible.name: group.modelData.problem ? "Not connected" : "Connected"
                        }
                    }

                    Repeater {
                        model: group.modelData.topics.length
                        Entry {
                            id: topic
                            required property int index
                            readonly property var modelData: group.modelData.topics[index] ?? ({ name: "", unread: 0, quiet: false })
                            readonly property bool icons: Theme.shape.icons !== undefined
                            text: App.label(modelData)
                            open: App.view === "topic" && App.current?.server === group.server.url
                                && App.current?.topic === modelData.name
                            onClicked: App.open(group.server.url, modelData.name)
                            lifted: group.from === index
                            z: lifted ? 1 : 0
                            // The others make room.
                            readonly property real aside: group.from < 0 || lifted ? 0
                                : index > group.from && index <= group.to ? -group.step
                                : index < group.from && index >= group.to ? group.step : 0
                            property bool slides: false
                            transform: Translate {
                                y: topic.lifted ? group.way : topic.aside
                                Behavior on y {
                                    enabled: topic.slides && !topic.lifted
                                    NumberAnimation { duration: 120; easing.type: Easing.OutCubic }
                                }
                            }
                            Connections {
                                target: group
                                // Once dropped, all of them are in their places already.
                                function onFromChanged() { topic.slides = group.from >= 0 }
                            }
                            PointHandler {
                                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad | PointerDevice.Stylus
                                onActiveChanged: sidebar.held = active
                            }
                            DragHandler {
                                id: drag
                                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad | PointerDevice.Stylus
                                enabled: group.modelData.topics.length > 1
                                target: null
                                xAxis.enabled: false
                                cursorShape: Qt.ClosedHandCursor
                                property real start
                                readonly property real at: centroid.scenePosition.y
                                function follow() {
                                    if (!active) return
                                    const y = flick.mapFromItem(null, 0, at).y
                                    // Not beyond the first and the last one.
                                    group.way = Math.max(-topic.index * group.step, Math.min((group.modelData.topics.length - 1 - topic.index) * group.step, y + flick.contentY - start))
                                    sidebar.towards = y < 24 && flick.contentY > 0 ? -1 : y > flick.height - 24 && flick.contentY < flick.contentHeight - flick.height ? 1 : 0
                                }
                                onAtChanged: follow()
                                onActiveChanged: {
                                    if (active) {
                                        start = flick.mapFromItem(null, 0, centroid.scenePressPosition.y).y + flick.contentY
                                        group.way = 0
                                        group.from = topic.index
                                        return follow()
                                    }
                                    const from = group.from, to = group.to
                                    sidebar.towards = 0
                                    group.from = -1
                                    if (from >= 0 && from !== to) App.moveTopic(group.server.url, from, to)
                                }
                            }
                            Connections {
                                target: flick
                                enabled: drag.active
                                function onContentYChanged() { drag.follow() }
                            }
                            readonly property bool showsMenu: menu.visible && menu.server === group.server.url && menu.topic.name === modelData.name
                            MouseArea {
                                anchors.fill: parent
                                acceptedButtons: Qt.RightButton
                                onClicked: (mouse) => sidebar.showMenu(group.server.url, topic.modelData, topic, mouse.x, mouse.y)
                            }
                            Keys.onMenuPressed: sidebar.showMenu(group.server.url, modelData, topic, 20, height)
                            Btn {
                                id: more
                                anchors { right: parent.right; rightMargin: 4; verticalCenter: parent.verticalCenter }
                                on: Theme.side
                                plain: true
                                implicitHeight: 28
                                stroke: 2.6
                                ink: hovered || topic.showsMenu ? Theme.side.text : Theme.side.muted
                                path: "M9 4h.01M9 9h.01M9 14h.01"
                                Accessible.name: `Menu of ${topic.text}`
                                onClicked: sidebar.showMenu(group.server.url, topic.modelData, more, 0, height + 2)
                            }

                            contentItem: Item {
                                TopicIcon {
                                    visible: topic.icons
                                    x: 8
                                    anchors.verticalCenter: parent.verticalCenter
                                    name: topic.modelData.name
                                    kind: topic.modelData.icon ?? ""
                                    color: topic.modelData.icon_color ?? ""
                                    picture: topic.modelData.icon_image ?? ""
                                }
                                Label {
                                    anchors.left: parent.left
                                    anchors.right: extra.left
                                    anchors.leftMargin: topic.icons ? 42 : 12
                                    anchors.rightMargin: 8
                                    height: parent.height
                                    text: topic.text
                                    font.weight: topic.open || topic.modelData.unread > 0 ? Font.DemiBold : Font.Normal
                                }
                                Row {
                                    id: extra
                                    anchors.right: parent.right
                                    anchors.rightMargin: 36
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 8
                                    Label {
                                        visible: topic.modelData.refused === true
                                        text: "No access"
                                        color: Theme.colors.hot
                                        font.pixelSize: 12
                                    }
                                    Label {
                                        visible: (topic.modelData.silent_since ?? null) !== null
                                        text: "No news"
                                        color: Theme.colors.hot
                                        font.pixelSize: 12
                                    }
                                    Icon {
                                        visible: topic.modelData.locked === true
                                        anchors.verticalCenter: parent.verticalCenter
                                        size: 15
                                        stroke: 1.6
                                        color: topic.modelData.closed ? Theme.side.text : Theme.side.muted
                                        path: topic.modelData.closed ? App.lockPath : App.openLockPath
                                        Accessible.role: Accessible.Graphic
                                        Accessible.name: topic.modelData.closed ? "Locked with a PIN" : "Unlocked for now"
                                    }
                                    Label {
                                        visible: topic.modelData.quiet
                                        text: "Muted"
                                        color: Theme.side.muted
                                        font.pixelSize: 12
                                    }
                                    Rectangle {
                                        visible: topic.modelData.unread > 0
                                        width: Math.max(22, count.implicitWidth + 14)
                                        height: 20
                                        radius: Math.min(Theme.r, 10)
                                        color: Theme.accent
                                        Label {
                                            id: count
                                            anchors.centerIn: parent
                                            text: topic.modelData.unread > 999 ? "999+" : topic.modelData.unread
                                            color: Theme.colors.onAccent
                                            font.pixelSize: 12
                                            font.weight: Font.DemiBold
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    Column {
        id: foot
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 12; bottomMargin: 16 }
        spacing: 2
        Repeater {
            model: [
                { name: "Add topic", view: "add", path: "M9 3.500v11M3.500 9h11" },
                { name: "Deleted notifications", view: "deleted", path: "M3 4.500h12M7 4.500V3h4v1.500M4.500 4.500l.7 10.500h7.600l.7-10.500M7.500 7.500v4.500M10.500 7.500v4.500" },
                { name: "Documentation", link: "https://docs.ntfy.sh/", path: "M9 5C7.500 3.800 5 3.500 2.500 3.500v10.500C5 14 7.500 14.300 9 15.500c1.500-1.200 4-1.500 6.500-1.500V3.500C13 3.500 10.500 3.800 9 5zM9 5v10.500" },
                { name: "Settings", view: "settings", path: "M9 6.700a2.300 2.300 0 1 0 0 4.600 2.300 2.300 0 0 0 0-4.600zM7.700 2.500h2.600l.4 1.900 1.300.7 1.800-.6 1.300 2.200-1.400 1.300v1.900l1.400 1.300-1.300 2.200-1.800-.6-1.300.7-.4 1.900H7.700l-.4-1.900-1.300-.7-1.800.6-1.300-2.200L4.300 9.900V8L2.900 6.700l1.300-2.200 1.800.6 1.300-.7z" }
            ]
            Entry {
                id: place
                required property var modelData
                text: modelData.name
                open: modelData.view !== undefined && App.view === modelData.view
                onClicked: modelData.link ? Qt.openUrlExternally(modelData.link) : App.view = modelData.view
                contentItem: Label {
                    leftPadding: 42
                    text: place.text
                    Icon {
                        x: 12
                        anchors.verticalCenter: parent.verticalCenter
                        size: 16
                        stroke: 1.5
                        color: Theme.side.muted
                        path: place.modelData.path
                    }
                    Icon {
                        visible: place.modelData.link !== undefined
                        anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
                        size: 12
                        stroke: 1.8
                        color: Theme.side.muted
                        path: "M6 12L13 5M7 5h6v6"
                    }
                }
            }
        }
    }
}
