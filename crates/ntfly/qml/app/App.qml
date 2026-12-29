pragma Singleton
import QtQuick
import io.github.zuusuuz.ntfly

/// What the window knows, and everything it can ask the background service for.
QtObject {
    id: app

    readonly property Backend backend: Backend {
        onReplied: (id, ok, json) => app.finish(id, ok, json)
        onQuitting: Qt.quit()
        onChanged: refresher.restart()
        onConnectedChanged: if (connected) app.tellViewing()
        onCalled: (server, topic) => {
            if (topic !== "") app.open(server, topic)
            app.raised()
        }
    }
    readonly property Timer refresher: Timer {
        interval: 30
        onTriggered: app.refresh()
    }

    property var prefs: Object.assign({
        theme: "auto", mode: "system", own: {}, tray: true, last: null,
        // Colours from KDE's settings, the looks of single topics, and pictures from other servers without a click.
        kde: true, looks: {}, elsewhere: false,
        date: "", time: "", enter: "send"
    }, stored())
    property var servers: []
    property var popups: ({ markdown: "auto", sound: "none", sound_priority: 1, min_priority: 1, hide_text: false })
    property var history: ({ days: 90, hours: 0, deleted_days: 30 })
    property bool startsAtLogin: false
    /// Whether the first state has arrived.
    property bool ready: false

    /// "topic", "options", "add", "deleted" or "settings".
    property string view: "topic"
    property var current: null
    readonly property var currentTopic: {
        const server = current ? servers.find((s) => s.server.url === current.server) : undefined
        return server?.topics.find((t) => t.name === current.topic) ?? null
    }
    /// The view of all topics together is a place without a topic.
    readonly property bool all: current !== null && current.topic === ""
    readonly property string currentLabel: all ? "All notifications" : currentTopic ? label(currentTopic) : ""
    property string search: ""
    property bool windowActive: false
    /// The message whose video or sound was started last.
    property string watching
    readonly property ListModel messages: ListModel {}
    property int limit: 60
    property bool mayHaveOlder: false
    /// Whether the messages of the current topic have arrived.
    property bool loaded: false

    /// The messages that can be brought back, topic by topic.
    readonly property ListModel deleted: ListModel {}
    property int deletedCount: 0
    property bool deletedLoaded: false

    /// What the user should know for a moment: { text, button, run }.
    property var notice: null
    readonly property Timer noticeEnd: Timer {
        interval: 7000
        onTriggered: app.notice = null
    }
    function say(text, button, run) {
        notice = { text: text, button: button ?? "", run: run ?? null }
        noticeEnd.restart()
    }

    /// The topic whose options are open: { server, topic }.
    property var optionsOf: null
    /// The field there to start in: "label", "name" or empty.
    property string optionsAt: ""
    function showOptions(server, topic, at) {
        optionsOf = { server: server, topic: topic }
        optionsAt = at ?? ""
        view = "options"
    }

    /// Asks the user first: { title, text, yes, run }.
    signal confirm(var question)
    /// Shows a dialog to pick a file with, where the desktop offers none.
    signal pickHere(string title, var done)
    signal raised()
    /// The list should show its newest message.
    signal jumpToNewest()

    property int lastId: 0
    property var waiting: ({})

    onSearchChanged: loadMessages()
    onWindowActiveChanged: tellViewing()
    onViewChanged: {
        tellViewing()
        if (view === "deleted") loadDeleted()
    }

    Component.onCompleted: {
        Theme.desktop = backend.desktop()
        Theme.systemMode = Qt.binding(() => backend.mode)
        Theme.prefs = Qt.binding(() => prefs)
        readKde()
    }

    /// Again whenever Qt hears that the desktop's colours changed.
    function readKde() {
        if (Theme.desktop === "kde") Theme.kde = JSON.parse(backend.desktopColors())
    }
    readonly property Connections paletteChanges: Connections {
        target: Theme.system
        function onPaletteChanged() { Qt.callLater(app.readKde) }
    }

    function stored() {
        try {
            return JSON.parse(backend.loadPrefs())
        } catch (e) {
            return {}
        }
    }
    function setPref(key, value) {
        const next = Object.assign({}, prefs)
        next[key] = value
        prefs = next
        backend.savePrefs(JSON.stringify(next))
    }

    // Requests. `done(ok, answer)`: the answer is an explanation if it did not work.
    function wait(done) {
        lastId++
        waiting[lastId] = done ?? ((ok, answer) => { if (!ok) console.warn(answer) })
        return lastId
    }
    function finish(id, ok, json) {
        const done = waiting[id]
        delete waiting[id]
        if (done) done(ok, ok ? JSON.parse(json) : json)
    }
    function ask(request, done) {
        backend.request(wait(done), JSON.stringify(request))
    }

    function refresh() {
        ask({ do: "state" }, (ok, state) => {
            if (!ok) return
            servers = state.servers
            popups = state.popups
            history = state.history
            deletedCount = state.deleted
            startsAtLogin = state.starts_at_login
            ready = true
            if (!currentTopic && !all) openAny()
            loadMessages()
            if (view === "deleted") loadDeleted()
        })
    }
    /// The part of the settings to scroll to.
    property string setting: ""
    function showSetting(name) {
        setting = name
        view = "settings"
    }
    function openAny() {
        const places = [].concat(...servers.map((s) => s.topics.map((t) => ({ server: s.server.url, topic: t.name }))))
        const last = places.find((t) => t.server === prefs.last?.server && t.topic === prefs.last?.topic)
        const together = prefs.last?.topic === "" && places.length > 1
        const next = together ? prefs.last : last ?? places[0]
        if (next) {
            const stay = view
            open(next.server, next.topic)
            if (stay !== "topic" && stay !== "options") view = stay
        } else {
            current = null
            messages.clear()
            if (view === "topic") view = "add"
        }
    }
    function open(server, topic) {
        view = "topic"
        if (current?.server === server && current?.topic === topic) return
        current = { server: server, topic: topic }
        setPref("last", current)
        loaded = false
        limit = 60
        messages.clear()
        if (search !== "") search = ""
        else loadMessages()
        tellViewing()
    }
    /// The service shows no popups for the topic on screen, and marks it as read.
    function tellViewing() {
        const visible = windowActive && view === "topic" && current && !all
        ask({ do: "viewing", at: visible ? [current.server, current.topic] : null })
    }

    function loadMessages() {
        if (!current) return
        const at = current, text = search
        ask({ do: "messages", server: at.server, topic: at.topic, search: text, limit: limit }, (ok, list) => {
            // The user may have gone elsewhere in the meantime.
            if (!ok || at !== current || text !== search) return
            const first = !loaded
            loaded = true
            mayHaveOlder = list.length === limit
            showMessages(list, messages)
            if (first) jumpToNewest()
        })
    }
    function loadDeleted() {
        ask({ do: "messages", deleted: true, limit: 500 }, (ok, list) => {
            if (!ok) return
            deletedLoaded = true
            const places = [].concat(...servers.map((s) => s.topics.map((t) => `${s.server.url} ${t.name}`)))
            const rank = (m) => places.indexOf(`${m.server} ${m.topic}`)
            showMessages(list.map((m, i) => [m, i]).sort((a, b) => rank(a[0]) - rank(b[0]) || a[1] - b[1]).map((pair) => pair[0]), deleted)
        })
    }
    function loadOlder() {
        if (!mayHaveOlder) return
        mayHaveOlder = false
        limit += 100
        loadMessages()
    }
    /// Which message it is, among all topics.
    function keyOf(m) {
        return `${m.server} ${m.topic} ${m.sequence}`
    }
    /// Deletes a message, or all that a topic has. They can be brought back.
    function remove(server, topic, sequence) {
        ask({ do: "delete", server: server, topic: topic, sequence: sequence }, (ok, answer) => {
            if (!ok) return say(answer)
            say(sequence === null ? "All messages deleted" : "Message deleted", "Undo", () => restore(server, topic, sequence, answer))
        })
    }
    function restore(server, topic, sequence, deletion) {
        ask({ do: "restore", server: server, topic: topic, sequence: sequence, deletion: deletion ?? null })
    }
    /// Without a topic, removes all deleted messages for good.
    function purge(server, topic, sequence) {
        ask({ do: "purge", server: server, topic: topic, sequence: sequence })
    }
    function askToDeleteAll(server, topic) {
        confirm({
            title: `Delete all messages in ${labelOf(server, topic)}?`, yes: "Delete all",
            text: "They move to “Deleted notifications”, where you can bring them back for a while.",
            run: () => remove(server, topic, null)
        })
    }
    function askToLeave(server, topic) {
        confirm({
            title: `Unsubscribe from ${labelOf(server, topic)}?`, yes: "Unsubscribe",
            text: "No more messages will come from this topic, and the ones you have are removed for good.",
            run: () => ask({ do: "remove_topic", server: server, topic: topic }, (ok, why) => {
                if (!ok) return say(why)
                setTopicLook(server, topic, null)
                if (view === "options") view = "topic"
            })
        })
    }
    /// Sends something to a topic, so that the user sees whether and how it arrives.
    function sendTest(server, topic) {
        const some = (list) => list[Math.floor(Math.random() * list.length)]
        const [title, message, tags] = some([
            ["Backup finished", "Copied **48.2 GB** in *14 minutes*.", ["white_check_mark"]],
            ["Somebody is at the door", "Seen by the `front` camera.", ["door"]],
            ["Disk almost full", "Only **6%** is left on `/home`.", ["warning"]],
            ["Your tea is ready", "It has had its *four minutes*.", ["tea"]]
        ])
        ask({ do: "publish", server: server, topic: topic, title: title, message: `${message} This is a test from Ntfly.`, tags: tags, test: true },
            (ok, why) => say(ok ? "Test notification sent" : `The test was not sent: ${why}`))
    }

    /// Changes only what differs, so that the list neither jumps nor flickers.
    function showMessages(list, messages) {
        const wanted = new Set(list.map(keyOf))
        for (let i = messages.count - 1; i >= 0; i--) {
            if (!wanted.has(messages.get(i).key)) messages.remove(i)
        }
        list.forEach((m, i) => {
            const json = JSON.stringify(m), key = keyOf(m)
            for (let at = i; at < messages.count; at++) {
                if (messages.get(at).key !== key) continue
                if (at !== i) messages.move(at, i, 1)
                if (messages.get(i).json !== json) messages.setProperty(i, "json", json)
                return
            }
            messages.insert(i, { key: key, json: json, place: `${m.server} ${m.topic}` })
        })
    }

    /// The user's own colour for one part of the current theme.
    function setColor(key, value) {
        const all = Object.assign({}, prefs.own), mine = Object.assign({}, all[Theme.slot])
        mine[key] = value
        all[Theme.slot] = mine
        setPref("own", all)
    }
    function resetColors() {
        const all = Object.assign({}, prefs.own)
        delete all[Theme.slot]
        setPref("own", all)
    }

    function label(topic) {
        return topic.display_name || topic.name
    }
    function findTopic(server, name) {
        return servers.find((s) => s.server.url === server)?.topics.find((t) => t.name === name) ?? null
    }
    function labelOf(server, name) {
        const topic = findTopic(server, name)
        return topic ? label(topic) : name
    }

    /// How a topic's messages look, if not like the window: { theme, mode }, each of which may be empty.
    function topicLook(server, name) {
        return prefs.looks[`${server} ${name}`] ?? { theme: "", mode: "" }
    }
    function setTopicLook(server, name, look) {
        const looks = Object.assign({}, prefs.looks), key = `${server} ${name}`
        if (look && (look.theme !== "" || look.mode !== "")) looks[key] = look
        else delete looks[key]
        setPref("looks", looks)
    }

    /// The time of a message, as the user likes to read it.
    function timeText(seconds) {
        const at = new Date(seconds * 1000), now = new Date()
        const days = Math.round((new Date(now).setHours(0, 0, 0, 0) - new Date(at).setHours(0, 0, 0, 0)) / 86400000)
        const clock = clockText(at)
        return days === 0 ? clock : days === 1 ? `Yesterday ${clock}` : `${dateText(at)} ${clock}`
    }
    function clockText(at, format) {
        return at.toLocaleTimeString(Qt.locale(), (format ?? prefs.time) || Qt.locale().timeFormat(Locale.ShortFormat).replace(":ss", ""))
    }
    function dateText(at, format) {
        return at.toLocaleDateString(Qt.locale(), (format ?? prefs.date) || Qt.locale().dateFormat(Locale.ShortFormat))
    }
    /// Changes a topic's own settings.
    function changeTopic(server, topic, change) {
        ask({ do: "save_topic", server: server, topic: ownSettings(topic, change) }, (ok, why) => { if (!ok) say(why) })
    }
    function ownSettings(topic, change) {
        return Object.assign({
            name: topic.name, display_name: topic.display_name ?? "", muted: topic.muted, muted_until: topic.muted_until ?? 0,
            min_priority: topic.min_priority, sound: topic.sound ?? ""
        }, change)
    }
    /// Mutes a topic for some seconds, for good without a number, or no longer if that is 0.
    function mute(server, topic, seconds) {
        changeTopic(server, topic, {
            muted: seconds === undefined, muted_until: seconds ? Math.round(Date.now() / 1000) + seconds : 0
        })
    }
    /// Gives a topic another name, a friendly one, or both.
    function renameTopic(server, topic, name, displayName, done) {
        ask({ do: "save_topic", server: server, was: topic.name, topic: ownSettings(topic, { name: name, display_name: displayName }) }, (ok, why) => {
            if (ok && name !== topic.name) {
                const look = topicLook(server, topic.name)
                setTopicLook(server, topic.name, null)
                setTopicLook(server, name, look)
                if (optionsOf?.topic === topic.name) optionsOf = { server: server, topic: name }
                if (current?.server === server && current.topic === topic.name) {
                    current = { server: server, topic: name }
                    setPref("last", current)
                }
            }
            done(ok, why)
        })
    }
    function savePopups(change) {
        ask({ do: "save_popups", popups: Object.assign({}, popups, change) }, (ok, why) => { if (!ok) say(why) })
    }
    function saveHistory(change) {
        ask({ do: "save_history", history: Object.assign({}, history, change) }, (ok, why) => { if (!ok) say(why) })
    }

    /// Lets the user pick a file, with the desktop's own dialog. `done` gets its path.
    function pickFile(title, endings, done) {
        const pathOf = (address) => decodeURIComponent(address.replace(/^file:\/\//, ""))
        backend.pickFile(wait((ok, address) => {
            if (!ok) return pickHere(title, (address) => done(pathOf(address)))
            if (address !== "") done(pathOf(address))
        }), title, endings)
    }

    function openLink(url) {
        if (backend.isSafeLink(url)) Qt.openUrlExternally(url)
    }

    // The key is in the keyring. Only whether there is one is kept with the preferences.
    readonly property bool hasGiphyKey: prefs.giphy === true
    property string giphyKey: ""
    function saveGiphyKey(key, done) {
        backend.storeLogin(wait((ok, why) => {
            if (ok) {
                giphyKey = key
                setPref("giphy", key !== "")
            }
            done(ok, why)
        }), "https://giphy.com", key)
    }
    function withGiphyKey(done) {
        if (giphyKey !== "") return done(true, giphyKey)
        backend.loadGiphyKey(wait((ok, answer) => {
            if (ok) giphyKey = answer
            done(ok, answer)
        }))
    }

    function saveServer(server, secret, done) {
        const save = () => ask({ do: "save_server", server: server }, done)
        if (secret === "") return save()
        backend.storeLogin(wait((ok, why) => ok ? save() : done(false, why)), server.url, secret)
    }
}
