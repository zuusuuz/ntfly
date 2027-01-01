import QtQuick
import io.github.zuusuuz.ntfly

/// The text of a message, in parts below each other. It can be marked across all of them, as if it was one text.
Item {
    id: words
    property Look look: Theme
    property var message
    /// Whether to show what was sent, instead of what it stands for.
    property bool raw: false
    /// Keeps the text marked, although something else has the focus.
    property bool hold: false
    /// Whether some of it is marked.
    property bool marked: false

    readonly property var pieces: raw && message.raw ? [{ kind: "text",
        html: `<p style="white-space: pre-wrap; font-family: monospace">${message.raw.replace(/&/g, "&amp;").replace(/</g, "&lt;")}</p>` }]
        // A service that runs since before an update sends it in one.
        : message.parts ?? (message.html ? [{ kind: "text", html: message.html }] : [])
    visible: pieces.length > 0
    implicitHeight: column.implicitHeight
    /// Puts everything in its place now.
    function settle() { column.forceLayout() }

    // The part where the mouse was pressed and the place in its text, and the part where the mouse is now.
    property int from: -1
    property int anchor: 0
    property int to: -1

    function parts() { return pieces.map((piece, i) => each.itemAt(i)).filter((part) => part !== null) }
    function clean(text) { return text.replace(/[\u2028\u2029]/g, "\n") }
    /// All of it, or what is marked.
    function text(onlyMarked) {
        const all = parts(), first = Math.min(from, to), last = Math.max(from, to)
        return all.map((part, i) => {
            if (part.isLine) return onlyMarked && (i <= first || i >= last) ? null : part.piece.text
            if (!onlyMarked) return clean(part.edit.getText(0, part.edit.length))
            return part.edit.selectedText !== "" ? clean(part.edit.selectedText) : null
        }).filter((text) => text !== null).join("\n")
    }
    function deselect() {
        from = to = -1
        for (const part of parts()) part.edit.deselect()
    }
    function selectAll() {
        from = 0
        anchor = 0
        to = pieces.length - 1
        for (const part of parts()) part.edit.selectAll()
    }
    /// Goes back to the text that is marked.
    function focusMarked() {
        for (const part of parts()) if (part.edit.selectedText !== "") return part.edit.forceActiveFocus()
    }
    function check() {
        marked = parts().some((part) => part.edit.selectedText !== "")
    }
    function partAt(y) {
        const all = parts()
        for (let i = 0; i < all.length; i++) if (y < all[i].y + all[i].height + column.spacing / 2) return i
        return all.length - 1
    }

    /// Marks everything between where the mouse was pressed and where it is.
    function spread() {
        if (from < 0 || to < 0) return
        const all = parts(), at = mouse.point.position
        for (let i = 0; i < all.length; i++) {
            const edit = all[i].edit
            if (i === from) {
                if (to !== from) edit.select(anchor, to > from ? edit.length : 0)
            } else if (i === to) {
                const spot = edit.mapFromItem(words, at.x, at.y), place = edit.positionAt(spot.x, spot.y)
                to > from ? edit.select(0, place) : edit.select(edit.length, place)
            } else if (i > Math.min(from, to) && i < Math.max(from, to)) edit.selectAll()
            else edit.deselect()
        }
    }
    Column {
        id: column
        width: parent.width
        spacing: 8
        Repeater {
            id: each
            model: words.pieces.length
            MessagePart {
                required property int index
                width: words.width
                look: words.look
                piece: words.pieces[index]
                edit.onSelectedTextChanged: words.check()
                edit.onActiveFocusChanged: if (!edit.activeFocus && !words.hold) words.deselect()
                edit.Keys.onPressed: (event) => {
                    if (event.matches(StandardKey.Copy)) App.copyText(words.text(true))
                    else if (event.matches(StandardKey.SelectAll)) words.selectAll()
                    else return
                    event.accepted = true
                }
            }
        }
    }
    // Above the text, which would otherwise keep the mouse for itself. It only watches.
    Item {
        anchors.fill: parent
        PointHandler {
            id: mouse
            acceptedDevices: PointerDevice.Mouse
            acceptedButtons: Qt.LeftButton
            onActiveChanged: {
                if (!active) return
                words.deselect()
                const at = point.pressPosition, i = words.partAt(at.y), part = each.itemAt(i)
                if (!part || !part.isText(at.x - part.x, at.y - part.y)) return
                const spot = part.edit.mapFromItem(words, at.x, at.y)
                words.anchor = part.edit.positionAt(spot.x, spot.y)
                words.from = words.to = i
            }
            onPointChanged: {
                if (!active || words.from < 0) return
                const to = words.partAt(point.position.y)
                if (to === words.from && words.to === to) return
                words.to = to
                // The part where it began has its own idea of what is marked, so this comes after it.
                Qt.callLater(words.spread)
            }
        }
    }
}
