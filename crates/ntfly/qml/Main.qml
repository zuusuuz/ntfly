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
    color: Theme.side.bg

    onActiveChanged: App.windowActive = active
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
        function onViewChanged() { window.drawer = false }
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
        enabled: searchField.visible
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

    Rectangle {
        readonly property bool sheet: Theme.shape.layer === true && !window.narrow
        x: window.narrow ? 0 : 256
        // Its other corners are out of sight.
        width: parent.width - x + (sheet ? 9 : 0)
        height: parent.height + (sheet ? 9 : 0)
        radius: sheet && !Theme.square ? 8 : 0
        color: Theme.page.bg
        border.width: sheet ? 1 : 0
        border.color: Theme.colors.sheetEdge
    }

    RowLayout {
        // The places that wait for clicks would also see those in the viewer.
        enabled: !App.enlarged
        anchors.fill: parent
        spacing: 0

        Sidebar {
            visible: !window.narrow
            Layout.preferredWidth: 256
            Layout.fillHeight: true
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0

            Rectangle {
                id: header
                Layout.fillWidth: true
                Layout.preferredHeight: 64
                z: 2
                color: "transparent"
                Rectangle {
                    anchors.fill: parent
                    // On a sheet, the header is part of it.
                    visible: Theme.shape.layer !== true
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
                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: window.narrow ? 12 : 24
                    anchors.rightMargin: window.narrow ? 12 : 24
                    spacing: 12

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
                            options: App.optionsOf ? `Options for ${App.labelOf(App.optionsOf.server, App.optionsOf.topic)}` : ""
                        })[App.view] ?? App.currentLabel
                        color: Theme.head.text
                        font.family: Theme.font
                        font.pixelSize: Theme.shape.title[0]
                        font.weight: Theme.shape.title[1]
                        elide: Text.ElideRight
                        textFormat: Text.PlainText
                        Accessible.role: Accessible.Heading
                    }
                    Field {
                        id: searchField
                        visible: window.inTopic && !App.closed
                        on: Theme.head
                        Layout.preferredWidth: window.narrow ? 130 : 220
                        placeholderText: "Search"
                        rightPadding: 40
                        Btn {
                            id: searchMore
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
                            onTriggered: App.search = searchField.text.trim()
                        }
                        Connections {
                            target: App
                            // Another topic starts without a search, and KRunner brings one.
                            function onSearchChanged() { if (App.search !== searchField.text.trim()) searchField.text = App.search }
                        }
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
                        text: App.currentTopic?.quiet ? "Unmute" : "Mute"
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
                }
            }

            // Says so when messages may be missing.
            Rectangle {
                readonly property var server: App.servers.find((s) => s.server.url === App.current?.server)
                readonly property string problem: App.restarting ? "" : !App.backend.connected
                    ? App.backend.problem === "" ? "" : `The background service is not running. ${App.backend.problem}`
                    : window.inTopic && server?.problem && server.problem !== "connecting"
                        ? `Not connected to ${server.server.url}: ${server.problem}` : ""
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
                Rectangle {
                    z: -1
                    anchors.fill: parent
                    color: window.ownLook ? topicLook.page.bg : "transparent"
                }
            }
            Rectangle {
                visible: window.inTopic && !App.closed
                Layout.fillWidth: true
                Layout.fillHeight: true
                color: window.ownLook ? topicLook.page.bg : "transparent"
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

    // The sidebar slides over the messages in a narrow window.
    Item {
        anchors.fill: parent
        visible: window.narrow && window.drawer
        z: 5
        Rectangle {
            anchors.fill: parent
            color: "#80000000"
            TapHandler { onTapped: window.drawer = false }
        }
        Sidebar {
            width: 256
            height: parent.height
        }
        Keys.onEscapePressed: window.drawer = false
        onVisibleChanged: if (visible) forceActiveFocus()
    }
}
