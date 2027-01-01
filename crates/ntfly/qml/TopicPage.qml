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
            help: "The name shown for this topic in the window and in popups."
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
            help: `The topic on ${page.server}. If you change the topic, your messages are kept, and new messages come from the new topic.`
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
            help: page.topic.quiet && !page.topic.muted ? `Until ${App.momentText(page.topic.muted_until)}` : "Messages still arrive in the window, but show no popups."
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
                : "Messages below this priority show no popup."
            Select {
                choices: page.priorities.map((name, i) => ({ value: i + 1, name: name }))
                value: page.topic.min_priority
                onPicked: (value) => page.change({ min_priority: value })
            }
        }
        Setting {
            name: "Keep popups on screen"
            help: "Popups from this priority on stay until you close them."
            Select {
                choices: [{ value: -1, name: "Like other topics" }, { value: 0, name: "Never" }, ...page.priorities.map((name, i) => ({ value: i + 1, name: name })).reverse()]
                value: page.topic.stay_priority ?? -1
                onPicked: (value) => page.change({ stay_priority: value < 0 ? null : value })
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
        name: "Pictures"
        Toggle {
            width: parent.width
            text: "Always show pictures"
            help: "Pictures load by themselves, also from other servers and your home network. Only turn this on if you trust everyone who can send to this topic: a picture's server may see your IP address and that you received the message."
            value: page.topic.always_pictures === true
            onFlipped: (on) => page.change({ always_pictures: on })
        }
    }

    Section {
        name: "PIN lock"
        Toggle {
            width: parent.width
            text: "Lock this topic with a PIN"
            help: "The PIN only locks this topic in Ntfly on this device, so that private messages don't show on screen. The topic is not locked on the server or on other devices."
            value: page.topic.locked === true
            onFlipped: (on) => on ? App.lockTopic(page.server, page.topic.name) : page.change({ locked: false })
        }
        Toggle {
            visible: page.topic.locked === true
            width: parent.width
            text: "Hide the text in popups"
            help: "Popups for this topic say “Notification received. Unlock to view.” and have a button to enter your PIN."
            value: page.topic.locked_popup_text !== true
            onFlipped: (on) => page.change({ locked_popup_text: !on })
        }
        Setting {
            visible: page.topic.locked === true
            name: "PIN"
            help: "One PIN unlocks all locked topics. You can change the PIN in Settings, under General."
            Btn {
                text: "Lock now"
                onClicked: App.ask({ do: "lock" })
            }
        }
    }

    Section {
        id: silence
        name: "Silence alert"
        readonly property int after: page.topic.silence_after ?? 0
        readonly property string by: page.topic.silence_by ?? ""
        readonly property var times: [60, 360, 720, 1440, 2880, 10080]
        Setting {
            name: "Warn me when no message comes"
            help: silence.after > 0 ? "A popup warns you when this topic has been silent for the time below."
                : silence.by !== "" ? "A popup warns you when no message has come since the same time on the day before."
                : "For topics that should send something regularly, like a backup that reports every night."
            Select {
                choices: [{ value: "never", name: "Never" }, { value: "after", name: "After some time" }, { value: "by", name: "At a time of day" }]
                value: silence.after > 0 ? "after" : silence.by !== "" ? "by" : "never"
                onPicked: (value) => page.change({ silence_after: value === "after" ? 1440 : 0, silence_by: value === "by" ? "08:00" : "" })
            }
        }
        Setting {
            visible: silence.after > 0
            name: "Time without a message"
            Select {
                choices: (silence.times.includes(silence.after) ? silence.times : [...silence.times, silence.after].sort((a, b) => a - b))
                    .map((minutes) => ({ value: minutes, name: App.spanText(minutes) }))
                value: silence.after
                onPicked: (value) => page.change({ silence_after: value })
            }
            Btn {
                text: "Custom…"
                onClicked: App.askHowLong(`Warn me when ${App.label(page.topic)} is silent for`, "Save", "", (seconds) => page.change({ silence_after: seconds / 60 }))
            }
        }
        Setting {
            visible: silence.by !== ""
            name: "Every day at"
            Select {
                width: 118
                choices: App.halfHours(silence.by)
                value: silence.by
                onPicked: (value) => page.change({ silence_by: value })
            }
        }
        Words {
            visible: (page.topic.silent_since ?? null) !== null
            width: parent.width
            text: visible ? `Nothing has come since ${App.momentText(page.topic.silent_since)}.` : ""
            color: Theme.colors.hot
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
            help: "Changes the look of this topic's messages and reply bar only."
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
