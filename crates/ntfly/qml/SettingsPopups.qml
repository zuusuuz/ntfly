import QtQuick
import io.github.zuusuuz.ntfly

/// Settings: popups, and which messages have none.
Column {
    id: page
    spacing: 36
    readonly property var priorities: ["Any priority", "Low and higher", "Default and higher", "High and higher", "Only urgent"]
    readonly property var stays: [{ value: 0, name: "Never" }, ...priorities.map((name, i) => ({ value: i + 1, name: name })).reverse()]
    Section {
        name: "Popups"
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
            help: "Popups below this priority are silent."
            Select {
                choices: page.priorities.map((name, i) => ({ value: i + 1, name: name }))
                value: App.popups.sound_priority
                onPicked: (value) => App.savePopups({ sound_priority: value })
            }
        }
        Setting {
            name: "Minimum priority"
            help: "Messages below this priority show no popup. Each topic can have a higher minimum of its own."
            Select {
                choices: page.priorities.map((name, i) => ({ value: i + 1, name: name }))
                value: App.popups.min_priority
                onPicked: (value) => App.savePopups({ min_priority: value })
            }
        }
        Setting {
            name: "Keep popups on screen"
            help: "Popups from this priority on stay until you close them. Each topic can have a setting of its own." + (Qt.platform.os === "windows" ? "" : " GNOME keeps only urgent popups on screen, and Plasma always keeps those.")
            Select {
                choices: page.stays
                value: App.popups.stay_priority
                onPicked: (value) => App.savePopups({ stay_priority: value })
            }
        }
        Setting {
            name: "Format markdown in popups"
            help: "“When marked as such” formats only messages that the sender marked as markdown."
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
            help: "Popups then only say which topic has a new message."
            value: App.popups.hide_text
            onFlipped: (on) => App.savePopups({ hide_text: on })
        }
        Toggle {
            width: parent.width
            implicitHeight: 44
            text: "Snooze button on popups"
            help: "The button makes a popup come back in 15 minutes, in an hour or in the morning."
            value: App.popups.snooze
            onFlipped: (on) => App.savePopups({ snooze: on })
        }
    }

    Section {
        name: "Login codes (2FA)"
        Toggle {
            width: parent.width
            implicitHeight: 44
            text: "Copy button on popups"
            help: "When a message contains a login code, the popup gets a button that copies the code."
            value: App.codes.copy
            onFlipped: (on) => App.saveCodes({ copy: on })
        }
        Setting {
            id: codes
            readonly property var times: [0, 1, 2, 5, 10, 15, 30, 60]
            name: "Delete messages with login codes"
            help: App.codes.delete_after === 0 ? "Messages with login codes are kept like all others."
                : `New messages with a login code are permanently deleted ${App.spanText(App.codes.delete_after)} after they arrive, except pinned ones.`
            Select {
                choices: (codes.times.includes(App.codes.delete_after) ? codes.times : [...codes.times, App.codes.delete_after])
                    .map((minutes) => ({ value: minutes, name: minutes === 0 ? "Never" : `After ${App.spanText(minutes)}` }))
                value: App.codes.delete_after
                onPicked: (value) => App.saveCodes({ delete_after: value })
            }
        }
    }

    Section {
        name: "Quiet hours"
        Toggle {
            width: parent.width
            implicitHeight: 44
            text: "Keep popups away at certain hours"
            help: "During these hours, messages still arrive and wait for you in the window."
            value: App.quiet.on
            onFlipped: (on) => App.saveQuiet({ on: on })
        }
        Setting {
            visible: App.quiet.on
            name: "Every day"
            Select {
                width: 118
                choices: App.halfHours(App.quiet.from)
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
                choices: App.halfHours(App.quiet.to)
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
                choices: [{ value: false, name: "Show no popup" }, { value: true, name: "Show the popup without a sound" }]
                value: App.quiet.silent
                onPicked: (value) => App.saveQuiet({ silent: value })
            }
        }
    }

    Section {
        name: "Keyword rules"
        RuleForm { width: parent.width }
    }
}
