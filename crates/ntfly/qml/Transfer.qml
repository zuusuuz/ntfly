import QtQuick
import io.github.zuusuuz.ntfly

/// Writes all settings and topics to a file, with the messages if the user wants that, and reads them from one.
/// It says what will change first.
Column {
    id: page
    spacing: 20

    property string problem
    /// What came of the last export or import.
    property string result
    /// The file that is about to be imported, and what that would do. See App.previewImport.
    property string file
    property var plan: null
    property bool topics: true
    property bool settings: true
    property bool messages: true
    /// What takes a while right now.
    property string busy
    /// What the next export has in it besides the settings.
    property bool withMessages: false
    property bool withFiles: false
    /// How large that would be. See App.measureExport.
    property var size: null
    /// It shows what an import would do, for which it needs more room.
    signal planned()
    /// Where that is shown.
    readonly property real planY: review.y

    function show(ok, text) {
        busy = ""
        problem = ok ? "" : text
        result = ok ? text : ""
    }
    function count(number, one, more) {
        return `${number} ${number === 1 ? one : more}`
    }
    /// "a", "a and b" or "a, b and 5 more".
    function names(list) {
        const some = list.length > 6 ? [...list.slice(0, 5), `${list.length - 5} more`] : list
        return some.length < 2 ? some.join("") : `${some.slice(0, -1).join(", ")} and ${some[some.length - 1]}`
    }

    function measure() {
        if (!withMessages || !visible) return
        App.measureExport((ok, answer) => {
            size = ok ? answer : null
            if (ok && answer.files === 0) withFiles = false
        })
    }
    onWithMessagesChanged: measure()
    // Topics may have been locked on another tab, for example.
    onVisibleChanged: measure()

    function save() {
        const name = `ntfly-${withMessages ? "backup" : "settings"}-${App.today}.json`
        App.pickPlace("Export settings", name, (path) => {
            show(true, "")
            busy = "Exporting…"
            App.exportSettings(path, withMessages, withMessages && withFiles, (ok, left) => {
                if (!ok) return show(false, `The settings were not exported: ${left}`)
                show(true, `Exported to ${path}.` + (left.length > 0 ? ` These sound files could not be included: ${names(left)}.` : ""))
            })
        })
    }
    function open() {
        App.pickFile("Import settings", "json", (path) => {
            show(true, "")
            plan = null
            busy = "Reading the file…"
            App.previewImport(path, (ok, answer) => {
                show(ok, ok ? "" : answer)
                file = path
                plan = ok ? answer : null
                topics = ok && hasTopics
                settings = ok && hasSettings
                messages = true
                if (ok) planned()
            })
        })
    }
    function run() {
        const chosen = plan, withTopics = topics
        const go = () => {
            show(true, "")
            busy = "Importing…"
            App.importSettings(file, chosen, topics, settings, messages && hasMessages, (ok, why) => {
                if (!ok) return show(false, `Nothing was imported: ${why}`)
                plan = null
                // The page may move, because the list of servers above is a new one.
                App.say(why ? "The import is not complete" : "The import is done")
                const rest = withTopics ? page.todo(chosen) : []
                if (why) show(false, [`Not all of the message history was imported: ${why}.`, ...rest].join(" "))
                else show(true, ["The import is done.", ...rest].join(" "))
            })
        }
        if (topics && chosen.locks && !App.lock.pin) App.askPin("choose", go)
        else if (App.lock.pin && !App.lock.open) App.askPin("unlock", go)
        else go()
    }
    /// What the user has to do for servers whose logins and certificates are not in the file.
    function todo(plan) {
        const list = []
        if (plan.logins.length > 0) list.push(`Click “Edit login” above to sign in to ${names(plan.logins)}.`)
        if (plan.certificates.length > 0) list.push(`Choose the certificate for ${names(plan.certificates)} again, also under “Edit login” or “Add login”.`)
        return list
    }

    readonly property var added: plan?.topics.filter((t) => t.change === "new").map((t) => t.label) ?? []
    readonly property var changed: plan?.topics.filter((t) => t.change === "changed").map((t) => t.label) ?? []
    readonly property bool hasTopics: plan !== null && (added.length > 0 || changed.length > 0 || plan.servers.length > 0)
    readonly property bool hasSettings: plan !== null && (plan.settings || plan.rules > 0 || plan.saved > 0)
    readonly property string topicsText: !plan ? "" : !hasTopics ? "Nothing new: everything in the file is already here." : [
        plan.servers.length > 0 ? `Adds ${plan.servers.length === 1 ? "the server" : "the servers"} ${names(plan.servers)}.` : "",
        added.length > 0 ? `Adds ${count(added.length, "topic", "topics")}: ${names(added)}.` : "",
        changed.length > 0 ? `Replaces the name, icon and options of ${count(changed.length, "topic", "topics")} you already have: ${names(changed)}.` : "",
        "Your other topics stay as they are, and so do your messages and logins."
    ].filter((t) => t !== "").join("\n")
    readonly property string settingsText: !plan ? "" : !hasSettings ? "Nothing new: the settings in the file are the same as here." : [
        plan.settings ? "Replaces the settings on the tabs General, Appearance and Notifications." : "",
        plan.rules > 0 ? `Adds ${count(plan.rules, "rule", "rules")} for words in messages.` : "",
        plan.saved > 0 ? `Adds ${count(plan.saved, "saved reply", "saved replies")}.` : ""
    ].filter((t) => t !== "").join("\n")
    /// The topics that will be here after the import, and those of them that get messages.
    readonly property var places: plan?.topics.filter((t) => topics || t.change !== "new") ?? []
    readonly property var filled: places.filter((t) => fresh(t) > 0)
    function fresh(topic) {
        return topic.messages.new - (settings ? topic.messages.old_there : topic.messages.old)
    }
    function sum(list, number) {
        return list.reduce((all, topic) => all + number(topic), 0)
    }
    readonly property bool hasFiles: places.some((t) => t.messages.files > 0)
    readonly property bool hasMessages: filled.length > 0 || hasFiles
    readonly property string messagesText: {
        if (!plan) return ""
        if (!plan.messages) return "This file was exported without message history."
        const added = sum(filled, fresh), old = sum(places, (t) => t.messages.new - fresh(t))
        const left = sum(plan.topics.filter((t) => !places.includes(t)), (t) => t.messages.new)
        const h = settings && plan.shorter ? plan.shorter : App.history
        return [
            added > 0 ? `Adds ${many(added, "message")} to ${count(filled.length, "topic", "topics")}${hasFiles ? ", with their pictures, videos and sounds" : ""}. They are marked as read and show no popups.`
                : hasFiles ? "Adds the pictures, videos and sounds of messages that are already here."
                : old > 0 || left > 0 ? "" : "Nothing new: all messages in the file are already here.",
            old > 0 ? `${many(old, "message")} ${old === 1 ? "is" : "are"} left out because Ntfly would delete ${old === 1 ? "it" : "them"} for being too old. You can change that on the tab General.` : "",
            left > 0 ? `${many(left, "message")} ${left === 1 ? "is" : "are"} left out because ${left === 1 ? "its topic is" : "their topics are"} not here. To add them, turn on “Servers and topics”.` : ""
        ].filter((t) => t !== "").join("\n")
    }
    function many(number, one) {
        return `${App.countText(number)} ${one}${number === 1 ? "" : "s"}`
    }
    readonly property string warning: {
        const h = plan?.shorter
        if (!h || !settings) return ""
        const kept = h.days * 24 + (h.hours ?? 0), span = (hours) => App.spanText(hours * 60)
        const less = kept > 0 && (App.history.days === 0 && !App.history.hours || kept < App.history.days * 24 + (App.history.hours ?? 0))
        return less ? `Messages older than ${span(kept)} will be permanently deleted from this computer, except pinned ones.`
            : `Messages in “Deleted notifications” will be permanently removed after ${span(h.deleted_days * 24)}.`
    }

    Column {
        width: parent.width
        spacing: 4
        Setting {
            name: "Export"
            styled: true
            help: "Saves your servers, topics, icons, sounds, themes, rules, <u>saved replies</u> and app settings to a file which can be imported into Ntfly on Linux or Windows."
                + `<br><br><b>Not included:</b> ${page.withMessages ? "" : "<u>message history</u>, "}passwords, access tokens, certificates, PIN, and Giphy key.`
                + "<br><br>Keep this file safe, as anyone who has it can read any of your topics that don't need a login."
            Btn {
                text: "Export…"
                enabled: page.busy === ""
                onClicked: page.save()
            }
        }
        Toggle {
            width: parent.width
            text: "Include message history"
            help: "For a backup, or to move to another computer. Deleted messages and topics locked with a PIN are left out."
            value: page.withMessages
            onFlipped: (on) => page.withMessages = on
        }
        Words {
            visible: page.withMessages
            width: parent.width
            text: "Warning: anyone who has this file can read all messages in it, including login codes, links and private pictures. Store it somewhere safe, and delete it when you no longer need it."
            color: Theme.colors.hot
            font.pixelSize: Theme.smallSize
        }
        Toggle {
            visible: page.withMessages
            width: parent.width
            text: "Include pictures, videos and sounds"
            help: !page.size ? "Those that came with your messages."
                : page.size.files === 0 ? "No pictures, videos or sounds from your messages are stored on this computer."
                : `The ${page.many(page.size.files, "file")} that came with your messages and ${page.size.files === 1 ? "is" : "are"} stored on this computer. Adds about ${App.sizeText(page.size.files_size)}.`
            enabled: page.size !== null && page.size.files > 0
            value: page.withFiles
            onFlipped: (on) => page.withFiles = on
        }
        Words {
            visible: page.withMessages
            width: parent.width
            text: !page.size ? "Calculating the file size…"
                : `File size: about ${App.sizeText(page.size.settings + page.size.messages_size + (page.withFiles ? page.size.files_size : 0))}, with ${page.many(page.size.messages, "message")}`
        }
    }
    Setting {
        name: "Import"
        help: "Import a previously exported Ntfly .json file.\nPending changes will be displayed for review before being applied."
        Btn {
            text: "Import…"
            enabled: page.busy === ""
            onClicked: page.open()
        }
    }

    Column {
        id: review
        visible: page.plan !== null
        width: parent.width
        spacing: 12
        Rectangle { width: parent.width; height: 1; color: Theme.card.line }
        Words {
            width: parent.width
            text: page.plan ? `Import the settings of ${App.dateText(new Date(page.plan.made * 1000))}`
                + ({ linux: ", made on Linux", windows: ", made on Windows" }[page.plan.system] ?? "") + "?" : ""
            font.weight: Font.DemiBold
        }
        Toggle {
            width: parent.width
            text: "Servers and topics"
            help: page.topicsText
            enabled: page.hasTopics
            value: page.topics
            onFlipped: (on) => page.topics = on
        }
        Toggle {
            width: parent.width
            text: "App settings"
            help: page.settingsText
            enabled: page.hasSettings
            value: page.settings
            onFlipped: (on) => page.settings = on
        }
        Toggle {
            width: parent.width
            text: "Message history"
            help: page.messagesText
            enabled: page.hasMessages
            value: page.messages && page.hasMessages
            onFlipped: (on) => page.messages = on
        }
        Words {
            visible: text !== ""
            width: parent.width
            text: page.warning
            color: Theme.colors.hot
        }
        Words {
            visible: text !== ""
            width: parent.width
            text: !page.plan || !page.topics ? "" : [
                page.plan.logins.length > 0 ? `The file has no logins, so you need to sign in to ${page.names(page.plan.logins)} afterwards.` : "",
                page.plan.certificates.length > 0 ? `Certificates for ${page.names(page.plan.certificates)} have to be chosen again.` : "",
                page.plan.locks && !App.lock.pin ? "Some topics are locked with a PIN. You choose a PIN for this computer next." : ""
            ].filter((t) => t !== "").join("\n")
            color: Theme.card.muted
        }
        Row {
            anchors.right: parent.right
            spacing: 8
            Btn {
                text: "Cancel"
                pad: 18
                onClicked: page.plan = null
            }
            Btn {
                text: "Import"
                pad: 18
                primary: enabled
                enabled: page.busy === "" && (page.topics || page.settings || page.messages && page.hasMessages)
                weight: Font.DemiBold
                onClicked: page.run()
            }
        }
    }
    Words {
        visible: text !== ""
        width: parent.width
        text: page.busy || page.problem || page.result
        color: page.problem !== "" ? Theme.colors.hot : Theme.card.muted
    }
}
