import QtQuick
import io.github.zuusuuz.ntfly

/// Writes all settings and topics to a file, and reads them from one. It says what will change first.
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
    property bool busy: false
    /// It shows what an import would do, for which it needs more room.
    signal planned()

    function show(ok, text) {
        busy = false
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

    function save() {
        App.pickPlace("Export settings", `ntfly-settings-${App.today}.json`, (path) => App.exportSettings(path, (ok, left) => {
            if (!ok) return show(false, `The settings were not exported: ${left}`)
            show(true, `Exported to ${path}.` + (left.length > 0 ? ` These sound files could not be included: ${names(left)}.` : ""))
        }))
    }
    function open() {
        App.pickFile("Import settings", "json", (path) => App.previewImport(path, (ok, answer) => {
            show(ok, ok ? "" : answer)
            file = path
            plan = ok ? answer : null
            topics = ok && hasTopics
            settings = ok && hasSettings
            if (ok) planned()
        }))
    }
    function run() {
        const chosen = plan, withTopics = topics
        const go = () => {
            busy = true
            App.importSettings(file, chosen, topics, settings, (ok, why) => {
                if (!ok) return show(false, `Nothing was imported: ${why}`)
                plan = null
                // The page may move, because the list of servers above is a new one.
                App.say("The import is done")
                show(true, ["The import is done.", ...(withTopics ? page.todo(chosen) : [])].join(" "))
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
        plan.saved > 0 ? `Adds ${count(plan.saved, "saved message", "saved messages")}.` : ""
    ].filter((t) => t !== "").join("\n")
    readonly property string warning: {
        const h = plan?.shorter
        if (!h || !settings) return ""
        const kept = h.days * 24 + (h.hours ?? 0), span = (hours) => App.spanText(hours * 60)
        const less = kept > 0 && (App.history.days === 0 && !App.history.hours || kept < App.history.days * 24 + (App.history.hours ?? 0))
        return less ? `Messages older than ${span(kept)} will be permanently deleted from this computer, except pinned ones.`
            : `Messages in “Deleted notifications” will be permanently removed after ${span(h.deleted_days * 24)}.`
    }

    Setting {
        name: "Export"
        help: "Saves your servers, topics, icons, sounds, themes, rules, saved messages and app settings to a file, for Ntfly on Linux or Windows.\n"
            + "Not included: messages, passwords, access tokens, certificates, your PIN and your Giphy key. "
            + "Keep the file private all the same: anyone who knows the name of a topic without a login can read that topic."
        Btn {
            text: "Export…"
            onClicked: page.save()
        }
    }
    Setting {
        name: "Import"
        help: "Reads such a file. You see what will change before anything does."
        Btn {
            text: "Import…"
            enabled: !page.busy
            onClicked: page.open()
        }
    }

    Column {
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
                enabled: !page.busy && (page.topics || page.settings)
                weight: Font.DemiBold
                onClicked: page.run()
            }
        }
    }
    Words {
        visible: text !== ""
        width: parent.width
        text: page.problem !== "" ? page.problem : page.result
        color: page.problem !== "" ? Theme.colors.hot : Theme.card.muted
    }
}
