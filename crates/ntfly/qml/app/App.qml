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

    property var prefs: Object.assign({ theme: "auto", mode: "system", own: {}, tray: true, last: null }, stored())
    property var servers: []
    property var popups: ({ markdown: "auto", sound: false })
    property bool startsAtLogin: false
    /// Whether the first state has arrived.
    property bool ready: false

    /// "topic", "add" or "settings".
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
    readonly property ListModel messages: ListModel {}
    property int limit: 60
    property bool mayHaveOlder: false
    /// Whether the messages of the current topic have arrived.
    property bool loaded: false

    /// What the user deleted, for as long as it can be undone: { server, topic, sequence, until }.
    property var removed: null
    readonly property Timer removal: Timer {
        interval: 7000
        onTriggered: app.finishRemoval()
    }

    signal raised()
    /// The list should show its newest message.
    signal jumpToNewest()

    property int lastId: 0
    property var waiting: ({})

    onSearchChanged: loadMessages()
    onWindowActiveChanged: tellViewing()
    onViewChanged: tellViewing()

    Component.onCompleted: {
        Theme.desktop = backend.desktop()
        Theme.systemMode = Qt.binding(() => backend.mode)
        Theme.prefs = Qt.binding(() => prefs)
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
            startsAtLogin = state.starts_at_login
            ready = true
            if (!currentTopic && !all) openAny()
            loadMessages()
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
            if (stay === "settings") view = stay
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
            showMessages(list)
            if (first) jumpToNewest()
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
    /// Deletes a message, or all that the topic has now.
    function remove(server, topic, sequence) {
        finishRemoval()
        const until = messages.count > 0 ? JSON.parse(messages.get(0).json).time : 0
        removed = { server: server, topic: topic, sequence: sequence, until: sequence === null ? until : null }
        removal.restart()
        loadMessages()
    }
    function undoRemoval() {
        removal.stop()
        removed = null
        loadMessages()
    }
    function finishRemoval() {
        removal.stop()
        if (removed) ask(Object.assign({ do: "delete" }, removed), () => { removed = null })
    }
    function isRemoved(m) {
        return removed !== null && m.server === removed.server && m.topic === removed.topic
            && (removed.sequence === null ? m.time <= removed.until : m.sequence === removed.sequence)
    }

    /// Changes only what differs, so that the list neither jumps nor flickers.
    function showMessages(everything) {
        const list = everything.filter((m) => !isRemoved(m))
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
            messages.insert(i, { key: key, json: json })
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
    /// Changes a topic's own settings.
    function changeTopic(server, topic, change) {
        ask({ do: "save_topic", server: server, topic: Object.assign({
            name: topic.name, display_name: topic.display_name ?? "", muted: topic.muted, min_priority: topic.min_priority
        }, change) })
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
