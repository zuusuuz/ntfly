import QtQuick
import io.github.zuusuuz.ntfly

/// Settings: popups, and which messages have none.
Column {
    id: page
    spacing: 36
    readonly property var priorities: ["Any priority", "Low and higher", "Default and higher", "High and higher", "Only urgent"]
    /// Every half hour, and the time that is set if it is another one.
    function hours(set) {
        const all = Array.from({ length: 48 }, (_, i) => `${String(Math.floor(i / 2)).padStart(2, "0")}:${i % 2 ? "30" : "00"}`)
        if (!all.includes(set)) all.push(set)
        return all.sort().map((time) => ({ value: time, name: App.clockOf(Number(time.split(":")[0]) * 60 + Number(time.split(":")[1])) }))
    }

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
}
