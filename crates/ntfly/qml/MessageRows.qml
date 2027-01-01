import QtQuick
import io.github.zuusuuz.ntfly

/// The messages themselves, with their scroll bar. A ListView makes and drops messages while it moves, and only
/// guesses where the ones it does not have would be. This list keeps a few rows and hands them from message to
/// message, remembers how high each message is, and does its work once per frame, however often the mouse reports.
/// Tab takes it as one stop: the arrow keys go from message to message, and Tab to the buttons of that one.
FocusScope {
    id: rows
    property Look look: Theme

    /// The newest first.
    property var messages: []
    /// Whether the newest is at the top.
    property bool down: false
    property int cardWidth
    /// The most height that there is for them. Few messages take less, and begin at the top.
    property real space
    /// It stays at the newest message until the user goes elsewhere.
    property bool atNewest: true
    /// The key of a message that it stays at instead, which was asked for.
    property string target
    /// The same one, until it was pointed out.
    property string pointing

    height: roomFor(length)
    function roomFor(length) { return Math.min(space, Math.max(112, length)) }

    readonly property int gap: look.shape.gap
    readonly property int upper: 24
    // The reply bar keeps a distance of its own.
    readonly property int lower: down || App.all ? 20 : 10
    readonly property bool grouped: App.prefs.days === true
    /// How far beyond the edges rows are made in advance.
    readonly property int ahead: low ? 0 : 600
    /// Whether to save memory where that costs some smoothness.
    readonly property bool low: App.prefs.scrolling === "low"

    // The messages from top to bottom: { m, key, id, day }, where each one is, and where the first one is
    // in the list, which moves away from 0 while the list is moving by itself and must not be stopped.
    property var shown: []
    property var index: new Map()
    property var tops: []
    property var highs: []
    property real length: 0
    property real shift: 0

    // What is known about messages without a row, by their id.
    property var heights: new Map()
    property var guesses: new Map()
    property var pictures: new Map()

    // The rows by the key of their message.
    property var slots: new Map()
    property int turn: 0

    property bool placing: false
    property bool stale: false
    property bool renewed: false
    /// How far the mouse wheel still wants to go.
    property real rest: 0
    /// Where the bar was dragged to: { key, part, t }.
    property var hold: null
    property var frozen: null
    /// Whether it moves too fast to look at pictures.
    property bool hurry: false
    property real before: NaN

    /// Puts everything in its place with the next frame.
    function later() {
        stale = true
        Window.window?.update()
    }
    Connections {
        target: rows.Window.window
        function onAfterAnimating() { if (rows.stale) rows.place() }
    }
    onMessagesChanged: {
        renewed = true
        later()
    }
    onDownChanged: {
        renewed = true
        toNewest()
    }
    onGroupedChanged: later()
    onLowChanged: later()
    onLowerChanged: later()
    // At once, so that nothing is drawn at the old size.
    onSpaceChanged: place()
    onCardWidthChanged: {
        forget()
        for (const slot of slots.values()) slot.card.width = cardWidth
        place()
    }
    readonly property string letters: [look.font, look.textSize, look.smallSize, gap].join()
    onLettersChanged: {
        forget()
        later()
    }
    /// The heights may differ now, but not by much.
    function forget() {
        for (const [id, height] of heights) guesses.set(id, height)
        heights.clear()
        pictures.clear()
    }

    function toNewest() {
        list.cancelFlick()
        rest = 0
        target = ""
        atNewest = true
        before = NaN
        hurry = false
        later()
    }
    /// The key of the message that the keyboard is at.
    property string current
    Keys.onPressed: (event) => {
        const plain = !(event.modifiers & ~Qt.KeypadModifier), v = index.get(current), view = list.height
        const menu = plain && event.key === Qt.Key_Menu || event.key === Qt.Key_F10 && event.modifiers === Qt.ShiftModifier
        if (v === undefined) return
        if (menu || plain && list.activeFocus && (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space)) {
            show(current)
            if (!event.isAutoRepeat) slots.get(current)?.card.openMenu()
        } else if (!plain) return
        else if (event.key === Qt.Key_Up) step(v, -1)
        else if (event.key === Qt.Key_Down) step(v, 1)
        else if (event.key === Qt.Key_Home) moveTo(0)
        else if (event.key === Qt.Key_End) moveTo(shown.length - 1)
        else if (event.key === Qt.Key_PageUp) moveTo(Math.min(Math.max(0, v - 1), rowAt(tops, tops[v] - view)))
        else if (event.key === Qt.Key_PageDown) moveTo(Math.max(Math.min(shown.length - 1, v + 1), rowAt(tops, tops[v] + view)))
        else return
        event.accepted = true
    }
    function moveTo(v) {
        current = shown[v].key
        list.forceActiveFocus(Qt.TabFocusReason)
        v === (down ? 0 : shown.length - 1) && highs[v] <= height ? toNewest() : show(current)
    }
    /// To the message above or below. One that is too high for the window is scrolled through first.
    function step(v, way) {
        const at = list.contentY - shift, above = at - tops[v], below = tops[v] + highs[v] - at - height
        const hidden = way < 0 ? above : below
        if (highs[v] > height && hidden > 1) {
            scrollBy(way * Math.min(hidden, 0.8 * height))
            list.forceActiveFocus(Qt.TabFocusReason)
        } else if (v + way >= 0 && v + way < shown.length) moveTo(v + way)
    }
    /// Begins at the message where it was, or else at the newest one on screen.
    function enter() {
        if (shown.length === 0) return
        const at = list.contentY - shift, v = index.get(current)
        if (v !== undefined && tops[v] < at + height && tops[v] + highs[v] > at) return
        const first = rowAt(tops, at), last = rowAt(tops, at + height - 1)
        moveTo(down ? tops[first] < at - 1 && first < last ? first + 1 : first : last)
    }
    /// Shows a message in the middle, or from its beginning if it is too high for that.
    function goTo(key) {
        list.cancelFlick()
        rest = 0
        target = key
        pointing = key
        atNewest = false
        before = NaN
        hurry = false
        later()
    }
    function scrollBy(way) {
        list.cancelFlick()
        target = ""
        atNewest = false
        list.contentY += way
        later()
    }
    function glide(way) {
        if (length <= height) return
        list.cancelFlick()
        target = ""
        rest = Math.sign(rest) === Math.sign(way) ? rest + way : way
    }
    FrameAnimation {
        running: rows.rest !== 0
        onTriggered: {
            const part = 1 - Math.exp(-Math.min(0.05, frameTime > 0 ? frameTime : 0.016) / 0.045)
            const step = Math.sign(rows.rest) * Math.min(Math.abs(rows.rest), Math.max(1, Math.round(Math.abs(rows.rest) * part)))
            rows.rest -= step
            rows.atNewest = false
            list.contentY += step
            rows.later()
        }
    }

    /// Takes over the messages, and keeps what is known about those that were there.
    function take() {
        const at = index.get(current)
        const old = index, was = shown, now = [], places = new Map(), count = messages.length
        for (let v = 0; v < count; v++) {
            const m = messages[down ? v : count - 1 - v], key = App.keyOf(m), row = was[old.get(key)]
            places.set(key, v)
            now.push({ m: m, key: key, id: `${key} ${htmlOf(m).length} ${m.title.length} ${m.actions.length}`,
                day: row && row.m.time === m.time ? row.day : App.keyOfDay(new Date(m.time * 1000)) })
        }
        shown = now
        index = places
        renewed = false
        if (current === "" || places.has(current)) return
        // It was deleted, so the one in its place is next.
        current = now.length > 0 && at !== undefined ? now[Math.min(at, now.length - 1)].key : ""
        if (activeFocus) list.forceActiveFocus(Qt.TabFocusReason)
    }
    /// The space above a message, which has the day in it if it is the first of that day.
    function leadOf(v) {
        return !grouped || v > 0 && shown[v].day === shown[v - 1].day ? 0 : v === 0 ? 30 : 44
    }
    function htmlOf(m) { return m.parts ? m.parts.map((part) => part.html ?? "<hr></p>").join("") : m.html ?? "" }
    function guess(row) {
        let height = guesses.get(row.id)
        if (height !== undefined) return height
        const m = row.m, perLine = Math.max(20, (cardWidth - 48) / 7.5)
        let lines = 0
        for (const line of htmlOf(m).split(/<br[^>]*>|<\/(?:p|li|tr|h\d|pre)>|\n/)) lines += Math.ceil(line.replace(/<[^>]*>/g, "").length / perLine)
        height = 28 + (m.title !== "" ? 26 : 0) + lines * 20 + (m.file ? pictureOf(row) + 6 : 0) + (m.actions.length > 0 ? 42 : 0)
        guesses.set(row.id, height)
        return height
    }
    /// How much height the file of a message needs.
    function pictureOf(row) {
        return pictures.get(row.id) ?? (App.showsPicture(row.m) ? 200 : look.control)
    }
    function stack() {
        const count = shown.length, high = new Array(count), top = new Array(count)
        let at = upper
        for (let v = 0; v < count; v++) {
            const row = shown[v]
            high[v] = leadOf(v) + (heights.get(row.id) ?? guess(row))
            top[v] = at
            at += high[v] + gap
        }
        highs = high
        tops = top
        length = count === 0 ? 0 : at - gap + lower
    }
    /// The last message that begins at or above a place.
    function rowAt(tops, place) {
        let low = 0, high = tops.length - 1
        while (low < high) {
            const half = (low + high + 1) >> 1
            if (tops[half] <= place) low = half
            else high = half - 1
        }
        return low
    }

    /// The row of a message, which may have belonged to another one until now.
    function rowFor(v, from, to) {
        const row = shown[v]
        let settle = !fromRow
        let slot = slots.get(row.key)
        if (!slot) {
            settle = true
            let far = -1
            for (const other of slots.values()) {
                if (other.turn === turn || other.card.inUse || other.holds) continue
                const at = index.get(other.key)
                const away = at === undefined ? Infinity : Math.max(from - tops[at] - highs[at], tops[at] - to)
                if (away <= far || away <= 0) continue
                far = away
                slot = other
            }
            if (slot) {
                slots.delete(slot.key)
                slot.card.renew(row.m, pictureOf(row))
            } else {
                slot = rowOf.createObject(list.contentItem, { message: row.m, spare: pictureOf(row) })
            }
            slot.key = row.key
            slots.set(row.key, slot)
        } else if (slot.card.message !== row.m) {
            if (JSON.stringify(slot.card.message) !== JSON.stringify(row.m)) slot.card.change(row.m)
            else slot.card.message = row.m
        }
        const lead = leadOf(v), last = shown.length - 1
        slot.turn = turn
        slot.lead = lead
        slot.day = lead > 0 ? row.day : ""
        slot.card.first = lead > 0 || v === 0
        slot.card.last = v === last || grouped && shown[v + 1].day !== row.day
        if (!hurry && !slot.card.files) {
            slot.card.files = true
            settle = true
        }
        if (settle) slot.card.settle()
        return slot
    }
    /// Its height, as it really is.
    function heightOf(v, from, to) {
        const slot = rowFor(v, from, to), id = shown[v].id
        if (slot.card.pictureHeight > 0) pictures.set(id, slot.card.pictureHeight)
        if (heights.get(id) !== slot.card.height) {
            heights.set(id, slot.card.height)
            changed = true
        }
        return slot.lead + slot.card.height
    }
    property bool changed: false
    property bool fromRow: false

    /// The message that stays where it is when others change: the first one that begins on screen.
    function anchor(at, view) {
        const first = rowAt(tops, at), many = tops.length
        const v = first + 1 < many && tops[first] < at && tops[first + 1] < at + view ? first + 1 : first
        return { v: v, part: 0, y: tops[v] - at }
    }

    function place() {
        if (placing || space <= 0 || cardWidth <= 0) return
        placing = true
        stale = false
        const moving = list.moving && !bar.pressed
        let view = roomFor(length), at = list.contentY - shift, aim = null
        if (tops.length > 0) aim = anchor(at, view)
        if (renewed) {
            const was = shown
            take()
            if (aim) {
                // It may be gone, and then the next one stays.
                let v = aim.v
                while (v < was.length && !index.has(was[v].key)) v++
                if (v === was.length) for (v = aim.v; v >= 0 && !index.has(was[v].key);) v--
                aim = v < 0 ? null : { v: index.get(was[v].key), part: 0, y: tops[v] - at }
            }
        }
        stack()
        const count = shown.length
        turn++
        let more = false
        for (let again = 0; count > 0 && again < 4; again++) {
            view = roomFor(length)
            const held = bar.pressed && hold ? index.get(hold.key) : undefined
            const wished = target !== "" ? index.get(target) : undefined
            if (again > 0) aim = anchor(at, view)
            else if (held !== undefined) aim = { v: held, part: hold.part, y: hold.t * view }
            else if (wished !== undefined) aim = { v: wished, part: 0.5, y: view / 2 }
            else if (atNewest && !moving && !bar.pressed) aim = down ? { v: 0, part: 0, y: upper } : { v: count - 1, part: 1, y: view - lower }
            else if (!aim) aim = anchor(Math.max(0, Math.min(length - view, at)), view)
            // From that message on, up and down until the edges. One more is made in advance with each frame.
            const beyond = bar.pressed || hurry ? 0 : ahead
            const from = tops[aim.v] - aim.y - ahead, to = from + view + 2 * ahead
            changed = false
            let spare = 1
            const own = heightOf(aim.v, from, to), start = aim.y - aim.part * own
            const top = again === 0 && aim.v === wished ? Math.max(upper, start) : start
            const isFree = (v, seen) => {
                if (seen || slots.has(shown[v].key)) return true
                if (spare-- > 0) return true
                more = true
                return false
            }
            for (let v = aim.v + 1, y = top + own + gap; v < count && y < view + beyond && isFree(v, y < view); v++) y += heightOf(v, from, to) + gap
            for (let v = aim.v - 1, y = top - gap; v >= 0 && y > -beyond && isFree(v, y > 0); v--) y -= heightOf(v, from, to) + gap
            if (changed) stack()
            const wanted = Math.round(tops[aim.v] - top), now = roomFor(length)
            at = Math.max(0, Math.min(length - now, wanted))
            if (at === wanted && now === view) break
            if (at !== wanted) rest = 0
        }
        view = roomFor(length)
        if (count === 0) at = 0
        shift = moving ? list.contentY - at : 0
        list.topMargin = -shift
        list.contentHeight = length + shift
        if (!moving) list.contentY = at
        for (const slot of slots.values()) {
            const v = index.get(slot.key)
            if (v === undefined) {
                slot.y = -100000
                slot.card.playing = false
                continue
            }
            slot.y = tops[v] + shift
            const y = tops[v] - at, left = Math.floor(view - y - slot.lead)
            slot.card.room = left < slot.card.height ? left : 1000000
            slot.card.playing = y + highs[v] > 0 && y < view
            if (slot.turn === turn && slot.lead + slot.card.height !== highs[v]) more = true
        }
        const most = Math.max(0, length - view)
        if (!bar.pressed) {
            bar.size = length <= view ? 1 : view / length
            bar.position = length <= view ? 0 : at / length
            if (!moving && !atNewest) atNewest = down ? at < 0.5 : at > most - 0.5
            if (atNewest) target = ""
        }
        if (Math.abs(at - before) > 120) {
            hurry = true
            calm.restart()
        }
        before = at
        if (pointing !== "") {
            slots.get(pointing)?.card.point()
            pointing = ""
        }
        placing = false
        idle.restart()
        if (count > 0 && (down ? most - at : at) < 1.5 * view) App.loadOlder()
        if (more) later()
    }
    /// Moves a message into view.
    function show(key) {
        const v = index.get(key)
        if (v === undefined || bar.pressed || list.moving) return
        const at = list.contentY, top = tops[v] - 8, bottom = tops[v] + highs[v] + 8 - height
        const wanted = top < at ? top : bottom > at ? Math.min(top, bottom) : at
        if (wanted === at) return
        target = ""
        atNewest = false
        list.contentY = wanted
        place()
    }

    Timer {
        id: calm
        interval: 120
        onTriggered: {
            rows.hurry = false
            rows.later()
        }
    }
    // Short messages need many rows. Those that are left over are dropped after a while.
    Timer {
        id: idle
        interval: 3000
        onTriggered: {
            let kept = 0
            for (const slot of [...rows.slots.values()]) {
                if (slot.turn === rows.turn || slot.card.inUse || slot.holds || kept++ < (rows.low ? 0 : 4)) continue
                rows.slots.delete(slot.key)
                slot.destroy()
            }
            if (rows.low && rows.atNewest) App.forgetOlder()
            tidy.restart()
        }
    }

    // Once those are gone.
    Timer {
        id: tidy
        interval: 500
        onTriggered: {
            gc()
            // The letters and all else that was prepared for drawing. It takes a moment to make them again.
            if (rows.low) rows.Window.window?.releaseResources()
            // What the rows had in the graphics card goes with the next frame.
            rows.Window.window?.update()
            drawn.restart()
        }
    }
    Timer {
        id: drawn
        interval: 300
        onTriggered: App.backend.giveBackMemory()
    }

    Component {
        id: rowOf
        Item {
            id: row
            property string key
            property int turn
            property int lead
            property string day
            property alias message: message.message
            property alias spare: message.spare
            readonly property alias card: message
            /// The focus is on it, or on something in it.
            readonly property bool holds: rows.activeFocus && key !== "" && key === rows.current
            width: list.width
            height: lead + message.height
            // Hints reach over the next card.
            z: hover.hovered ? 1 : 0
            HoverHandler { id: hover }
            onHeightChanged: {
                if (rows.placing || key === "") return
                // It is about to settle by itself.
                rows.fromRow = true
                rows.place()
                rows.fromRow = false
                // A player that opens would otherwise push itself out of view.
                const m = message.message
                if (App.watching !== "" && App.watching === m.server + m.topic + m.sequence) rows.show(key)
            }
            Text {
                visible: row.lead > 0
                x: message.x + 4
                y: row.lead - 30
                height: 28
                text: row.day !== "" ? App.dayText(row.day) : ""
                color: rows.look.page.text
                font.family: rows.look.font
                font.pixelSize: rows.look.textSize
                font.weight: Font.DemiBold
                textFormat: Text.PlainText
                Accessible.role: Accessible.Heading
            }
            MessageCard {
                id: message
                x: Math.round((parent.width - width) / 2)
                y: row.lead
                Component.onCompleted: width = rows.cardWidth
                underDay: rows.grouped
                look: rows.look
                files: false
                reachable: row.holds
                focused: row.holds && list.activeFocus
            }
        }
    }

    Flickable {
        id: list
        anchors.fill: parent
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        pixelAligned: true
        activeFocusOnTab: rows.shown.length > 0
        readonly property bool scrollsItself: true
        Accessible.role: Accessible.List
        Accessible.name: "Messages"
        onActiveFocusChanged: if (activeFocus) rows.enter()
        onContentYChanged: if (!rows.placing) rows.later()
        onMovementStarted: {
            rows.rest = 0
            rows.target = ""
            rows.atNewest = false
        }
        onMovementEnded: rows.later()
    }

    ScrollBar {
        id: bar
        look: rows.look
        orientation: Qt.Vertical
        x: parent.width - width
        height: parent.height
        // While it is held, the length of the list stays as it was, so that the bar stays under the mouse.
        onPressedChanged: {
            rows.rest = 0
            rows.hold = null
            rows.frozen = pressed ? { shown: rows.shown, tops: rows.tops, highs: rows.highs, length: rows.length } : null
            if (pressed) {
                rows.target = ""
                rows.atNewest = false
            }
            rows.later()
        }
        // The point of the list that is as far down as the bar is, from the very top to the very bottom.
        onPositionChanged: {
            const f = rows.frozen
            if (!pressed || !f || f.tops.length === 0) return
            const t = Math.max(0, Math.min(1, position / (1 - size))), v = rows.rowAt(f.tops, t * f.length)
            rows.hold = { key: f.shown[v].key, part: (t * f.length - f.tops[v]) / f.highs[v], t: t }
            rows.later()
        }
    }

    // Above the messages, so that it is asked first.
    Item {
        anchors.fill: parent
        WheelHandler {
            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
            onWheel: (event) => {
                // A touchpad says how far to go. A wheel turns in steps, which are too large to be made at once.
                // Some desktops tell a distance for these too, but a very short one.
                const steps = event.angleDelta.y / 120
                const isWheel = event.pixelDelta.y === 0 || event.phase === Qt.NoScrollPhase && Number.isInteger(steps)
                isWheel ? rows.glide(-80 * steps) : rows.scrollBy(-event.pixelDelta.y)
            }
        }
    }
}
