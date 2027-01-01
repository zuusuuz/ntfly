import QtQuick
import QtQuick.Window
import QtQuick.Layouts
import io.github.zuusuuz.ntfly

Window {
    id: window

    readonly property bool narrow: width < 760
    property bool drawer: false
    /// The options of a locked topic can be changed only once it is open.
    readonly property bool optionsClosed: App.view === "options" && App.findTopic(App.optionsOf?.server, App.optionsOf?.topic)?.closed === true
    readonly property bool inTopic: App.view === "topic" && (App.all || App.currentTopic !== null)

    width: App.prefs.width ?? 1080
    height: App.prefs.height ?? 720
    minimumWidth: 420
    minimumHeight: 480
    visible: true
    title: inTopic ? `${App.currentLabel} – Ntfly` : "Ntfly"
    // The sidebar shows behind the round corner of the sheet, in themes that have one.
    color: bare && seeThrough ? "transparent" : Theme.side.bg

    /// The desktop draws no frame, so the header has the buttons of one.
    readonly property bool bare: Theme.bare
    /// Only a window that opens this way can have round corners.
    property bool seeThrough: true
    readonly property real round: bare && seeThrough && !Theme.square && visibility === Window.Windowed ? 12 : 0
    flags: bare ? Qt.Window | Qt.FramelessWindowHint : Qt.Window

    onActiveChanged: App.windowActive = active
    onRoundChanged: App.round = round
    onNarrowChanged: drawer = false
    onClosing: {
        if (visibility === Window.Windowed) {
            App.setPref("width", width)
            App.setPref("height", height)
        }
        if (App.lockOpen) App.ask({ do: "lock" })
        if (!App.prefs.tray) App.ask({ do: "quit" })
    }
    Component.onCompleted: {
        seeThrough = bare
        // These end the bindings above. Otherwise every change of a preference would set the size again.
        width = width
        height = height
        App.backend.start()
    }

    Connections {
        target: App
        function onRaised() {
            window.show()
            window.raise()
            window.requestActivate()
        }
        function onViewChanged() {
            window.drawer = false
            // The search box stays, but what was searched for is out of sight.
            if (App.view !== "topic") {
                App.search = ""
                searchField.clear()
            }
        }
        function onConfirm(question) { confirm.ask(question) }
        function onAskPin(kind, done) { pinDialog.ask(kind, done) }
        function onAskHowLong(title, yes, before, done) { howLong.ask(title, yes, before, done) }
        function onEnlarge(what) { viewer.show(what) }
        function onChooseTopic(file) { sendTo.ask(file) }
        function onPickHere(title, saves, done) {
            files.done = done
            files.title = title
            files.saves = saves
            files.active = true
        }
        function onCurrentChanged() { window.drawer = false }
    }

    Shortcut {
        sequences: [StandardKey.Find]
        enabled: searchField.visible && searchField.enabled
        onActivated: searchField.forceActiveFocus()
    }
    Shortcut {
        sequences: [StandardKey.Close, StandardKey.Quit]
        onActivated: window.close()
    }

    /// How the messages of the open topic look, and the bar below them.
    Look {
        id: topicLook
        readonly property var wanted: App.current && !App.all ? App.topicLook(App.current.server, App.current.topic) : { theme: "", mode: "" }
        name: wanted.theme || Theme.name
        dark: wanted.mode === "" ? Theme.dark : wanted.mode === "dark"
        owns: Theme.owns
        desktopColors: Theme.desktopColors
        square: Theme.square
        outlines: Theme.outlines
    }
    readonly property bool ownLook: inTopic && (topicLook.name !== Theme.name || topicLook.dark !== Theme.dark)

    function switchSize() {
        visibility === Window.Windowed ? showMaximized() : showNormal()
    }
    /// A round button of the window itself, as GNOME draws them.
    component FrameBtn: Btn {
        id: frameBtn
        property string shape
        on: Theme.head
        plain: true
        implicitWidth: implicitHeight
        background: Item {
            Rectangle {
                anchors.centerIn: parent
                width: 24
                height: 24
                radius: 12
                color: Theme.head.soft
                opacity: frameBtn.hovered || frameBtn.down ? 1 : 0.75
                border.width: frameBtn.visualFocus ? 2 : 0
                border.color: Theme.accent
            }
        }
        contentItem: Item {
            Icon {
                anchors.centerIn: parent
                size: 16
                stroke: 1.8
                color: Theme.head.text
                path: frameBtn.shape
            }
        }
    }

    Confirm { id: confirm }
    PinDialog { id: pinDialog }
    SendTo { id: sendTo }
    HowLong { id: howLong }
    Viewer {
        id: viewer
        onVisibleChanged: App.enlarged = visible
    }
    // Only for desktops without a portal, which is the usual way to the desktop's own dialog.
    Loader {
        id: files
        property var done
        property string title
        property string saves
        active: false
        source: "PlainFileDialog.qml"
        onLoaded: {
            item.title = title
            item.saves = saves
            if (saves !== "") item.selectedFile = `${item.currentFolder}/${encodeURIComponent(saves)}`
            item.picked.connect((address) => { active = false; done(address) })
            item.closed.connect(() => active = false)
            item.open()
        }
    }

    Pane {
        visible: !sheet.visible
        anchors { fill: parent; leftMargin: window.narrow ? 0 : 256; topMargin: header.height }
        color: Theme.page.bg
        round: window.round
        atLeft: window.narrow
        atRight: true
        atBottom: true
    }
    // Where the header and the sidebar meet. The theme's own corners, so square ones with "Square corners".
    Item {
        visible: !window.narrow && Theme.shape.inner === true && Theme.shape.rc > 0
        x: 256
        y: header.height
        width: Theme.shape.rc
        height: width
        clip: true
        Rectangle { anchors.fill: parent; color: Theme.side.bg }
        Rectangle { width: parent.width * 3; height: width; radius: parent.width; color: Theme.page.bg }
    }
    Rectangle {
        id: sheet
        visible: Theme.shape.layer === true
        x: window.narrow ? -1 : 256
        y: header.height
        // Its other corners are out of sight.
        width: parent.width - x + 9
        height: parent.height - y + 9
        radius: window.narrow || Theme.square ? 0 : 8
        color: Theme.page.bg
        border.width: 1
        border.color: Theme.colors.sheetEdge
    }

    /// Across the whole window. Its left part, above the topics, holds the search box.
    Item {
        id: header
        enabled: !App.enlarged
        width: parent.width
        height: Theme.shape.bar ?? 64
        z: 2
        Pane {
            anchors.fill: parent
            visible: Theme.colors.headEnd === Theme.head.bg
            color: Theme.head.bg
            round: window.round
            atLeft: true
            atRight: true
            atTop: true
        }
        Rectangle {
            anchors.fill: parent
            visible: Theme.colors.headEnd !== Theme.head.bg
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0.3; color: Theme.head.bg }
                GradientStop { position: 1; color: Theme.colors.headEnd }
            }
        }
        Rectangle {
            anchors.bottom: parent.bottom
            width: parent.width
            height: 1
            color: Theme.colors.headEdge
        }
        // Below the buttons, for what happens beside them.
        MouseArea {
            anchors.fill: parent
            enabled: window.bare
            property point from
            /// The desktop has taken over, and moves the window.
            property bool handed: false
            onPressed: (mouse) => {
                from = Qt.point(mouse.x, mouse.y)
                handed = false
            }
            onPositionChanged: (mouse) => {
                if (handed || Math.abs(mouse.x - from.x) + Math.abs(mouse.y - from.y) < 8) return
                handed = window.startSystemMove()
            }
            onDoubleClicked: window.switchSize()
        }
        Field {
            id: searchField
            readonly property bool useful: window.inTopic && !App.closed
            visible: useful || !window.narrow
            enabled: useful || !window.inTopic && App.topicCount > 0
            opacity: enabled ? 1 : 0.5
            // Above the topics, or between the title and the buttons.
            x: window.narrow ? row.x + searchPlace.x : 12
            width: window.narrow ? searchPlace.width : 232
            anchors.verticalCenter: parent.verticalCenter
            on: Theme.head
            placeholderText: window.narrow ? "Search" : App.topicCount > 1 && (App.all || !window.inTopic) ? "Search all topics" : "Search this topic"
            rightPadding: 40
            Btn {
                id: searchMore
                visible: searchField.useful
                anchors { right: parent.right; rightMargin: 4; verticalCenter: parent.verticalCenter }
                on: Theme.head
                plain: true
                implicitHeight: 30
                selected: searchMenu.visible
                ink: App.when ? Theme.colors.headAccent : Theme.head.muted
                stroke: 1.5
                path: "M3 4.500h12v10.500H3zM3 8h12M6 2.500v3.500M12 2.500v3.500M7 11.500l2 2 2-2"
                tip: searchMenu.visible ? "" : "Search by date and time, and sort"
                onClicked: searchMenu.visible ? searchMenu.close() : searchMenu.open()
                SearchMenu {
                    id: searchMenu
                    x: parent.width - width
                    y: parent.height + 8
                }
            }
            onTextChanged: searchDelay.restart()
            Keys.onEscapePressed: clear()
            Timer {
                id: searchDelay
                interval: 150
                onTriggered: {
                    const text = searchField.text.trim()
                    if (window.inTopic) App.search = text
                    else if (text !== "") App.searchAll(text)
                }
            }
            Connections {
                target: App
                // Another topic starts without a search, and KRunner brings one.
                function onSearchChanged() { if (App.search !== searchField.text.trim()) searchField.text = App.search }
            }
        }
        RowLayout {
            id: row
            anchors.fill: parent
            anchors.leftMargin: window.narrow ? 12 : 256
            anchors.rightMargin: window.bare ? 8 : window.narrow ? 12 : 24
            spacing: Theme.shape.bar !== undefined ? 6 : 12

            Btn {
                visible: window.narrow
                on: Theme.head
                plain: true
                path: "M2 4h14M2 9h14M2 14h14"
                tip: "Show topics"
                onClicked: window.drawer = true
            }
            TopicIcon {
                visible: !window.narrow && window.inTopic && !App.all && (App.currentTopic?.icon ?? "") !== ""
                on: Theme.head
                size: 28
                name: App.currentTopic?.name ?? ""
                kind: App.currentTopic?.icon ?? ""
                color: App.currentTopic?.icon_color ?? ""
                picture: App.currentTopic?.icon_image ?? ""
            }
            Text {
                Layout.fillWidth: true
                text: ({
                    settings: "Settings", add: "Add topic", deleted: "Deleted notifications",
                    options: App.optionsOf ? `Topic Settings for ${App.labelOf(App.optionsOf.server, App.optionsOf.topic)}` : ""
                })[App.view] ?? App.currentLabel
                color: Theme.head.text
                font.family: Theme.font
                font.pixelSize: Theme.shape.title[0]
                font.weight: Theme.shape.title[1]
                horizontalAlignment: Theme.shape.bar !== undefined ? Text.AlignHCenter : Text.AlignLeft
                elide: Text.ElideRight
                textFormat: Text.PlainText
                Accessible.role: Accessible.Heading
            }
            Item {
                id: searchPlace
                visible: window.narrow && searchField.visible
                Layout.preferredWidth: 130
                Layout.fillHeight: true
            }
            Btn {
                visible: window.inTopic && App.lockOpen && (App.all || App.currentTopic?.locked === true)
                on: Theme.head
                plain: Theme.shape.bare === true
                path: App.openLockPath
                stroke: 1.5
                tip: "Lock now"
                onClicked: App.ask({ do: "lock" })
            }
            Btn {
                visible: window.inTopic && App.all
                enabled: App.servers.some((s) => s.topics.some((t) => t.unread > 0))
                on: Theme.head
                plain: Theme.shape.bare === true
                text: window.narrow ? "" : "Mark all as read"
                path: window.narrow ? "M1.500 9.500l3.500 3.500 7-8M8.500 12l1 1 7-8" : ""
                tip: window.narrow ? "Mark all as read" : ""
                onClicked: App.ask({ do: "mark_read" })
            }
            Btn {
                visible: window.inTopic && !App.all && !App.closed
                enabled: App.messages.length > 0
                on: Theme.head
                plain: Theme.shape.bare === true
                path: "M3 4.500h12M7 4.500V3h4v1.500M4.500 4.500l.7 10.500h7.600l.7-10.500M7.500 7.500v4.500M10.500 7.500v4.500"
                stroke: 1.5
                tip: "Delete all messages"
                onClicked: App.askToDeleteAll(App.current.server, App.current.topic)
            }
            Btn {
                // A narrow window has no room for it, but the settings have it as well.
                visible: window.inTopic && !App.all && !App.closed && !window.narrow
                on: Theme.head
                plain: Theme.shape.bare === true
                readonly property bool quiet: App.currentTopic?.quiet === true
                readonly property bool asIcon: Theme.shape.bar !== undefined
                text: asIcon ? "" : quiet ? "Unmute" : "Mute"
                path: asIcon ? "M5 5.500c-.3.500-.5 1-.5 1.500 0 4-1.500 5.500-1.500 5.500h9.500M6.500 3.300A4.500 4.500 0 0 1 13.500 7c0 1.500.2 2.600.5 3.500M7.500 15a1.700 1.700 0 0 0 3 0M2.500 2.500l13 13" : ""
                stroke: 1.5
                tip: asIcon ? quiet ? "Unmute" : "Mute" : ""
                selected: asIcon && quiet
                onClicked: App.mute(App.current.server, App.currentTopic, App.currentTopic.quiet ? 0 : undefined)
            }
            Btn {
                visible: App.view === "deleted"
                enabled: App.deleted.count > 0
                on: Theme.head
                plain: Theme.shape.bare === true
                path: "M3 4.500h12M7 4.500V3h4v1.500M4.500 4.500l.7 10.500h7.600l.7-10.500M7.500 7.500v4.500M10.500 7.500v4.500"
                stroke: 1.5
                danger: true
                tip: "Permanently remove all deleted messages from all topics"
                onClicked: App.confirm({
                    title: "Permanently remove all deleted messages?", yes: "Delete permanently",
                    text: App.deletedCount === 1 ? "The only deleted message is removed. This message cannot be restored afterwards."
                        : `All ${App.countText(App.deletedCount)} deleted messages of all topics are removed. These messages cannot be restored afterwards.`,
                    run: () => App.purge("", "", null)
                })
            }
            Btn {
                on: Theme.head
                plain: Theme.shape.bare === true
                path: Theme.dark
                    ? "M9 6a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM9 1.800v1.400M9 14.800v1.400M1.800 9h1.400M14.800 9h1.400M3.900 3.900l1 1M13.100 13.100l1 1M3.900 14.100l1-1M13.100 4.900l1-1"
                    : "M14.500 10.500A6 6 0 0 1 7.500 3.500a6 6 0 1 0 7 7z"
                tip: Theme.dark ? "Use light theme" : "Use dark theme"
                onClicked: App.setPref("mode", Theme.dark ? "light" : "dark")
            }
            Row {
                visible: window.bare
                FrameBtn {
                    visible: App.prefs.frameButtons === true
                    tip: "Minimise"
                    shape: "M5 12.500h8"
                    onClicked: window.showMinimized()
                }
                FrameBtn {
                    visible: App.prefs.frameButtons === true
                    tip: window.visibility === Window.Maximized ? "Restore" : "Maximise"
                    shape: window.visibility === Window.Maximized ? "M5 7.500h5.500V13H5zM7.500 7.500V5H13v5.500h-2.500" : "M5.500 5.500h7v7h-7z"
                    onClicked: window.switchSize()
                }
                FrameBtn {
                    tip: "Close"
                    shape: "M5.500 5.500l7 7M12.500 5.500l-7 7"
                    onClicked: window.close()
                }
            }
        }
    }

    RowLayout {
        // The places that wait for clicks would also see those in the viewer.
        enabled: !App.enlarged
        anchors { fill: parent; topMargin: header.height }
        spacing: 0

        Sidebar {
            visible: !window.narrow
            round: window.round
            Layout.preferredWidth: 256
            Layout.fillHeight: true
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0

            // Says so when messages may be missing.
            Rectangle {
                readonly property var server: App.servers.find((s) => s.server.url === App.current?.server)
                readonly property string problem: App.restarting ? "" : !App.backend.connected
                    ? App.backend.problem === "" ? "" : `The background service is not running. ${App.backend.problem}`
                    : window.inTopic && server?.problem && server.problem !== "connecting"
                        ? `Not connected to ${server.server.url}: ${server.problem}`
                    : window.inTopic && server && App.currentTopic?.refused
                        ? `${server.server.url} does not let you read this topic, so no new messages arrive here. Add a login that may read it under Settings, “Servers and accounts”.` : ""
                visible: problem !== ""
                Layout.fillWidth: true
                implicitHeight: problemText.implicitHeight + 16
                color: Theme.card.bg
                Text {
                    id: problemText
                    anchors.verticalCenter: parent.verticalCenter
                    x: 24
                    width: parent.width - 48
                    text: parent.problem
                    color: Theme.colors.hot
                    font.family: Theme.font
                    font.pixelSize: Theme.smallSize
                    wrapMode: Text.Wrap
                    textFormat: Text.PlainText
                }
            }

            // Says so when locked topics are left out.
            Rectangle {
                visible: App.closedCount > 0 && (window.inTopic && App.all || App.view === "deleted")
                Layout.fillWidth: true
                implicitHeight: 48
                color: Theme.card.bg
                Icon {
                    id: closedIcon
                    x: window.narrow ? 12 : 24
                    anchors.verticalCenter: parent.verticalCenter
                    size: 16
                    stroke: 1.5
                    color: Theme.card.muted
                    path: App.lockPath
                }
                Words {
                    anchors { left: closedIcon.right; leftMargin: 10; right: openTopics.left; rightMargin: 12; verticalCenter: parent.verticalCenter }
                    text: App.closedCount === 1 ? "Messages of 1 locked topic are not shown." : `Messages of ${App.closedCount} locked topics are not shown.`
                    color: Theme.card.muted
                    font.pixelSize: Theme.smallSize
                    maximumLineCount: 2
                    elide: Text.ElideRight
                }
                Btn {
                    id: openTopics
                    anchors { right: parent.right; rightMargin: window.narrow ? 12 : 24; verticalCenter: parent.verticalCenter }
                    implicitHeight: 30
                    text: "Unlock"
                    onClicked: App.askPin(App.lock.pin ? "unlock" : "choose", null)
                }
            }

            LockPane {
                visible: window.inTopic && App.closed
                look: topicLook
                label: App.currentLabel
                Layout.fillWidth: true
                Layout.fillHeight: true
                Pane {
                    z: -1
                    anchors.fill: parent
                    color: window.ownLook ? topicLook.page.bg : "transparent"
                    round: window.round
                    atLeft: window.narrow
                    atRight: true
                    atBottom: true
                }
            }
            Pane {
                visible: window.inTopic && !App.closed
                Layout.fillWidth: true
                Layout.fillHeight: true
                color: window.ownLook ? topicLook.page.bg : "transparent"
                round: window.round
                atLeft: window.narrow
                atRight: true
                atBottom: true
                ColumnLayout {
                    anchors.fill: parent
                    spacing: 0
                    PinnedBar {
                        look: topicLook
                        visible: count > 0 && !App.all && App.search === "" && App.when === null
                        most: Math.round(parent.height * 0.45)
                        side: window.narrow ? 12 : 24
                        Layout.fillWidth: true
                    }
                    MessageList {
                        look: topicLook
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                    }
                    ReplyBar {
                        id: replyBar
                        look: topicLook
                        visible: window.inTopic && !App.all && !App.closed
                        // A PIN that is typed while it is hidden must never end up in here.
                        enabled: visible
                        Layout.fillWidth: true
                        Layout.topMargin: 10
                        Layout.leftMargin: window.narrow ? 12 : 24
                        Layout.rightMargin: window.narrow ? 12 : 24
                        Layout.bottomMargin: window.narrow ? 12 : 20
                    }
                }
            }
            // Loaded only while they are open, so that they cost nothing otherwise.
            Loader {
                visible: active
                active: App.ready && App.view !== "topic" && !window.optionsClosed
                source: ({ settings: "SettingsPage.qml", options: "TopicPage.qml", deleted: "DeletedPage.qml" })[App.view] ?? "AddTopicPage.qml"
                // What had the focus may be gone. Then Tab begins on the page.
                onLoaded: Qt.callLater(() => { if (item && (window.activeFocusItem ?? window.contentItem) === window.contentItem) item.forceActiveFocus() })
                Layout.fillWidth: true
                Layout.fillHeight: true
            }
            LockPane {
                visible: window.optionsClosed
                label: visible ? App.labelOf(App.optionsOf.server, App.optionsOf.topic) : ""
                Layout.fillWidth: true
                Layout.fillHeight: true
            }
            Item {
                visible: !App.ready
                Layout.fillWidth: true
                Layout.fillHeight: true
            }
        }
    }

    Notice {
        z: 4
        anchors { horizontalCenter: parent.horizontalCenter; horizontalCenterOffset: window.narrow ? 0 : 128 }
        // Above the reply bar, where there is one.
        y: parent.height - height - (window.inTopic && !App.all && !App.closed ? replyBar.height + 34 : 20)
    }

    // Where a link leads, as browsers show it.
    Rectangle {
        z: 4
        visible: App.pointer !== null
        x: 8
        y: parent.height - height - 8
        width: Math.min(address.implicitWidth + 16, parent.width * 0.7)
        height: address.implicitHeight + 8
        radius: Theme.square ? 0 : 6
        color: Theme.colors.tip.bg
        border.color: Theme.colors.tip.line
        Text {
            id: address
            x: 8
            y: 4
            width: parent.width - 16
            text: App.pointed
            elide: Text.ElideRight
            maximumLineCount: 1
            color: Theme.colors.tip.text
            font.family: Theme.font
            font.pixelSize: 12
            textFormat: Text.PlainText
        }
    }

    // The sidebar slides over the messages in a narrow window.
    Item {
        anchors.fill: parent
        visible: window.narrow && window.drawer
        readonly property string arrows: "list"
        readonly property bool fence: visible
        z: 5
        Rectangle {
            anchors.fill: parent
            radius: window.round
            color: "#80000000"
            TapHandler { onTapped: window.drawer = false }
        }
        Sidebar {
            width: 256
            height: parent.height
            round: window.round
            atTop: true
        }
        Keys.onEscapePressed: window.drawer = false
        onVisibleChanged: if (visible) forceActiveFocus()
    }

    WindowFrame {
        z: 6
        anchors.fill: parent
        visible: window.bare
        round: window.round
        line: Theme.colors.frame
    }
}
