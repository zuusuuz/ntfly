import QtQuick
import QtQuick.Dialogs
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly
import "qrc:/ntfly/themes.js" as Themes

Flickable {
    id: page

    contentHeight: column.height + 68
    clip: true
    boundsBehavior: Flickable.StopAtBounds
    T.ScrollBar.vertical: ScrollBar {}

    component Words: Text {
        color: Theme.card.text
        font.family: Theme.font
        font.pixelSize: Theme.textSize
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
    }
    component Section: Column {
        property string name
        default property alias content: inner.data
        width: parent.width
        spacing: 12
        Text {
            text: parent.name
            color: Theme.page.text
            font.family: Theme.font
            font.pixelSize: 17
            font.weight: Font.DemiBold
            Accessible.role: Accessible.Heading
        }
        Card {
            width: parent.width
            height: inner.height + 36
            Column {
                id: inner
                x: 18
                y: 18
                width: parent.width - 36
                spacing: 20
            }
        }
    }

    Column {
        id: column
        x: Math.max(24, (page.width - width) / 2)
        y: 28
        width: Math.min(720, page.width - 48)
        spacing: 36

        Section {
            name: "Appearance"

            Toggle {
                width: parent.width
                implicitHeight: 44
                text: "Match my desktop"
                help: `You are on ${Themes.DESKTOP_NAMES[Theme.desktop]}, so this uses ${Themes.THEMES[Theme.desktopTheme].name} `
                    + "and follows its light or dark setting."
                value: Theme.automatic
                onFlipped: (on) => {
                    App.setPref("theme", on ? "auto" : Theme.id_)
                    if (on) App.setPref("mode", "system")
                }
            }
            Grid {
                id: themes
                width: parent.width
                columns: Math.max(2, Math.floor((width + 10) / 106))
                spacing: 10
                Repeater {
                    model: Themes.IDS
                    T.AbstractButton {
                        id: choice
                        required property string modelData
                        readonly property var colors: Themes.palette(modelData, Theme.mode, App.prefs.own[`${modelData}-${Theme.mode}`] ?? {})
                        readonly property int corner: Math.min(7, Themes.THEMES[modelData].rc)
                        readonly property bool picked: Theme.id_ === modelData
                        width: Math.floor((themes.width - 10 * (themes.columns - 1)) / themes.columns)
                        height: 100
                        hoverEnabled: true
                        focusPolicy: Qt.TabFocus
                        Accessible.name: Themes.THEMES[modelData].name
                        Accessible.role: Accessible.RadioButton
                        Accessible.checked: picked
                        onClicked: App.setPref("theme", modelData)
                        background: Rectangle {
                            radius: Theme.r
                            color: choice.hovered ? Theme.card.soft : "transparent"
                            border.width: 2
                            border.color: choice.picked ? Theme.accent : choice.visualFocus ? Theme.card.muted : "transparent"
                        }
                        contentItem: Item {
                            Rectangle {
                                x: 6
                                y: 6
                                width: parent.width - 12
                                height: 60
                                color: choice.colors.bg
                                Rectangle { width: parent.width * 0.3; height: parent.height; color: choice.colors.side }
                                Rectangle {
                                    x: parent.width * 0.3 + 7
                                    y: 22
                                    width: parent.width * 0.7 - 14
                                    height: 14
                                    radius: choice.corner
                                    color: choice.colors.card
                                }
                                Rectangle {
                                    x: parent.width * 0.3 + 7
                                    y: 41
                                    width: parent.width * 0.3
                                    height: 12
                                    radius: Math.min(6, choice.corner)
                                    color: choice.colors.accent
                                }
                                Rectangle { anchors.fill: parent; color: "transparent"; border.color: Theme.card.line }
                            }
                            Words {
                                x: 8
                                y: 72
                                width: parent.width - 12
                                text: Themes.THEMES[choice.modelData].name
                                wrapMode: Text.NoWrap
                                elide: Text.ElideRight
                            }
                        }
                    }
                }
            }
            Segments {
                width: parent.width
                implicitHeight: 40
                choices: [{ value: "system", name: "System" }, { value: "light", name: "Light" }, { value: "dark", name: "Dark" }]
                value: App.prefs.mode
                onPicked: (value) => App.setPref("mode", value)
            }
            Column {
                width: parent.width
                spacing: 10
                Item {
                    width: parent.width
                    height: Theme.control
                    Words {
                        anchors.verticalCenter: parent.verticalCenter
                        text: "Colours"
                        font.weight: Font.DemiBold
                    }
                    Btn {
                        anchors.right: parent.right
                        text: "Reset colours"
                        enabled: Object.keys(Theme.own).length > 0
                        onClicked: App.resetColors()
                    }
                }
                Grid {
                    id: colours
                    width: parent.width
                    columns: Math.max(1, Math.floor(width / 200))
                    rowSpacing: 4
                    Repeater {
                        model: [["accent", "Accent"], ["bg", "Background"], ["side", "Sidebar"], ["head", "Header"], ["card", "Messages"], ["hot", "Urgent"]]
                        T.AbstractButton {
                            id: colour
                            required property var modelData
                            width: Math.floor(colours.width / colours.columns)
                            height: 44
                            focusPolicy: Qt.TabFocus
                            Accessible.name: `${modelData[1]} colour`
                            onClicked: {
                                picker.key = modelData[0]
                                picker.selectedColor = swatch.color
                                picker.open()
                            }
                            contentItem: Item {
                                Rectangle {
                                    id: swatch
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 44
                                    height: 32
                                    radius: Math.min(Theme.r, 8)
                                    color: Themes.palette(Theme.id_, Theme.mode, Theme.own)[colour.modelData[0]]
                                    border.width: colour.visualFocus ? 2 : 1
                                    border.color: colour.visualFocus ? Theme.accent : Theme.card.muted
                                }
                                Words {
                                    x: 56
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: colour.modelData[1]
                                }
                            }
                        }
                    }
                }
                Words {
                    width: parent.width
                    text: "Text adjusts by itself to stay readable on the colours you pick."
                    color: Theme.card.muted
                    font.pixelSize: Theme.smallSize
                }
            }
            ColorDialog {
                id: picker
                property string key
                title: "Pick a colour"
                onAccepted: App.setColor(key, selectedColor.toString().slice(-6).padStart(7, "#"))
            }
        }

        Section {
            name: "Servers"

            Words {
                visible: App.servers.length === 0
                text: "None yet. Add a topic to start."
            }
            Repeater {
                model: App.servers
                Column {
                    id: entry
                    required property var modelData
                    readonly property var server: modelData.server
                    property bool editing: false
                    property bool sure: false
                    property string problem
                    width: parent.width
                    spacing: 10

                    Row {
                        width: parent.width
                        spacing: 8
                        Column {
                            width: parent.width - edit.width - remove.width - 16
                            Words {
                                width: parent.width
                                text: entry.server.url
                                font.weight: Font.DemiBold
                                elide: Text.ElideRight
                                wrapMode: Text.NoWrap
                            }
                            Words {
                                width: parent.width
                                text: entry.modelData.topics.length === 0 ? "No topics"
                                    : !entry.modelData.problem ? "Connected"
                                    : entry.modelData.problem === "connecting" ? "Connecting…" : entry.modelData.problem
                                color: Theme.card.muted
                                font.pixelSize: Theme.smallSize
                            }
                        }
                        Btn {
                            id: edit
                            text: entry.editing ? "Close" : "Edit"
                            onClicked: entry.editing = !entry.editing
                        }
                        Btn {
                            id: remove
                            text: entry.sure ? "Remove with all messages?" : "Remove"
                            ink: entry.sure ? Theme.colors.hot : Theme.card.text
                            onClicked: entry.sure ? App.ask({ do: "remove_server", url: entry.server.url }) : entry.sure = true
                            onHoveredChanged: if (!hovered) entry.sure = false
                        }
                    }

                    Loader {
                        id: formLoader
                        active: entry.editing
                        visible: active
                        width: parent.width
                        sourceComponent: Column {
                            spacing: 12
                            ServerForm {
                                id: form
                                width: parent.width
                                server: entry.server
                            }
                            Btn {
                                text: "Save"
                                primary: form.complete
                                enabled: form.complete
                                onClicked: App.saveServer(form.value(), form.secretText, (ok, why) => {
                                    entry.problem = ok ? "" : why
                                    if (ok) entry.editing = false
                                })
                            }
                        }
                    }
                    Words {
                        visible: text !== ""
                        width: parent.width
                        text: entry.problem
                        color: Theme.colors.hot
                    }

                    Repeater {
                        model: entry.modelData.topics
                        Item {
                            id: topic
                            required property var modelData
                            property bool sure: false
                            property bool naming: false
                            function save(change) {
                                App.changeTopic(entry.server.url, modelData, change)
                            }
                            width: entry.width
                            height: 44
                            Rectangle { width: parent.width; height: 1; color: Theme.card.line }
                            Words {
                                anchors.verticalCenter: parent.verticalCenter
                                visible: !topic.naming
                                width: parent.width - buttons.width - 12
                                text: topic.modelData.display_name ? `${topic.modelData.display_name} (${topic.modelData.name})` : topic.modelData.name
                                elide: Text.ElideRight
                                wrapMode: Text.NoWrap
                            }
                            Field {
                                id: friendly
                                visible: topic.naming
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width - buttons.width - 12
                                implicitHeight: 34
                                placeholderText: topic.modelData.name
                                Keys.onEscapePressed: topic.naming = false
                                onAccepted: { topic.save({ display_name: text.trim() }); topic.naming = false }
                            }
                            Row {
                                id: buttons
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 4
                                Btn {
                                    plain: true
                                    pad: 10
                                    text: topic.naming ? "Save" : "Rename"
                                    onClicked: {
                                        if (topic.naming) return friendly.accepted()
                                        friendly.text = topic.modelData.display_name ?? ""
                                        topic.naming = true
                                        friendly.forceActiveFocus()
                                    }
                                }
                                Btn {
                                    readonly property int least: topic.modelData.min_priority
                                    plain: true
                                    pad: 10
                                    text: ["", "All popups", "Popups from low", "Popups from default", "Popups from high", "Only urgent popups"][least]
                                    enabled: !topic.modelData.muted
                                    tip: "The lowest priority that shows a popup"
                                    onClicked: topic.save({ min_priority: least % 5 + 1 })
                                }
                                Btn {
                                    plain: true
                                    pad: 10
                                    text: topic.modelData.muted ? "Unmute" : "Mute"
                                    onClicked: topic.save({ muted: !topic.modelData.muted })
                                }
                                Btn {
                                    plain: true
                                    pad: 10
                                    text: topic.sure ? "Really?" : "Remove"
                                    ink: topic.sure ? Theme.colors.hot : Theme.card.text
                                    onClicked: topic.sure ? App.ask({ do: "remove_topic", server: entry.server.url, topic: topic.modelData.name }) : topic.sure = true
                                    onHoveredChanged: if (!hovered) topic.sure = false
                                }
                            }
                        }
                    }
                }
            }
            Btn {
                text: "Add topic or server"
                onClicked: App.view = "add"
            }
        }

        Section {
            name: "ntfy account"
            Row {
                width: parent.width
                spacing: 14
                Words {
                    width: parent.width - account.width - 14
                    text: "Manage reserved topics, tokens and billing on the ntfy website. This app never sees those details."
                }
                Btn {
                    id: account
                    text: "Open account page"
                    onClicked: Qt.openUrlExternally("https://ntfy.sh/account")
                }
            }
        }

        Section {
            id: giphy
            name: "GIFs"
            Component.onCompleted: {
                if (App.setting !== "giphy") return
                App.setting = ""
                // The page has its full height only a moment later.
                Qt.callLater(() => {
                    page.contentY = Math.max(0, Math.min(giphy.y, page.contentHeight - page.height))
                    key.forceActiveFocus()
                })
            }
            Column {
                width: parent.width
                spacing: 10
                Words {
                    width: parent.width
                    text: "The GIF button searches Giphy with a key of your own. Giphy sees your searches and your internet address. The key is kept in your keyring."
                }
                Row {
                    width: parent.width
                    spacing: 10
                    Field {
                        id: key
                        width: parent.width - saveKey.width - 10
                        echoMode: TextInput.Password
                        placeholderText: App.hasGiphyKey ? "A key is saved" : "Giphy API key"
                        onAccepted: if (text.trim() !== "") saveKey.save(text.trim())
                    }
                    Btn {
                        id: saveKey
                        property string problem
                        readonly property bool removes: App.hasGiphyKey && key.text.trim() === ""
                        text: removes ? "Remove key" : "Save key"
                        enabled: removes || key.text.trim() !== ""
                        onClicked: save(key.text.trim())
                        function save(value) {
                            App.saveGiphyKey(value, (ok, why) => {
                                problem = ok ? "" : why
                                if (ok) key.clear()
                            })
                        }
                    }
                }
                Words {
                    visible: text !== ""
                    width: parent.width
                    text: saveKey.problem
                    color: Theme.colors.hot
                }
                Btn {
                    text: "Get a free key"
                    onClicked: Qt.openUrlExternally("https://developers.giphy.com/dashboard/")
                }
            }
        }

        Section {
            name: "Notifications and background"
            Labelled {
                width: parent.width
                name: "Format markdown in popups"
                Segments {
                    width: parent.width
                    choices: [{ value: "auto", name: "When marked" }, { value: "always", name: "Always" }, { value: "never", name: "Never" }]
                    value: App.popups.markdown
                    onPicked: (value) => App.ask({ do: "save_popups", popups: Object.assign({}, App.popups, { markdown: value }) })
                }
            }
            Toggle {
                width: parent.width
                implicitHeight: 44
                text: "Play a sound for high and urgent messages"
                help: "On desktops that support it."
                value: App.popups.sound
                onFlipped: (on) => App.ask({ do: "save_popups", popups: Object.assign({}, App.popups, { sound: on }) })
            }
            Toggle {
                width: parent.width
                implicitHeight: 44
                text: "Keep running in the tray"
                help: "Closing the window frees its memory, and popups keep coming."
                value: App.prefs.tray
                onFlipped: (on) => App.setPref("tray", on)
            }
            Toggle {
                id: login
                property string problem
                width: parent.width
                implicitHeight: 44
                text: "Start when you log in"
                help: problem !== "" ? problem : "Starts in the tray, without the window."
                value: App.startsAtLogin
                onFlipped: (on) => App.ask({ do: "start_at_login", on: on }, (ok, why) => { problem = ok ? "" : `This did not work: ${why}` })
            }
        }
    }
}
