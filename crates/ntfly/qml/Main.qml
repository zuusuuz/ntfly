import QtQuick
import QtQuick.Window
import QtQuick.Layouts
import io.github.zuusuuz.ntfly

Window {
    id: window

    readonly property bool narrow: width < 760
    property bool drawer: false
    readonly property bool inTopic: App.view === "topic" && (App.all || App.currentTopic !== null)

    width: App.prefs.width ?? 1080
    height: App.prefs.height ?? 720
    minimumWidth: 420
    minimumHeight: 480
    visible: true
    title: inTopic ? `${App.currentLabel} – Ntfly` : "Ntfly"
    color: Theme.page.bg

    onActiveChanged: App.windowActive = active
    onNarrowChanged: drawer = false
    onClosing: {
        if (visibility === Window.Windowed) {
            App.setPref("width", width)
            App.setPref("height", height)
        }
        App.finishRemoval()
        if (!App.prefs.tray) App.ask({ do: "quit" })
    }
    Component.onCompleted: App.backend.start()

    Connections {
        target: App
        function onRaised() {
            window.show()
            window.raise()
            window.requestActivate()
        }
        function onViewChanged() { window.drawer = false }
        function onCurrentChanged() { window.drawer = false }
    }

    Shortcut {
        sequences: [StandardKey.Find]
        enabled: window.inTopic
        onActivated: searchField.forceActiveFocus()
    }
    Shortcut {
        sequences: [StandardKey.Close, StandardKey.Quit]
        onActivated: window.close()
    }

    RowLayout {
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
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0.3; color: Theme.head.bg }
                    GradientStop { position: 1; color: Theme.colors.headEnd }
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
                    Text {
                        Layout.fillWidth: true
                        text: App.view === "settings" ? "Settings" : App.view === "add" ? "Add topic" : App.currentLabel
                        color: Theme.head.text
                        font.family: Theme.font
                        font.pixelSize: 20
                        font.weight: Font.DemiBold
                        elide: Text.ElideRight
                        textFormat: Text.PlainText
                        Accessible.role: Accessible.Heading
                    }
                    Field {
                        id: searchField
                        visible: window.inTopic
                        on: Theme.head
                        Layout.preferredWidth: window.narrow ? 130 : 220
                        placeholderText: "Search"
                        onTextChanged: searchDelay.restart()
                        Keys.onEscapePressed: clear()
                        Timer {
                            id: searchDelay
                            interval: 150
                            onTriggered: App.search = searchField.text.trim()
                        }
                        Connections {
                            target: App
                            // Another topic starts without a search.
                            function onSearchChanged() { if (App.search === "") searchField.clear() }
                        }
                    }
                    Btn {
                        visible: window.inTopic && App.all
                        enabled: App.servers.some((s) => s.topics.some((t) => t.unread > 0))
                        on: Theme.head
                        text: window.narrow ? "" : "Mark all as read"
                        path: window.narrow ? "M1.500 9.500l3.500 3.500 7-8M8.500 12l1 1 7-8" : ""
                        tip: window.narrow ? "Mark all as read" : ""
                        onClicked: App.ask({ do: "mark_read" })
                    }
                    Btn {
                        visible: window.inTopic && !App.all
                        enabled: App.messages.count > 0
                        on: Theme.head
                        path: "M3 4.500h12M7 4.500V3h4v1.500M4.500 4.500l.7 10.500h7.600l.7-10.500M7.500 7.500v4.500M10.500 7.500v4.500"
                        stroke: 1.5
                        tip: "Delete all messages"
                        onClicked: App.remove(App.current.server, App.current.topic, null)
                    }
                    Btn {
                        // A narrow window has no room for it, but the settings have it as well.
                        visible: window.inTopic && !App.all && !window.narrow
                        on: Theme.head
                        text: App.currentTopic?.muted ? "Unmute" : "Mute"
                        onClicked: App.changeTopic(App.current.server, App.currentTopic, { muted: !App.currentTopic.muted })
                    }
                    Btn {
                        on: Theme.head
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
                readonly property string problem: !App.backend.connected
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

            MessageList {
                visible: window.inTopic
                Layout.fillWidth: true
                Layout.fillHeight: true
            }
            ReplyBar {
                visible: window.inTopic && !App.all
                Layout.fillWidth: true
                Layout.leftMargin: window.narrow ? 12 : 24
                Layout.rightMargin: window.narrow ? 12 : 24
                Layout.bottomMargin: window.narrow ? 12 : 20
            }
            // Loaded only while they are open, so that they cost nothing otherwise.
            Loader {
                visible: active
                active: App.ready && App.view !== "topic"
                source: App.view === "settings" ? "SettingsPage.qml" : "AddTopicPage.qml"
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
