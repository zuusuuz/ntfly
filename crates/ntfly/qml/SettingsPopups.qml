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
        name: "Warnings"
        Setting {
            id: offline
            readonly property var times: [0, 1, 5, 10, 30, 60]
            /// The background service leaves it out while nobody has changed it.
            readonly property int minutes: App.popups.warn_offline ?? 10
            name: "When a server cannot be reached"
            help: minutes === 0 ? "No popup. The tray icon still shows when Ntfly is not connected."
                : `A popup tells you when Ntfly has not been connected to a server for ${App.spanText(minutes)}. The tray icon shows it earlier.`
            Select {
                choices: (offline.times.includes(offline.minutes) ? offline.times : [...offline.times, offline.minutes])
                    .map((minutes) => ({ value: minutes, name: minutes === 0 ? "No popup" : `Popup after ${App.spanText(minutes)}` }))
                value: offline.minutes
                onPicked: (value) => App.savePopups({ warn_offline: value })
            }
        }
        Toggle {
            width: parent.width
            implicitHeight: 44
            text: "When messages may be missing"
            help: "A popup tells you when your computer was off or offline for longer than a server keeps its messages."
            value: App.popups.warn_missed ?? true
            onFlipped: (on) => App.savePopups({ warn_missed: on })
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
        id: schedule
        name: "Quiet hours and schedule"
        readonly property string kind: !App.quiet.on ? "never" : App.quiet.weekly ? "week" : "day"
        readonly property var days: ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]
        /// The background service leaves it out while nobody has changed it.
        readonly property var week: App.quiet.week ?? days.map((_, i) => ({ on: i < 5, from: "09:00", to: "17:00" }))
        /// Changes one day's hours, or those of all days up to another one.
        function saveDays(change, first, last) {
            App.saveQuiet({ week: week.map((hours, i) => i >= first && i <= (last ?? first) ? Object.assign({}, hours, change) : hours) })
        }
        Setting {
            name: "When popups show"
            help: schedule.kind === "never" ? "Popups show at any time of the day."
                : "At other times, messages still arrive and wait for you in the window."
            Select {
                choices: [{ value: "never", name: "At any time" }, { value: "day", name: "Outside quiet hours" }, { value: "week", name: "On a weekly schedule" }]
                value: schedule.kind
                onPicked: (value) => App.saveQuiet(value === "never" ? { on: false } : { on: true, weekly: value === "week" })
            }
        }
        Setting {
            visible: schedule.kind === "day"
            name: "Quiet hours"
            help: "The same every day."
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
        Column {
            visible: schedule.kind === "week"
            width: parent.width
            spacing: 8
            Repeater {
                model: schedule.days.length
                Item {
                    id: day
                    required property int index
                    readonly property var hours: schedule.week[index]
                    readonly property bool narrow: width < 520
                    width: parent.width
                    height: narrow && hours.on ? toggle.height + 4 + times.height : toggle.height
                    Toggle {
                        id: toggle
                        width: day.narrow ? parent.width : 190
                        height: Theme.control
                        text: schedule.days[day.index]
                        value: day.hours.on
                        onFlipped: (on) => schedule.saveDays({ on: on }, day.index)
                    }
                    Words {
                        visible: !day.hours.on
                        x: day.narrow ? parent.width - width - 60 : parent.width - width
                        height: toggle.height
                        verticalAlignment: Text.AlignVCenter
                        text: "No popups"
                        color: Theme.card.muted
                    }
                    Row {
                        id: times
                        visible: day.hours.on
                        x: day.narrow ? 0 : parent.width - width
                        y: day.narrow ? toggle.height + 4 : 0
                        spacing: 8
                        Select {
                            width: 118
                            choices: App.halfHours(day.hours.from)
                            value: day.hours.from
                            onPicked: (value) => schedule.saveDays({ from: value }, day.index)
                        }
                        Words {
                            height: parent.height
                            verticalAlignment: Text.AlignVCenter
                            text: "to"
                        }
                        Select {
                            width: 118
                            choices: App.halfHours(day.hours.to)
                            value: day.hours.to
                            onPicked: (value) => schedule.saveDays({ to: value }, day.index)
                        }
                    }
                }
            }
            Words {
                width: parent.width
                text: `An end before the start is on the next day, such as ${App.clockOf(22 * 60)} to ${App.clockOf(6 * 60)}. ${App.clockOf(0)} to ${App.clockOf(0)} is the whole day.`
                color: Theme.card.muted
                font.pixelSize: Theme.smallSize
            }
            Btn {
                text: "Use Monday's hours until Friday"
                onClicked: schedule.saveDays(schedule.week[0], 1, 4)
            }
        }
        Setting {
            visible: App.quiet.on
            name: "Show at all times"
            Select {
                choices: [{ value: 5, name: "Urgent messages" }, { value: 4, name: "High and urgent messages" }, { value: 6, name: "Nothing" }]
                value: App.quiet.priority
                onPicked: (value) => App.saveQuiet({ priority: value })
            }
        }
        Setting {
            visible: App.quiet.on
            name: schedule.kind === "week" ? "Other messages outside these hours" : "Other messages in quiet hours"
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
