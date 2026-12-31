import QtQuick
import io.github.zuusuuz.ntfly

/// Settings: how the app works.
Column {
    id: page
    spacing: 36
    readonly property date example: new Date(new Date().getFullYear(), 3, 26, 14, 30)
    /// Asks the page to scroll to a place in here.
    signal showAt(real y)

    Section {
        name: "Background"
        Toggle {
            width: parent.width
            implicitHeight: 44
            text: "Keep running in the tray"
            help: "After you close the window, popups keep coming. The closed window uses no memory."
            value: App.prefs.tray
            onFlipped: (on) => App.setPref("tray", on)
        }
        Toggle {
            id: login
            property string problem
            width: parent.width
            implicitHeight: 44
            text: "Start when you log in"
            help: problem !== "" ? problem : "Ntfly starts in the tray, without opening the window."
            value: App.startsAtLogin
            onFlipped: (on) => App.ask({ do: "start_at_login", on: on }, (ok, why) => { problem = ok ? "" : `This did not work: ${why}` })
        }
        Toggle {
            id: files
            property string problem
            width: parent.width
            implicitHeight: 44
            text: "“Send with Ntfly” in the file manager"
            help: problem !== "" ? problem : "Adds an entry to the menu you get by right-clicking a file in "
                + (Qt.platform.os === "windows" ? "File Explorer. In Windows 11, the entry is under “Show more options”."
                    : "Dolphin, Nemo, GNOME Files (under Scripts) or Thunar (under Send To).")
            value: App.sendsFromFiles
            onFlipped: (on) => App.ask({ do: "send_from_files", on: on }, (ok, why) => { problem = ok ? "" : `This did not work: ${why}` })
        }
    }

    Section {
        name: "Date and time"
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
        Toggle {
            width: parent.width
            implicitHeight: 44
            text: "Show seconds"
            help: `Such as ${App.clockText(page.example, undefined, true)}.`
            value: App.prefs.seconds
            onFlipped: (on) => App.setPref("seconds", on)
        }
        Setting {
            name: "Date beside the time"
            Select {
                choices: [{ value: "older", name: "For older messages" }, { value: "always", name: "Always" }, { value: "never", name: "Never" }]
                value: App.prefs.dates
                onPicked: (value) => App.setPref("dates", value)
            }
        }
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
            name: "Scrolling"
            help: App.prefs.scrolling === "low" ? "Uses less memory. Scrolling may stutter now and then, above all past pictures."
                : "Prepares messages before they come into view, which takes some more memory."
            Select {
                choices: [{ value: "smooth", name: "Smooth" }, { value: "low", name: "Low memory" }]
                value: App.prefs.scrolling
                onPicked: (value) => App.setPref("scrolling", value)
            }
        }
        Setting {
            id: keep
            readonly property var times: [[0, "Never"], [3, "After 3 hours"], [24, "After one day"], [168, "After one week"],
                [720, "After one month"], [2160, "After three months"], [8760, "After one year"]]
            readonly property int hours: App.history.days * 24 + (App.history.hours ?? 0)
            name: "Delete notifications"
            help: hours === 0 ? "Notifications are kept until you delete them." : "Notifications older than this are permanently deleted, except pinned ones."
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
            name: "Empty “Deleted notifications”"
            help: App.history.deleted_days === 0 ? "Deleted notifications can always be restored." : "Old deleted notifications are permanently removed after this time period."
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
            help: "Shows such images in messages and popups. Warning: the external image server may see that you have received the message and potentially see your IP address. Images on your own ntfy server always load."
            value: App.popups.elsewhere
            onFlipped: (on) => App.savePopups({ elsewhere: on })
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
        name: "PIN lock"
        Setting {
            name: "PIN for locked topics"
            help: App.lock.pin ? "The PIN only locks topics in Ntfly on this device, so that private messages don't show on screen. Topics are not locked on the server or on other devices."
                : "No PIN is set. To lock a topic, open the topic's menu in the sidebar and choose “Lock with a PIN”. The PIN only works in Ntfly on this device, not on the server or on other devices."
            Btn {
                text: App.lock.pin ? "Change PIN" : "Choose a PIN"
                onClicked: App.askPin(App.lock.pin ? "change" : "choose", () => App.say("PIN saved"))
            }
            Btn {
                visible: App.lock.pin
                text: "Remove PIN"
                onClicked: App.askPin("remove", () => App.say("The PIN was removed, and all topics are unlocked"))
            }
        }
        Setting {
            visible: App.lock.pin
            name: "Lock topics again"
            help: "Topics are also locked when you close the window, and when the computer wakes from sleep."
            Select {
                choices: [[1, "After 1 minute without use"], [5, "After 5 minutes without use"], [15, "After 15 minutes without use"],
                    [60, "After 1 hour without use"], [0, "Only when the window closes"]].map((t) => ({ value: t[0], name: t[1] }))
                value: App.lock.after
                onPicked: (value) => App.lock.open ? App.saveLock({ after: value }) : App.askPin("unlock", () => App.saveLock({ after: value }))
            }
        }
        Words {
            width: parent.width
            text: "The PIN does not encrypt messages. Someone who can open your files on this computer can still read the messages there."
            color: Theme.card.muted
            font.pixelSize: Theme.smallSize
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
                page.showAt(giphy.y)
                key.forceActiveFocus()
            })
        }
        Column {
            width: parent.width
            spacing: 10
            Words {
                width: parent.width
                text: "The GIF button searches Giphy with a key of your own. Giphy can see what you search for and your IP address. The key is stored in your system keyring."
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
}
