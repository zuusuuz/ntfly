pragma Singleton
import QtQuick
import io.github.zuusuuz.ntfly
import "qrc:/ntfly/samples.js" as Samples
import "qrc:/ntfly/paths.js" as Paths
import "qrc:/ntfly/transfer.js" as Transfer

/// What the window knows, and everything it can ask the background service for.
QtObject {
    id: app

    readonly property Backend backend: Backend {
        onReplied: (id, ok, json) => app.finish(id, ok, json)
        // A service that only makes room for a new one says this as well.
        onQuitting: if (!app.restarting) Qt.quit()
        onChanged: refresher.restart()
        onConnectedChanged: if (connected) app.tellViewing()
        onCalled: (server, topic, file, search) => {
            if (topic !== "") {
                app.open(server, topic)
                app.search = search
            }
            app.raised()
            if (file !== "") app.sendFile(file)
        }
    }
    readonly property Timer refresher: Timer {
        interval: 30
        onTriggered: app.refresh()
    }

    property var prefs: Object.assign({
        theme: "auto", mode: "system", own: {}, square: false, outlines: true, frameButtons: false, tray: true, last: null,
        // Colours from KDE's settings, and the looks of single topics.
        kde: true, looks: {},
        date: "", time: "", enter: "send",
        // What scrolling is made for: "smooth" or "low", which is little memory.
        scrolling: "smooth",
        // The newest message last or first ("up" or "down"), headings for days, and dates beside
        // times: of "older" messages, "always" or "never".
        order: "up", days: false, dates: "older", seconds: false,
        // Messages to send again: { title, message, tags, priority }.
        saved: []
    }, stored())
    property var servers: []
    property var popups: ({ markdown: "auto", sound: "none", sound_priority: 1, min_priority: 1, stay_priority: 5, hide_text: false, snooze: true, elsewhere: false })
    property var history: ({ days: 90, hours: 0, deleted_days: 30 })
    property var quiet: ({ on: false, from: "22:00", to: "07:00", priority: 5, silent: false })
    property var codes: ({ copy: true, delete_after: 0 })
    property var rules: []
    /// The PIN of locked topics: whether there is one, whether it was entered, and after how many
    /// minutes without use the topics are locked again.
    property var lock: ({ pin: false, salt: "", open: false, after: 5 })
    readonly property string lockPath: "M4 8h10v7.500H4zM6 8V5.500a3 3 0 0 1 6 0V8M9 11v1.500"
    readonly property string openLockPath: "M4 8h10v7.500H4zM6 8V5a3 3 0 0 1 5.800-1.100M9 11v1.500"
    /// The log file: whether it is on, and where it is, if there is one. An older service has none.
    property var log: ({ on: false, file: null })
    /// The log leaves these out, and the window writes into it as well.
    readonly property string logged: [log?.on].concat(servers.map((s) => [s.server.url, s.server.username, ...s.topics.map((t) => [t.name, t.display_name])])).join("\n")
    onLoggedChanged: backend.followLog()
    property bool startsAtLogin: false
    /// Newer versions of Ntfly: whether to look for them every day, the newest one, and when that was
    /// found out. An older service knows nothing of it.
    property var updates: undefined
    readonly property bool hasUpdate: isOlder(about.version, updates?.latest ?? "")
    property bool sendsFromFiles: false
    /// Whether the first state has arrived.
    property bool ready: false

    /// What the window knows about itself: { version, package, qt, system, desktop }.
    readonly property var about: JSON.parse(backend.about())
    /// The version of the background service, which is empty before 0.3.0. See `ready`.
    property string serviceVersion: ""
    /// An update replaces the programs, but the service runs on until Ntfly is quit from the tray.
    readonly property bool outdated: ready && serviceVersion !== about.version
    /// Whether the window is the old one instead. Versions are like "0.2.0" or "0.2.0.r150.g4a10532".
    readonly property bool windowOutdated: isOlder(about.version, serviceVersion)
    function isOlder(version, than) {
        const numbers = (version) => version.split(".g")[0].match(/\d+/g)?.map(Number) ?? []
        const ours = numbers(version), theirs = numbers(than)
        for (let i = 0; i < Math.max(ours.length, theirs.length); i++) {
            if ((ours[i] ?? 0) !== (theirs[i] ?? 0)) return (ours[i] ?? 0) < (theirs[i] ?? 0)
        }
        return false
    }
    property bool restarting: false
    readonly property Timer restartEnd: Timer {
        interval: 20000
        onTriggered: app.restarting = false
    }
    /// Ends the background service. The window then starts the one that is installed now.
    function restartService() {
        restarting = true
        restartEnd.restart()
        // It ends without an answer.
        ask({ do: "quit" }, () => {})
    }

    /// "topic", "options", "add", "deleted" or "settings".
    property string view: "topic"
    property var current: null
    readonly property var currentTopic: {
        const server = current ? servers.find((s) => s.server.url === current.server) : undefined
        return server?.topics.find((t) => t.name === current.topic) ?? null
    }
    /// The view of all topics together is a place without a topic.
    readonly property bool all: current !== null && current.topic === ""
    /// Whether the PIN is needed to see the current topic.
    readonly property bool closed: currentTopic?.closed === true
    onClosedChanged: {
        if (closed) forgetMessages()
        tellViewing()
    }
    readonly property int closedCount: servers.reduce((sum, s) => sum + s.topics.filter((t) => t.closed).length, 0)
    readonly property string currentLabel: all ? "All notifications" : currentTopic ? label(currentTopic) : ""
    property string search: ""
    readonly property int topicCount: servers.reduce((sum, s) => sum + s.topics.length, 0)
    /// Searches all topics, from a page that shows no messages.
    function searchAll(text) {
        if (topicCount > 1) open("", "")
        else {
            openAny()
            view = "topic"
        }
        if (!closed) search = text
    }
    /// Which days and times to show, or null for all: { first, last, start, end }. The days are like
    /// "2026-12-31" or empty, and the times of day are minutes, or -1.
    property var when: null
    /// Such a day. It changes at midnight, and with it whatever shows dates.
    property string today: keyOfDay(new Date())
    readonly property Timer midnight: Timer {
        interval: 20000
        running: true
        repeat: true
        onTriggered: app.today = app.keyOfDay(new Date())
    }
    property bool windowActive: false
    /// How round the window's corners are, where the desktop does not draw them.
    property real round: 0
    /// The message whose video or sound was started last.
    property string watching
    /// Shows a file large, over the messages. See Viewer.qml for what this takes.
    signal enlarge(var what)
    /// While that is open, nothing moves behind it.
    property bool enlarged: false
    /// Whether a panel of the reply bar is open, such as the one for the title.
    property bool panelOpen: false
    /// The length of a video, from milliseconds.
    function lengthText(ms) {
        const s = Math.floor(ms / 1000), two = (n) => String(n).padStart(2, "0")
        return s >= 3600 ? `${Math.floor(s / 3600)}:${two(Math.floor(s / 60) % 60)}:${two(s % 60)}` : `${Math.floor(s / 60)}:${two(s % 60)}`
    }
    /// The newest first.
    property var messages: []
    /// Those that stay at the top of the current topic.
    readonly property ListModel pinned: ListModel {}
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
    function showOptions(server, topic) {
        optionsOf = { server: server, topic: topic }
        view = "options"
    }

    /// Asks the user first: { title, text, yes, run }, and `harmless` if it is easy to take back.
    signal confirm(var question)
    /// Shows a dialog to pick a file with, where the desktop offers none.
    signal pickHere(string title, string saves, var done)
    signal raised()
    /// Puts a file into the reply bar.
    signal attach(string file)
    /// Asks which topic a file should go to.
    signal chooseTopic(string file)
    /// Asks for the PIN: to "unlock", "choose", "change" or "remove" it. `done` is only called if that worked.
    signal askPin(string kind, var done)
    /// Locked topics are closed again.
    signal closing()
    /// The list should show its newest message.
    signal jumpToNewest()
    /// The user chose the topic that is already open, to write something.
    signal write()
    /// The list should show this message, given by its key.
    signal jumpTo(string key)
    /// The key of the message to show once the messages of the topic have arrived.
    property string goal

    property int lastId: 0
    property var waiting: ({})

    onSearchChanged: loadMessages()
    onWhenChanged: {
        loaded = false
        loadMessages()
    }
    onWindowActiveChanged: {
        tellViewing()
        if (windowActive && Date.now() - countedAt > 60000) countAllSent()
    }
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
        const change = {}
        change[key] = value
        setPrefs(change)
    }
    function setPrefs(change) {
        const next = Object.assign({}, prefs, change)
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
        const id = wait(done)
        if (request.do === "publish") {
            const answered = waiting[id]
            waiting[id] = (ok, answer) => {
                answered(ok, answer)
                countSent(request.server)
            }
        }
        backend.request(id, JSON.stringify(request))
    }

    /// What each server says about messages sent today, by its address: { sent, total, left, resets }.
    /// Servers that tell no limit are not in it.
    property var sentToday: ({})
    /// For how many minutes each server keeps messages, by its address. Servers that do not tell are not in it.
    property var keeps: ({})
    readonly property string keepingGuide: "https://github.com/zuusuuz/ntfly/blob/main/docs/keeping-messages.md"
    property real countedAt: 0
    /// Again when a server was added or a login changed, as both can mean another limit.
    readonly property string logins: servers.map((s) => `${s.server.url} ${s.server.auth} ${s.server.username ?? ""}`).join("\n")
    onLoginsChanged: countAllSent()
    /// Other devices and programs add to the count too, which nothing tells us.
    readonly property Timer counter: Timer {
        interval: 5 * 60 * 1000
        running: true
        repeat: true
        onTriggered: app.countAllSent()
    }
    function countAllSent() {
        countedAt = Date.now()
        counter.restart()
        for (const s of servers) countSent(s.server.url)
    }
    function countSent(url) {
        ask({ do: "limits", url: url }, (ok, limits) => {
            const next = Object.assign({}, sentToday)
            delete next[url]
            if (ok && limits.messages !== null && limits.messages_total !== null) {
                next[url] = { sent: limits.messages, total: limits.messages_total, resets: limits.resets_at,
                    left: Math.max(0, limits.messages_total - limits.messages) }
            }
            sentToday = next
            if (ok) keeps = Object.assign({}, keeps, { [url]: limits.message_expiry === null ? undefined : Math.round(limits.message_expiry / 60) })
        })
    }
    /// Whether few enough are left to say so: 50 of the 250 on ntfy.sh, and never more than a fifth.
    function runsLow(count) {
        return count !== undefined && count.left <= Math.min(50, count.total / 5)
    }

    function refresh() {
        // Another copy of Ntfly may be there, whose topics and pictures are not ours.
        if (!backend.connected) return
        ask({ do: "state" }, (ok, state) => {
            if (!ok) return
            // Only what is different, so that nothing on screen is made anew without a reason.
            for (const part of ["servers", "popups", "history", "quiet", "codes", "rules", "lock", "log", "updates"]) {
                if (JSON.stringify(app[part]) !== JSON.stringify(state[part])) app[part] = state[part]
            }
            serviceVersion = state.version ?? ""
            restarting = false
            sendsFromFiles = state.send_from_files
            deletedCount = state.deleted
            startsAtLogin = state.starts_at_login
            const first = !ready
            ready = true
            // Older versions kept this in the window, but popups go by it as well.
            if (prefs.elsewhere !== undefined) {
                if (prefs.elsewhere) savePopups({ elsewhere: true })
                setPref("elsewhere", undefined)
            }
            if (!currentTopic && !all) openAny()
            loadMessages()
            if (view === "deleted") loadDeleted()
            if (first && fileToSend !== "") sendFile(fileToSend)
        })
    }
    /// A file from a file manager that waits for the topics to be known.
    property string fileToSend: ""
    function sendFile(file) {
        fileToSend = ready ? "" : file
        if (!ready) return
        if (!backend.isFile(file)) return say("Only single files can be sent.")
        const places = [].concat(...servers.map((s) => s.topics.map((t) => [s.server.url, t.name])))
        if (places.length === 0) return say("Add a topic first, and then send the file.")
        if (places.length > 1) return chooseTopic(file)
        open(places[0][0], places[0][1])
        attach(file)
    }
    /// The part of the settings to scroll to.
    property string setting: ""
    /// The open tab of the settings.
    property string settingsTab: "Servers"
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
            messages = []
            pinned.clear()
            if (view === "topic") view = "add"
        }
    }
    /// With a message, shows the topic at that one, and otherwise at the newest.
    function open(server, topic, message) {
        view = "topic"
        if (current?.server === server && current?.topic === topic) return write()
        current = { server: server, topic: topic }
        setPref("last", current)
        loaded = false
        goal = message ? keyOf(message) : ""
        // All that are newer than that message are needed as well. Those that are on screen now tell how many there
        // are at least, as a search may leave some out.
        limit = 60 + (message ? messages.filter((m) => m.server === server && m.topic === topic).findIndex((m) => keyOf(m) === goal) + 1 : 0)
        // The messages stay until those of the new topic are there, which is a matter of milliseconds.
        // With an empty list in between, the window would flicker.
        leaving.restart()
        // Each of these loads the messages by itself.
        const plain = search === "" && when === null
        search = ""
        when = null
        if (plain) loadMessages()
        tellViewing()
    }
    readonly property Timer leaving: Timer {
        interval: 250
        onTriggered: if (!app.loaded) {
            app.messages = []
            app.pinned.clear()
        }
    }
    /// The service shows no popups for the topic on screen, and marks it as read.
    function tellViewing() {
        if (!backend.connected) return
        const visible = windowActive && view === "topic" && current && !all && !closed
        ask({ do: "viewing", at: visible ? [current.server, current.topic] : null })
    }

    function loadMessages() {
        if (!current || closed) return
        const at = current, text = search, span = when, most = limit
        const range = {}
        if (span && span.first !== "") {
            const end = dayOf(span.last)
            range.from = dayOf(span.first).getTime() / 1000
            range.to = new Date(end.getFullYear(), end.getMonth(), end.getDate() + 1).getTime() / 1000
        }
        if (span && (span.start >= 0 || span.end >= 0)) range.clock = [Math.max(0, span.start), span.end >= 0 ? span.end : 1439]
        // Both are shown at once, so that the messages do not move down for the pinned ones.
        let list = null, pins = at.topic === "" ? [] : null
        const show = () => {
            // The user may have gone elsewhere in the meantime.
            if (closed || list === null || pins === null || at !== current || text !== search || span !== when) return
            const first = !loaded
            const found = goal !== "" && list.some((m) => keyOf(m) === goal)
            if (first && goal !== "" && !found && list.length === most) {
                // It is further back. If the limit is another one by now, more were asked for already.
                if (most === limit) {
                    limit += Math.max(100, limit)
                    loadMessages()
                }
                return
            }
            loaded = true
            mayHaveOlder = list.length === limit
            showMessages(pins, pinned)
            messages = list
            if (first && found) jumpTo(goal)
            else if (first) jumpToNewest()
            goal = ""
        }
        ask(Object.assign({ do: "messages", server: at.server, topic: at.topic, search: text, limit: limit }, range), (ok, answer) => {
            if (!ok) return
            list = answer
            show()
        })
        if (pins === null) ask({ do: "messages", server: at.server, topic: at.topic, pinned: true, limit: 50 }, (ok, answer) => {
            pins = ok ? answer : []
            show()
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
        // More each time, because all of them are read again.
        limit += Math.max(100, limit)
        loadMessages()
    }
    /// Keeps only what a topic begins with. The rest is read again once the user goes there.
    function forgetOlder() {
        if (limit <= 60) return
        limit = 60
        if (messages.length <= limit) return
        messages = messages.slice(0, limit)
        mayHaveOlder = true
    }
    /// Moves a topic to another place among those of its server.
    function moveTopic(server, from, to) {
        const topics = [...servers.find((s) => s.server.url === server).topics]
        topics.splice(to, 0, ...topics.splice(from, 1))
        servers = servers.map((s) => s.server.url === server ? Object.assign({}, s, { topics: topics }) : s)
        ask({ do: "order_topics", server: server, topics: topics.map((t) => t.name) }, (ok, why) => {
            if (ok) return
            say(`The new order was not saved: ${why}`)
            refresh()
        })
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
    function pin(m, on) {
        ask({ do: "pin", server: m.server, topic: m.topic, sequence: m.sequence, on: on })
    }
    /// Shows a message's popup again at a moment, or not anymore without one.
    function snooze(m, until) {
        ask({ do: "snooze", server: m.server, topic: m.topic, sequence: m.sequence, until: until }, (ok, why) => {
            if (!ok) return say(why)
            if (until === null) say("The popup will not come back")
            else say(`The popup comes back ${momentText(until)}`, "Undo", () => snooze(m, null))
        })
    }
    /// Eight in the morning, but not the one that is about to come.
    function nextMorning() {
        const soon = new Date(Date.now() + 3 * 3600 * 1000)
        const morning = new Date(soon.getFullYear(), soon.getMonth(), soon.getDate(), 8)
        if (morning <= soon) morning.setDate(morning.getDate() + 1)
        return morning.getTime() / 1000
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
            text: "The messages move to “Deleted notifications”, where you can still restore them.",
            run: () => remove(server, topic, null)
        })
    }
    function askToLeave(server, topic) {
        confirm({
            title: `Unsubscribe from ${labelOf(server, topic)}?`, yes: "Unsubscribe",
            text: "You will get no more messages from this topic, and the messages you have are permanently removed.",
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
        // Not the same ones again before all others had their turn.
        const fresh = Samples.SAMPLES.filter((s) => !usedSamples.includes(s))
        const sample = some(fresh.length > 0 ? fresh : Samples.SAMPLES)
        usedSamples = fresh.length > 1 ? [...usedSamples, sample] : [sample]
        const [title, message, tags, calm] = sample
        // The lowest heading is shown as small print.
        const text = `${message}\n\nThis is a test from Ntfly.${calm ? `\n\n###### ${calm}` : ""}`
        ask({ do: "publish", server: server, topic: topic, title: title, message: text, tags: tags, test: true },
            (ok, why) => say(ok ? "Test notification sent" : `The test was not sent: ${why}`))
    }

    property var usedSamples: []

    /// Only pictures that the ntfy server keeps are shown at once. Others would tell a stranger that the message
    /// was read, unless the user has said that this is fine, for all topics or for this one. A GIF that was sent from here has been seen already.
    function showsPicture(m) {
        return m.file?.media === "image" && (m.file.on_server || popups.elsewhere || findTopic(m.server, m.topic)?.always_pictures === true || isGiphy(m.file) && m.sent)
    }
    /// Giphy does not allow copies, so its GIFs always come from there.
    function isGiphy(file) {
        return /^https:\/\/[a-z0-9-]+\.giphy\.com\//.test(file.url ?? "")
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
            messages.insert(i, { key: key, json: json, place: `${m.server} ${m.topic}`, day: keyOfDay(new Date(m.time * 1000)) })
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

    function keyOfDay(date) {
        const two = (n) => String(n).padStart(2, "0")
        return `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}`
    }
    function dayOf(key) {
        const [year, month, day] = key.split("-").map(Number)
        return new Date(year, month - 1, day)
    }
    /// "Today", "Yesterday" or empty.
    function dayWord(key) {
        const now = dayOf(today)
        return key === today ? "Today" : key === keyOfDay(new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1)) ? "Yesterday" : ""
    }
    /// The heading above the messages of a day.
    function dayText(key) {
        const date = dayOf(key)
        return `${dayWord(key) || date.toLocaleDateString(Qt.locale(), "dddd")}, ${dateText(date)}`
    }
    /// The time of a message, as the user likes to read it. `under` is for those below their day.
    function timeText(seconds, under) {
        return `${dateBeside(seconds, under)}  ${timeOnly(seconds)}`.trim()
    }
    function timeOnly(seconds) {
        return clockText(new Date(seconds * 1000), undefined, prefs.seconds)
    }
    function dateBeside(seconds, under) {
        const at = new Date(seconds * 1000), key = keyOfDay(at)
        if (prefs.dates === "always") return dateText(at)
        return prefs.dates === "never" || under || key === today ? "" : dayWord(key) || dateText(at)
    }
    /// As wide as a time can be, so that all of them take the same room.
    readonly property string widestTime: clockText(new Date(2026, 0, 1, 22), undefined, prefs.seconds).replace(/\d/g, "0")
    /// A size as ntfy's own settings count, where 15M are 15 times 1024 times 1024 bytes.
    function sizeText(bytes) {
        const units = ["bytes", "KB", "MB", "GB", "TB"]
        let i = 0
        for (; bytes >= 1024 && i < 4; i++) bytes /= 1024
        return `${Number(bytes.toFixed(bytes < 10 ? 1 : 0)).toLocaleString(Qt.locale(), "f", bytes < 10 && bytes % 1 >= 0.05 ? 1 : 0)} ${units[i]}`
    }
    function countText(number) {
        return number.toLocaleString(Qt.locale(), "f", 0)
    }
    /// A moment that is still to come, always with its day.
    function momentText(seconds) {
        const at = new Date(seconds * 1000), key = keyOfDay(at), now = dayOf(today)
        const tomorrow = keyOfDay(new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1))
        return `${key === tomorrow ? "Tomorrow" : dayWord(key) || dateText(at)} ${clockText(at)}`.replace(/^T/, "t")
    }
    /// A time of day in minutes, or nothing for -1.
    function clockOf(minutes) {
        return minutes < 0 ? "" : clockText(new Date(2026, 0, 1, Math.floor(minutes / 60), minutes % 60))
    }
    /// What the search is limited to, in words.
    readonly property string whenText: {
        if (!when) return ""
        const days = when.first === "" ? "" : when.first === when.last ? dayWord(when.first) || dateText(dayOf(when.first))
            : `${dateText(dayOf(when.first))} – ${dateText(dayOf(when.last))}`
        const times = when.start < 0 && when.end < 0 ? "" : when.end < 0 ? `after ${clockOf(when.start)}`
            : when.start < 0 ? `before ${clockOf(when.end)}` : `${clockOf(when.start)} – ${clockOf(when.end)}`
        return [days, times].filter((t) => t !== "").join(", ")
    }
    function clockText(at, format, seconds) {
        const plain = (format ?? prefs.time) || Qt.locale().timeFormat(Locale.ShortFormat).replace(":ss", "")
        // With the same sign between them as before the minutes.
        return at.toLocaleTimeString(Qt.locale(), seconds ? plain.replace(/([:.]?)mm/, (all, sign) => `${all}${sign || ":"}ss`) : plain)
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
            min_priority: topic.min_priority, sound: topic.sound ?? "", stay_priority: topic.stay_priority ?? null,
            always_pictures: topic.always_pictures === true,
            locked: topic.locked === true, locked_popup_text: topic.locked_popup_text === true,
            silence_after: topic.silence_after ?? 0, silence_by: topic.silence_by ?? "",
            icon: topic.icon ?? "", icon_color: topic.icon_color ?? "", icon_image: topic.icon_image ?? null
        }, change)
    }
    function forgetMessages() {
        messages = []
        pinned.clear()
        loaded = false
    }
    /// Whether the topics are open now. While they are, the service has to hear from the window all the time.
    readonly property bool lockOpen: lock.open === true
    onLockOpenChanged: {
        // Counts from here on.
        if (lockOpen) backend.idleSeconds()
        else closing()
    }
    readonly property Timer staying: Timer {
        interval: 10000
        running: app.lockOpen
        repeat: true
        triggeredOnStart: true
        onTriggered: {
            const idle = app.lock.after > 0 && app.backend.idleSeconds() >= app.lock.after * 60
            app.ask({ do: idle ? "lock" : "stay_unlocked" })
        }
    }
    /// Sends the proof of a PIN, or tells why that is not possible.
    function withProof(pin, salt, done, use) {
        backend.provePin(wait((ok, proof) => ok ? use(proof) : done(false, proof)), pin, salt)
    }
    function unlock(pin, done) {
        withProof(pin, lock.salt, done, (proof) => ask({ do: "unlock", proof: proof }, done))
    }
    function setPin(pin, old, done) {
        const salt = backend.newSalt()
        withProof(pin, salt, done, (proof) => {
            const set = (oldProof) => ask({ do: "set_pin", salt: salt, proof: proof, old: oldProof }, done)
            if (lock.pin) withProof(old, lock.salt, done, set)
            else set(null)
        })
    }
    function removePin(pin, done) {
        withProof(pin, lock.salt, done, (proof) => ask({ do: "remove_pin", proof: proof }, done))
    }
    function askToResetPin() {
        const names = [].concat(...servers.map((s) => s.topics.filter((t) => t.locked).map((t) => label(t))))
        confirm({
            title: "Remove the forgotten PIN?", yes: "Delete messages and remove PIN",
            text: `This permanently deletes all messages of your locked topics from this computer: ${names.join(", ")}. The topics stay subscribed, but are no longer locked.`,
            run: () => ask({ do: "reset_pin" }, (ok, why) => say(ok ? "The PIN was removed" : why))
        })
    }
    /// Locks a topic with the PIN, which the user chooses first if there is none yet.
    function lockTopic(server, name) {
        const run = () => {
            const topic = findTopic(server, name)
            if (topic) changeTopic(server, topic, { locked: true })
        }
        if (lock.pin) run()
        else askPin("choose", run)
    }
    function askToLock(server, name) {
        confirm({
            title: `Lock ${labelOf(server, name)} with a PIN?`, yes: "Lock topic", harmless: true,
            text: (lock.pin ? "The messages of this topic are hidden until you enter your PIN. "
                : "You choose a PIN next. The messages of this topic are then hidden until you enter the PIN. ")
                + "You can turn the lock off again in Topic Settings.",
            run: () => lockTopic(server, name)
        })
    }
    function saveLock(change) {
        const next = Object.assign({ after: lock.after }, change)
        ask({ do: "save_lock", lock: next }, (ok, why) => { if (!ok) say(why) })
    }
    /// Mutes a topic for some seconds, for good without a number, or no longer if that is 0.
    function mute(server, topic, seconds) {
        changeTopic(server, topic, {
            muted: seconds === undefined, muted_until: seconds ? Math.round(Date.now() / 1000) + seconds : 0
        })
    }
    function askToMute(server, name) {
        askHowLong(`Mute ${labelOf(server, name)} for`, "Mute", "Until", (seconds) => {
            const topic = findTopic(server, name)
            if (topic) mute(server, topic, seconds)
        })
    }
    /// Asks for a number of minutes, hours or days. `before` stands before the moment
    /// when they are over, or is empty if there is none. `done` gets the seconds.
    signal askHowLong(string title, string yes, string before, var done)
    /// Such as "45 minutes" or "2 days".
    function spanText(minutes) {
        const [size, unit] = minutes % 1440 === 0 ? [1440, "day"] : minutes % 60 === 0 ? [60, "hour"] : [1, "minute"]
        return `${minutes / size} ${unit}${minutes === size ? "" : "s"}`
    }
    /// Every half hour of a day to choose from, and the time that is set if it is another one.
    function halfHours(set) {
        const all = Array.from({ length: 48 }, (_, i) => `${String(Math.floor(i / 2)).padStart(2, "0")}:${i % 2 ? "30" : "00"}`)
        if (!all.includes(set)) all.push(set)
        return all.sort().map((time) => ({ value: time, name: clockOf(Number(time.split(":")[0]) * 60 + Number(time.split(":")[1])) }))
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
    function saveQuiet(change) {
        ask({ do: "save_quiet", quiet: Object.assign({}, quiet, change) }, (ok, why) => { if (!ok) say(why) })
    }
    function saveCodes(change) {
        ask({ do: "save_codes", codes: Object.assign({}, codes, change) }, (ok, why) => { if (!ok) say(why) })
    }
    function saveHistory(change) {
        ask({ do: "save_history", history: Object.assign({}, history, change) }, (ok, why) => { if (!ok) say(why) })
    }

    function packed() {
        return Transfer.pack(prefs, [].concat(...servers.map((s) => s.topics.map((t) => `${s.server.url} ${t.name}`))))
    }
    /// Writes all settings and topics to a file, and the messages and what came with them if they are wanted.
    /// `done` gets the names of sounds that had to be left out.
    function exportSettings(path, messages, attachments, done) {
        ask({ do: "export", to: path, window: packed(), messages: messages, attachments: attachments }, done)
    }
    /// Tells how large such a file would be: { settings, messages, messages_size, files, files_size }.
    function measureExport(done) {
        ask({ do: "measure_export", window: packed() }, done)
    }
    /// Tells what an import would do, as the service says it, together with the window's own settings.
    function previewImport(path, done) {
        ask({ do: "preview_import", from: path }, (ok, plan) => {
            if (!ok) return done(false, plan)
            const place = (t) => `${t.server} ${t.name}`
            plan.places = plan.topics.map(place)
            plan.looks = Transfer.looks(plan.window, plan.places)
            const here = Transfer.looks(prefs, plan.places)
            for (const topic of plan.topics) {
                if (topic.change === "same" && !Transfer.same(plan.looks[place(topic)], here[place(topic)])) topic.change = "changed"
            }
            plan.prefs = Transfer.pick(plan.window, prefs)
            plan.messages = Transfer.newMessages(plan.prefs, prefs.saved)
            plan.saved = plan.messages.length
            delete plan.prefs.saved
            plan.settings = plan.settings || Object.keys(plan.prefs).some((key) => !Transfer.same(plan.prefs[key], prefs[key]))
            done(true, plan)
        })
    }
    /// `done` gets why messages are missing, if some are.
    function importSettings(path, plan, topics, settings, messages, done) {
        ask({ do: "import", from: path, topics: topics, settings: settings, messages: messages }, (ok, why) => {
            if (!ok) return done(false, why)
            const change = settings ? Object.assign({}, plan.prefs, { saved: [...prefs.saved, ...plan.messages] }) : {}
            if (topics) {
                change.looks = Object.assign({}, prefs.looks)
                for (const place of plan.places) delete change.looks[place]
                Object.assign(change.looks, plan.looks)
            }
            setPrefs(change)
            done(true, why)
        })
    }

    /// Lets the user pick a file, with the desktop's own dialog. `done` gets its path.
    function pickFile(title, endings, done) {
        backend.pickFile(wait((ok, address) => {
            if (!ok) return pickHere(title, "", (address) => done(pathOf(address)))
            if (address !== "") done(pathOf(address))
        }), title, endings)
    }
    /// Lets the user pick where to save a file with this name.
    function pickPlace(title, name, done) {
        backend.pickPlace(wait((ok, address) => {
            if (!ok) return pickHere(title, name, (address) => done(pathOf(address)))
            if (address !== "") done(pathOf(address))
        }), title, name)
    }
    function pathOf(address) {
        return Paths.path(address)
    }
    /// Opens a file or folder on this computer, given as its path or address, or anything else in the browser.
    function openFile(address) {
        if (/^https?:/.test(address)) return openLink(address)
        const path = pathOf(address)
        if (!backend.openFile(path)) Qt.openUrlExternally(Paths.address(path))
    }
    /// Opens a document that the service has checked, in the program for the first of these kinds that has one.
    function openDocument(address, kinds) {
        if (!backend.openDocument(pathOf(address), address, kinds.join(" "))) Qt.openUrlExternally(address)
    }
    /// Shows a file of this computer in the browser, or the link where that does not work.
    function showInBrowser(address, link) {
        if (!backend.isSafeLink(link)) return
        if (!backend.showInBrowser(address, link)) Qt.openUrlExternally(link)
    }
    readonly property TextEdit clipboard: TextEdit {}
    function copyText(text) {
        clipboard.text = text
        clipboard.selectAll()
        clipboard.copy()
        clipboard.clear()
        say("Copied")
    }

    /// Where the link under the mouse leads, or what its button copies. Its text comes from the sender, and may say anything.
    property string pointed: ""
    property QtObject pointer: null
    function pointAt(who, link, text) {
        if (text) {
            // Every line of it, since each can be a command where it gets pasted.
            pointed = "Copies: " + text.trim().replace(/\s*\n\s*/g, " ↵ ").replace(/\s+/g, " ")
            pointer = who
        } else if (link) {
            pointed = backend.shownLink(link)
            pointer = who
        } else if (pointer === who) {
            pointer = null
        }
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
    /// Tries a login. The service takes the secret from the keyring, so that it is never on the bus.
    function signIn(server, secret, done) {
        backend.storeLogin(wait((ok, why) => ok ? ask({ do: "sign_in", server: server }, done) : done(false, why)), `${server.url} (signing in)`, secret)
    }
}
