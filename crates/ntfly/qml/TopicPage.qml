import QtQuick
import io.github.zuusuuz.ntfly
import "qrc:/ntfly/themes.js" as Themes

/// Everything that can be set for a single topic.
Page {
    id: page

    readonly property string server: App.optionsOf?.server ?? ""
    readonly property var topic: App.findTopic(server, App.optionsOf?.topic) ?? ({ name: "", min_priority: 1 })
    readonly property var look: App.topicLook(server, topic.name)
    readonly property var priorities: ["Any priority", "Low and higher", "Default and higher", "High and higher", "Only urgent"]

    function change(what) {
        App.changeTopic(server, topic, what)
    }
    function fill() {
        name.text = App.optionsOf?.topic ?? ""
        // Just after a rename, the list of topics does not have the new name yet.
        if (topic.name !== "") label.text = topic.display_name ?? ""
    }
    Component.onCompleted: start()
    function start() {
        fill()
        if (App.optionsAt === "icon") toIcon.start()
        const field = { label: label, name: name }[App.optionsAt]
        if (!field) return
        field.forceActiveFocus()
        field.selectAll()
    }
    Timer {
        id: toIcon
        // The page finds its full height a moment after it opens.
        interval: 30
        onTriggered: page.contentY = Math.max(0, Math.min(iconSection.y, page.contentHeight - page.height))
    }
    Connections {
        target: App
        function onOptionsOfChanged() { page.start() }
    }

    Section {
        name: "Topic"
        Labelled {
            width: parent.width
            name: "Friendly name"
            help: "What this topic is called here and in popups."
            Field {
                id: label
                width: parent.width
                placeholderText: page.topic.name
                onAccepted: save.clicked()
            }
        }
        Labelled {
            width: parent.width
            name: "Topic"
            help: `On ${page.server}. With another topic, the messages you have move along, and new ones come from there.`
            Field {
                id: name
                width: parent.width
                maximumLength: 64
                onAccepted: save.clicked()
            }
        }
        Words {
            visible: text !== ""
            width: parent.width
            text: save.problem
            color: Theme.colors.hot
        }
        Row {
            spacing: 8
            Btn {
                id: save
                property string problem
                readonly property bool changed: label.text.trim() !== (page.topic.display_name ?? "") || name.text.trim() !== page.topic.name
                readonly property bool valid: /^[A-Za-z0-9_-]{1,64}$/.test(name.text.trim())
                text: "Save"
                pad: 18
                primary: enabled
                enabled: changed && valid
                weight: Font.DemiBold
                onClicked: if (enabled) App.renameTopic(page.server, page.topic, name.text.trim(), label.text.trim(), (ok, why) => {
                    problem = ok ? "" : why
                    if (ok) App.say("Saved")
                })
            }
            Btn {
                text: "Send test notification"
                onClicked: App.sendTest(page.server, page.topic.name)
            }
        }
    }

    Section {
        name: "Notifications"
        Toggle {
            width: parent.width
            implicitHeight: 44
            text: "Mute"
            help: page.topic.quiet && !page.topic.muted ? `Until ${App.momentText(page.topic.muted_until)}` : "Messages still arrive, but without popups."
            value: page.topic.quiet === true
            onFlipped: (on) => App.mute(page.server, page.topic, on ? undefined : 0)
        }
        Setting {
            name: "Mute for a while"
            Repeater {
                model: [["1 hour", 3600], ["8 hours", 28800], ["1 day", 86400]]
                Btn {
                    required property var modelData
                    text: modelData[0]
                    onClicked: App.mute(page.server, page.topic, modelData[1])
                }
            }
            Btn {
                text: "Custom…"
                onClicked: App.askToMute(page.server, page.topic.name)
            }
        }
        Setting {
            name: "Minimum priority"
            help: App.popups.min_priority > page.topic.min_priority
                ? `The settings for all topics show only: ${page.priorities[App.popups.min_priority - 1].toLowerCase()}.`
                : "Messages below it show no popup."
            Select {
                choices: page.priorities.map((name, i) => ({ value: i + 1, name: name }))
                value: page.topic.min_priority
                onPicked: (value) => page.change({ min_priority: value })
            }
        }
        Setting {
            name: "Sound"
            SoundPicker {
                first: [{ value: "", name: "Like other topics" }]
                otherwise: App.popups.sound
                value: page.topic.sound ?? ""
                onPicked: (value) => page.change({ sound: value })
            }
        }
    }

    Section {
        id: iconSection
        name: "Icon"
        IconPicker {
            width: parent.width
            server: page.server
            topic: page.topic
            onPicked: (server, topic, change) => App.changeTopic(server, topic, change)
        }
    }

    Section {
        name: "Look"
        Setting {
            name: "Theme"
            help: "For this topic's messages and reply bar."
            Select {
                choices: [{ value: "", name: "Like the window" }, ...Themes.IDS.map((id) => ({ value: id, name: Themes.THEMES[id].name }))]
                value: page.look.theme
                onPicked: (value) => App.setTopicLook(page.server, page.topic.name, { theme: value, mode: page.look.mode })
            }
        }
        Segments {
            width: parent.width
            choices: [{ value: "", name: "Like the window" }, { value: "light", name: "Light" }, { value: "dark", name: "Dark" }]
            value: page.look.mode
            onPicked: (value) => App.setTopicLook(page.server, page.topic.name, { theme: page.look.theme, mode: value })
        }
    }

    Section {
        name: "Messages"
        Flow {
            width: parent.width
            spacing: 8
            Btn {
                text: "Delete all messages"
                ink: Theme.colors.hot
                onClicked: App.askToDeleteAll(page.server, page.topic.name)
            }
            Btn {
                text: "Unsubscribe"
                ink: Theme.colors.hot
                onClicked: App.askToLeave(page.server, page.topic.name)
            }
        }
    }
}
