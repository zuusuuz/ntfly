import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly
import "qrc:/ntfly/themes.js" as Themes

Page {
    id: page

    readonly property date example: new Date(new Date().getFullYear(), 3, 26, 14, 30)
    /// Every half hour, and the time that is set if it is another one.
    function hours(set) {
        const all = Array.from({ length: 48 }, (_, i) => `${String(Math.floor(i / 2)).padStart(2, "0")}:${i % 2 ? "30" : "00"}`)
        if (!all.includes(set)) all.push(set)
        return all.sort().map((time) => ({ value: time, name: App.clockOf(Number(time.split(":")[0]) * 60 + Number(time.split(":")[1])) }))
    }
    readonly property var priorities: ["Any priority", "Low and higher", "Default and higher", "High and higher", "Only urgent"]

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
                App.setPref("theme", on ? "auto" : Theme.name)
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
                    readonly property var colors: Themes.palette(modelData, Theme.mode, App.prefs.kde ? Themes.fromDesktop(modelData, Theme.mode, Theme.kde) : {}, App.prefs.own[`${modelData}-${Theme.mode}`] ?? {})
                    readonly property int corner: Math.min(7, Themes.THEMES[modelData].rc)
                    readonly property bool picked: Theme.name === modelData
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
                        // A small picture of the window.
                        Rectangle {
                            x: 6
                            y: 6
                            width: parent.width - 12
                            height: 60
                            radius: Math.min(6, Theme.r)
                            color: choice.colors.side
                            border.color: Theme.card.line
                            Rectangle {
                                x: Math.round(parent.width * 0.3)
                                y: 1
                                width: parent.width - x - 1
                                height: parent.height - 2
                                radius: Math.max(0, parent.radius - 1)
                                color: choice.colors.bg
                                // Its left corners belong to the sidebar's edge.
                                Rectangle { width: 6; height: parent.height; color: parent.color }
                                Rectangle {
                                    x: 7
                                    y: 21
                                    width: parent.width - 14
                                    height: 14
                                    radius: choice.corner
                                    color: choice.colors.card
                                    border.color: choice.colors.line
                                    border.width: Themes.THEMES[choice.modelData].cardLine ? 1 : 0
                                }
                                Rectangle {
                                    x: 7
                                    y: 40
                                    width: Math.round(parent.width * 0.45)
                                    height: 12
                                    radius: Math.min(6, choice.corner)
                                    color: choice.colors.accent
                                }
                            }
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
                            const at = colour.mapToItem(picker.parent, 0, colour.height)
                            picker.x = at.x
                            picker.y = at.y
                            picker.show(swatch.color)
                        }
                        contentItem: Item {
                            Rectangle {
                                id: swatch
                                anchors.verticalCenter: parent.verticalCenter
                                width: 44
                                height: 32
                                radius: Math.min(Theme.r, 8)
                                color: Themes.palette(Theme.name, Theme.mode, Theme.given, Theme.own)[colour.modelData[0]]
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
        Toggle {
            visible: Theme.desktop === "kde" && Themes.takesDesktopColors(Theme.name)
            width: parent.width
            implicitHeight: 44
            text: "Use my desktop's colours"
            help: Object.keys(Theme.given).length > 0 || !App.prefs.kde
                ? "Takes them from KDE's settings, so that the window matches its title bar."
                : `Your desktop's colours are not ${Theme.mode}, so these are the theme's own.`
            value: App.prefs.kde
            onFlipped: (on) => App.setPref("kde", on)
        }
        Setting {
            name: "Date format"
            Select {
                choices: [
                    { value: "", name: "System default", detail: App.dateText(page.example, "") },
                    ...["d/M/yy", "dd/MM/yyyy", "M/d/yy", "MM/dd/yyyy", "yyyy-MM-dd", "d MMM yyyy", "dd.MM.yyyy"]
                        .map((format) => ({ value: format, name: App.dateText(page.example, format) }))
                ]
                value: App.prefs.date
                onPicked: (value) => App.setPref("date", value)
            }
        }
        Setting {
            name: "Time format"
            Select {
                choices: [
                    { value: "", name: "System default", detail: App.clockText(page.example, "") },
                    { value: "h:mm ap", name: "12 hours", detail: App.clockText(page.example, "h:mm ap") },
                    { value: "HH:mm", name: "24 hours", detail: App.clockText(page.example, "HH:mm") }
                ]
                value: App.prefs.time
                onPicked: (value) => App.setPref("time", value)
            }
        }
        Setting {
            name: "Date beside the time"
            help: "The time is at the top right of every message."
            Select {
                choices: [{ value: "older", name: "For older messages" }, { value: "always", name: "Always" }, { value: "never", name: "Never" }]
                value: App.prefs.dates
                onPicked: (value) => App.setPref("dates", value)
            }
        }
        ColorPicker {
            id: picker
            property string key
            parent: T.Overlay.overlay
            onPicked: (color) => App.setColor(key, color)
        }
    }

    Section {
        name: "Notifications"
        Setting {
            name: "Notification sound"
            help: App.popups.sound === "none" ? "Popups make no sound." : "Plays when a popup appears."
            SoundPicker {
                value: App.popups.sound
                onPicked: (value) => App.savePopups({ sound: value })
            }
        }
        Setting {
            visible: App.popups.sound !== "none"
            name: "Sound from priority"
            help: "Popups below it are silent."
            Select {
                choices: page.priorities.map((name, i) => ({ value: i + 1, name: name }))
                value: App.popups.sound_priority
                onPicked: (value) => App.savePopups({ sound_priority: value })
            }
        }
        Setting {
            name: "Minimum priority"
            help: "Messages below it show no popup. Each topic can be stricter."
            Select {
                choices: page.priorities.map((name, i) => ({ value: i + 1, name: name }))
                value: App.popups.min_priority
                onPicked: (value) => App.savePopups({ min_priority: value })
            }
        }
        Setting {
            name: "Format markdown in popups"
            Select {
                choices: [{ value: "auto", name: "When marked as such" }, { value: "always", name: "Always" }, { value: "never", name: "Never" }]
                value: App.popups.markdown
                onPicked: (value) => App.savePopups({ markdown: value })
            }
        }
        Toggle {
            width: parent.width
            implicitHeight: 44
            text: "Hide the text in popups"
            help: "They only say which topic has a new message."
            value: App.popups.hide_text
            onFlipped: (on) => App.savePopups({ hide_text: on })
        }
    }

    Section {
        name: "Quiet hours"
        Toggle {
            width: parent.width
            implicitHeight: 44
            text: "Keep popups away at certain hours"
            help: "Messages still arrive and wait for you here."
            value: App.quiet.on
            onFlipped: (on) => App.saveQuiet({ on: on })
        }
        Setting {
            visible: App.quiet.on
            name: "Every day"
            Select {
                width: 118
                choices: page.hours(App.quiet.from)
                value: App.quiet.from
                onPicked: (value) => App.saveQuiet({ from: value })
            }
            Words {
                height: parent.height
                verticalAlignment: Text.AlignVCenter
                text: "to"
            }
            Select {
                width: 118
                choices: page.hours(App.quiet.to)
                value: App.quiet.to
                onPicked: (value) => App.saveQuiet({ to: value })
            }
        }
        Setting {
            visible: App.quiet.on
            name: "Still let through"
            Select {
                choices: [{ value: 5, name: "Urgent messages" }, { value: 4, name: "High and urgent messages" }, { value: 6, name: "Nothing" }]
                value: App.quiet.priority
                onPicked: (value) => App.saveQuiet({ priority: value })
            }
        }
        Setting {
            visible: App.quiet.on
            name: "All others"
            Select {
                choices: [{ value: false, name: "Show no popup" }, { value: true, name: "Show it without a sound" }]
                value: App.quiet.silent
                onPicked: (value) => App.saveQuiet({ silent: value })
            }
        }
    }

    Section {
        name: "Keyword rules"
        RuleForm { width: parent.width }
    }

    Section {
        name: "Messages"
        Setting {
            name: "Order"
            Select {
                choices: [{ value: "up", name: "Latest at the bottom" }, { value: "down", name: "Latest at the top" }]
                value: App.prefs.order
                onPicked: (value) => App.setPref("order", value)
            }
        }
        Toggle {
            width: parent.width
            implicitHeight: 44
            text: "Group by day"
            help: "Shows the date above the messages of each day."
            value: App.prefs.days
            onFlipped: (on) => App.setPref("days", on)
        }
        Setting {
            id: keep
            readonly property var times: [[0, "Never"], [3, "After 3 hours"], [24, "After one day"], [168, "After one week"],
                [720, "After one month"], [2160, "After three months"], [8760, "After one year"]]
            readonly property int hours: App.history.days * 24 + (App.history.hours ?? 0)
            name: "Delete notifications"
            help: hours === 0 ? "They are kept until you delete them." : "Older ones are removed for good."
            Select {
                choices: (keep.times.some((t) => t[0] === keep.hours) ? keep.times : [...keep.times, [keep.hours, `After ${App.history.days} days`]])
                    .map((t) => ({ value: t[0], name: t[1] }))
                value: keep.hours
                onPicked: (value) => {
                    const save = () => App.saveHistory({ days: Math.floor(value / 24), hours: value % 24 })
                    if (value === 0 || keep.hours !== 0 && value > keep.hours) return save()
                    App.confirm({
                        title: "Delete older messages now?", yes: "Delete", run: save,
                        text: `Messages are then removed ${keep.times.find((t) => t[0] === value)[1].toLowerCase()}, starting with those that are already older.`
                    })
                }
            }
        }
        Setting {
            name: "Empty the deleted ones"
            help: "How long you can bring back what you deleted."
            Select {
                choices: [[1, "After one day"], [7, "After one week"], [30, "After one month"], [90, "After three months"], [0, "Never"]]
                    .map((t) => ({ value: t[0], name: t[1] }))
                value: App.history.deleted_days
                onPicked: (value) => App.saveHistory({ deleted_days: value })
            }
        }
        Toggle {
            width: parent.width
            implicitHeight: 44
            text: "Load images from other servers"
            help: "They then learn that you read the message, and your internet address. Images on your ntfy server always load."
            value: App.prefs.elsewhere
            onFlipped: (on) => App.setPref("elsewhere", on)
        }
        Setting {
            name: "Enter key while writing"
            Select {
                choices: [{ value: "send", name: "Sends the message" }, { value: "line", name: "Starts a new line" }]
                value: App.prefs.enter
                onPicked: (value) => App.setPref("enter", value)
            }
        }
    }

    Section {
        name: "Servers and logins"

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
                        text: entry.editing ? "Close" : entry.server.auth === "none" ? "Add login" : "Edit login"
                        onClicked: entry.editing = !entry.editing
                    }
                    Btn {
                        id: remove
                        text: "Remove"
                        onClicked: App.confirm({
                            title: `Remove ${entry.server.url}?`, yes: "Remove",
                            text: "Its topics, their messages and the saved login are removed for good.",
                            run: () => App.ask({ do: "remove_server", url: entry.server.url })
                        })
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
                        width: entry.width
                        height: 44
                        Rectangle { width: parent.width; height: 1; color: Theme.card.line }
                        Words {
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - options.width - 12
                            text: (topic.modelData.display_name ? `${topic.modelData.display_name} (${topic.modelData.name})` : topic.modelData.name)
                                + (topic.modelData.quiet ? "  ·  Muted" : "")
                            elide: Text.ElideRight
                            wrapMode: Text.NoWrap
                        }
                        Btn {
                            id: options
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            plain: true
                            text: "Options"
                            onClicked: App.showOptions(entry.server.url, topic.modelData.name)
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
        name: "Accounts"
        SignIn { width: parent.width }
        Setting {
            name: "Manage your ntfy.sh account"
            help: "Reserved topics, changing your password and billing are on the ntfy website."
            Btn {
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
        name: "Background"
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
        Toggle {
            id: files
            property string problem
            width: parent.width
            implicitHeight: 44
            text: "“Send with Ntfly” in the file manager"
            help: problem !== "" ? problem : "Right-click a file in Dolphin, Nemo, Files (under Scripts) or Thunar (under Send To)."
            value: App.sendsFromFiles
            onFlipped: (on) => App.ask({ do: "send_from_files", on: on }, (ok, why) => { problem = ok ? "" : `This did not work: ${why}` })
        }
    }
}
