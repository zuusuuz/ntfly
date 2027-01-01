import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly
import "qrc:/ntfly/paths.js" as Paths
import "qrc:/ntfly/format.js" as Format

/// Everything needed to send a message, in one place.
Item {
    id: bar
    property Look look: Theme

    // What was not sent yet stays with its topic.
    property var drafts: ({})
    property string draftOf
    property var tags: []
    property int priority: 3
    property string file
    /// The GIF that was picked: { url, name }. A message has room for a file or a GIF.
    property var gif: null
    onFileChanged: if (file !== "") gif = null
    onGifChanged: if (gif) file = ""
    property bool sending: false
    property string note
    property bool failed: false
    readonly property var names: ["Min", "Low", "Default", "High", "Urgent"]
    readonly property bool canSend: !sending && (area.text.trim() !== "" || file !== "" || gif !== null || titleField.text.trim() !== "")

    readonly property bool panelOpen: [titleFlyout, picker, priorityFlyout, whenFlyout, gifs, savedFlyout].some((panel) => panel.opened)
    onPanelOpenChanged: App.panelOpen = panelOpen

    implicitHeight: box.height
    z: 1

    Connections {
        target: App
        function onCurrentChanged() { bar.changeTopic() }
        function onWrite() { if (bar.visible) area.forceActiveFocus() }
        function onAttach(file) { bar.file = file }
        // Ready to type after a look at a picture, too.
        function onEnlargedChanged() { if (!App.enlarged && bar.visible) Qt.callLater(() => area.forceActiveFocus()) }
    }
    Component.onCompleted: changeTopic()
    // Ready to type after coming back from the settings.
    onVisibleChanged: if (visible) area.forceActiveFocus()

    function changeTopic() {
        drafts[draftOf] = { text: area.text, title: titleField.text, tags: tags, priority: priority, file: file, gif: gif, when: whenField.text }
        draftOf = App.current ? `${App.current.server} ${App.current.topic}` : ""
        fill(drafts[draftOf])
        note = ""
        if (visible) area.forceActiveFocus()
    }
    function fill(draft) {
        area.text = draft?.text ?? ""
        titleField.text = draft?.title ?? ""
        tags = draft?.tags ?? []
        priority = draft?.priority ?? 3
        file = draft?.file ?? ""
        gif = draft?.gif ?? null
        whenField.text = draft?.when ?? ""
        for (const flyout of [titleFlyout, picker, priorityFlyout, whenFlyout, gifs, savedFlyout]) flyout.close()
    }

    /// Puts something else in the place of a part of the text.
    function swap(from, to, text) {
        area.remove(from, to)
        area.insert(from, text)
    }
    /// Makes what is selected bold or italic, or else everything. Once more takes it away again.
    function emphasize(style) {
        const old = area.text, now = Format.toggle(old, area.selectionStart, area.selectionEnd, style)
        area.forceActiveFocus()
        if (!now) return
        let same = 0, sameEnd = 0
        while (same < old.length && old[same] === now.text[same]) same++
        while (sameEnd < Math.min(old.length, now.text.length) - same && old[old.length - 1 - sameEnd] === now.text[now.text.length - 1 - sameEnd]) sameEnd++
        swap(same, old.length - sameEnd, now.text.slice(same, now.text.length - sameEnd))
        area.select(now.from, now.to)
    }
    function link() {
        const from = area.selectionStart, to = area.selectionEnd
        area.forceActiveFocus()
        const address = area.text.slice(to).match(/^\]\([^)]*\)/)
        const inner = area.text.slice(from, to) || "link text"
        if (address && from < to && area.text[from - 1] === "[") {
            swap(from - 1, to + address[0].length, inner)
            return area.select(from - 1, to - 1)
        }
        swap(from, to, `[${inner}](https://)`)
        area.select(from + 1, from + 1 + inner.length)
    }
    /// Several lines become a code box.
    function code() {
        const from = area.selectionStart, to = area.selectionEnd, inner = area.text.slice(from, to)
        const box = boxAt(from)
        area.forceActiveFocus()
        if (box) return unbox(box)
        if (inner.includes("\n")) {
            const before = from > 0 && area.text[from - 1] !== "\n" ? "\n" : "", after = area.text[to] === "\n" ? "" : "\n"
            swap(from, to, `${before}\`\`\`\n${inner}\n\`\`\`${after}`)
            area.cursorPosition = from + before.length + 4 + inner.length
        } else if (area.text[from - 1] === "`" && area.text[to] === "`") {
            swap(from - 1, to + 1, inner)
            area.select(from - 1, to - 1)
        } else {
            swap(from, to, `\`${inner}\``)
            area.select(from + 1, to + 1)
        }
    }

    // Code between two lines of ``` is written in a box. These lines stay in the text, but do not show,
    // and the cursor passes over them.
    property var boxes: []
    property int cursorWas: 0
    function boxAt(position) {
        return boxes.find((box) => position >= box.code && position <= box.codeEnd) ?? null
    }
    /// Its code becomes text.
    function unbox(box) {
        const at = area.cursorPosition - box.code, code = area.text.slice(box.code, box.codeEnd)
        swap(box.start, box.end, code)
        area.cursorPosition = box.start + Math.max(0, Math.min(at, code.length))
    }
    function findBoxes() {
        const count = boxes.length
        boxes = Format.boxes(area.text)
        // The first line of a box looks different once its last line is there.
        if (boxes.length !== count) Qt.callLater(highlight)
        Qt.callLater(settle)
    }
    /// Takes the cursor off the lines that do not show.
    function settle() {
        const at = area.cursorPosition, was = cursorWas
        cursorWas = at
        if (area.selectedText !== "") return
        for (const box of boxes) {
            if (at >= box.start && at < box.code) {
                if (was < box.code) area.cursorPosition = box.code
                else if (box.start > 0) area.cursorPosition = box.start - 1
                else {
                    // Room to write above.
                    area.insert(0, "\n")
                    area.cursorPosition = 0
                }
            } else if (at >= box.close && at <= box.end) {
                // Somebody who ends the code by hand leaves the end that was already there.
                const extra = area.text.slice(box.end).match(/^\n```(?=\s*$)/)
                if (extra) area.remove(box.end, box.end + extra[0].length)
                if (was > box.end) area.cursorPosition = box.codeEnd
                else {
                    if (box.end === area.length) area.insert(box.end, "\n")
                    area.cursorPosition = box.end + 1
                }
            }
        }
        cursorWas = area.cursorPosition
    }
    /// A new line in or for a code box. Returns whether that was all.
    function continueCode() {
        const at = area.cursorPosition, text = area.text
        if (area.selectedText !== "") return false
        const start = text.lastIndexOf("\n", at - 1) + 1
        const box = boxAt(at)
        if (!box) {
            const isFence = /^`{3,}[^`]*$/.test(text.slice(start, at)) && (at === text.length || text[at] === "\n")
            if (!isFence) return false
            const after = at === text.length ? "\n" : ""
            area.insert(at, `\n\n${text.slice(start, at).match(/^`+/)[0]}${after}`)
            area.cursorPosition = at + 1
            return true
        }
        // The third new line in a row leaves the box.
        const free = at === box.codeEnd ? text.slice(box.code, at).match(/\n[ \t]*\n[ \t]*$/)?.[0].length ?? 0 : 0
        if (free > 0) {
            area.remove(at - free, at)
            if (box.end - free === area.length) area.insert(area.length, "\n")
            area.cursorPosition = box.end - free + 1
            return true
        }
        area.insert(at, "\n" + text.slice(start, at).match(/^[ \t]*/)[0])
        return true
    }
    /// Deleting next to a line that does not show. Returns whether that was all.
    function deleteAtBox(back) {
        const at = area.cursorPosition, text = area.text
        if (area.selectedText !== "") return false
        for (const box of boxes) {
            if (back && at === box.code) {
                unbox(box)
                return true
            }
            if (back && at === box.end + 1) {
                // An empty line below goes, another one stays.
                if (at < text.length && text[at] === "\n") area.remove(at, at + 1)
                area.cursorPosition = box.codeEnd
                return true
            }
            if (!back && at === box.codeEnd) return true
            if (!back && at === box.start - 1) {
                if (at === 0 || text[at - 1] === "\n") area.remove(at, at + 1)
                return true
            }
        }
        return false
    }
    /// Tab makes four spaces, or moves all selected lines. At the beginning of a line, it goes to the next multiple of four.
    function indent() {
        const from = area.selectionStart, to = area.selectionEnd, text = area.text
        const start = text.lastIndexOf("\n", from - 1) + 1
        if (!text.slice(from, to).includes("\n")) return swap(from, to, " ".repeat(/^ *$/.test(text.slice(start, from)) ? 4 - (from - start) % 4 : 4))
        let count = 0
        for (let at = to - 1; at >= start; at--) {
            if (at !== start && text[at - 1] !== "\n" || text[at] === "\n") continue
            area.insert(at, "    ")
            count++
        }
        area.select(start, to + 4 * count)
    }
    /// Takes away what Tab made before the cursor. Returns whether that was all.
    function deleteIndent() {
        const at = area.cursorPosition, start = area.text.lastIndexOf("\n", at - 1) + 1
        if (area.selectedText !== "" || at - start < 2 || !/^ +$/.test(area.text.slice(start, at))) return false
        area.remove(at - ((at - start) % 4 || 4), at)
        return true
    }
    function list() {
        // Every selected line becomes an item.
        const start = area.text.lastIndexOf("\n", area.selectionStart - 1) + 1
        const end = area.selectionEnd
        for (let at = end; at >= start; at--) {
            if (at === start || area.text[at - 1] === "\n") area.insert(at, "- ")
        }
        openBelow()
        area.forceActiveFocus()
    }

    /// The list item that the cursor is in, or null: where its line starts and ends, and what it begins with.
    function itemAt(position) {
        const text = area.text, start = text.lastIndexOf("\n", position - 1) + 1
        const next = text.indexOf("\n", position), end = next < 0 ? text.length : next
        const [, mark] = text.slice(start, end).match(/^(\s*(?:[-*+]|\d{1,9}[.)]) (?:\[[ xX]\] )?)/) ?? [null, null]
        // Between ``` it is code, whatever it looks like.
        const inCode = (text.slice(0, start).match(/^\s*```/gm) ?? []).length % 2 === 1
        return mark === null || inCode ? null : { start: start, end: end, mark: mark, empty: end - start === mark.length }
    }
    /// Keeps a line free below the list, and one between: without that, markdown takes what is
    /// written there for a part of the last item.
    function openBelow() {
        const cursor = area.cursorPosition
        let last = itemAt(cursor)
        if (!last) return
        for (let next = last; next; next = last.end < area.length ? itemAt(last.end + 1) : null) last = next
        // The item may go on in an indented line.
        if (/^\n[ \t]+\S/.test(area.text.slice(last.end))) return
        const lines = area.text.slice(last.end).match(/^(?:\n[ \t]*(?=\n|$)){0,2}/)[0].split("\n").length - 1
        const more = area.text.slice(last.end + 1).trim() === "" ? 2 - lines : lines === 0 ? 1 : 0
        if (more > 0) area.insert(last.end, "\n".repeat(more))
        area.cursorPosition = cursor
    }
    /// Goes on with the next item. Returns whether the cursor was in a list.
    function continueList() {
        const at = area.cursorPosition, item = area.selectedText === "" ? itemAt(at) : null
        if (!item || at < item.start + item.mark.length) return false
        // Once more on an empty item ends the list.
        if (item.empty) return leaveList()
        const mark = item.mark.replace(/\d+/, (n) => Number(n) + 1).replace(/\[[xX]\]/, "[ ]")
        area.insert(at, `\n${mark}`)
        openBelow()
        return true
    }
    /// Goes from the last item of a list to the free line below. Returns whether the cursor was there.
    function leaveList() {
        const at = area.cursorPosition, item = itemAt(at)
        if (!item || item.end < area.length && itemAt(item.end + 1)) return false
        // A long item has several lines on screen.
        if (area.positionToRectangle(at).y < area.positionToRectangle(item.end).y) return false
        openBelow()
        const after = area.text.slice(item.end).match(/^\n[ \t]*\n/)
        if (!after) return false
        area.cursorPosition = item.end + after[0].length
        if (item.empty) {
            // The free line above stays, unless nothing is above it.
            area.remove(item.start === 0 ? 0 : item.start - 1, item.start === 0 ? area.cursorPosition : item.end)
        }
        return true
    }
    /// What is sent: without the free lines at the end, and without a list item that was never written.
    function finalText() {
        return area.text.replace(/^(?:[ \t]*\n)+/, "").replace(/\s+$/, "").replace(/(\n)\s*(?:[-*+]|\d{1,9}[.)])(?: \[ \])?$/, "").replace(/\s+$/, "")
    }

    function pickFile() {
        App.pickFile("Attach a file", "", (path) => {
            file = path
            area.forceActiveFocus()
        })
    }

    function send() {
        if (!canSend) return
        const at = App.current, delay = whenField.text.trim()
        sending = true
        note = file !== "" ? "Sending the file…" : ""
        failed = false
        App.ask({
            do: "publish", server: at.server, topic: at.topic, title: titleField.text.trim(), message: finalText(),
            tags: tags, priority: priority === 3 ? 0 : priority, delay: delay, file: file === "" ? null : file, attach: gif
        }, (ok, answer) => {
            sending = false
            failed = !ok
            if (at === App.current && App.view === "topic") area.forceActiveFocus()
            // The text stays when it was not sent.
            if (!ok) note = answer
            else {
                if (at === App.current) fill(null)
                else delete drafts[`${at.server} ${at.topic}`]
                note = delay === "" ? "" : `Will be delivered ${new Date(answer * 1000).toLocaleString(Qt.locale(), Locale.ShortFormat)}`
                App.jumpToNewest()
            }
        })
    }

    function highlight() {
        App.backend.highlight(area.textDocument, look.card.muted, look.colors.link, look.card.line)
    }
    Connections {
        target: Theme
        function onColorsChanged() { bar.highlight() }
    }

    Card {
        look: bar.look
        id: box
        readonly property int most: 820
        x: Math.round(Math.max(0, (parent.width - width) / 2))
        width: Math.min(most, parent.width)
        height: column.height
        radius: look.shape.rb
        readonly property bool under: look.shape.under === true
        line: !look.outlines ? "transparent" : area.activeFocus && !under ? look.accent : look.card.line
        // The line that Windows draws below a field, inside its round corners.
        Item {
            visible: box.under
            anchors.bottom: parent.bottom
            width: parent.width
            height: area.activeFocus ? 2 : 1
            clip: true
            Rectangle {
                anchors.bottom: parent.bottom
                width: parent.width
                height: 2 * box.radius
                radius: box.radius
                color: area.activeFocus ? bar.look.accent : bar.look.card.under
            }
        }

        Column {
            id: column
            width: parent.width

            Flickable {
                id: scroll
                width: parent.width
                height: Math.min(200, area.implicitHeight)
                contentHeight: area.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                T.ScrollBar.vertical: ScrollBar { look: bar.look; on: look.card }

                function follow(cursor) {
                    if (cursor.y < contentY) contentY = Math.max(0, cursor.y - 14)
                    else if (cursor.y + cursor.height > contentY + height)
                        contentY = Math.min(contentHeight - height, cursor.y + cursor.height - height + 6)
                }

                T.TextArea {
                    id: area
                    width: scroll.width
                    implicitHeight: Math.max(48, contentHeight + topPadding + bottomPadding)
                    height: Math.max(implicitHeight, scroll.height)
                    leftPadding: 16
                    rightPadding: 16
                    topPadding: 14
                    bottomPadding: 6
                    color: look.card.text
                    selectionColor: look.accent
                    selectedTextColor: look.colors.onAccent
                    selectByMouse: true
                    cursorDelegate: Caret { look: bar.look }
                    wrapMode: TextEdit.Wrap
                    tabStopDistance: 4 * spaces.advanceWidth(" ")
                    FontMetrics { id: spaces; font: area.font }
                    textFormat: TextEdit.PlainText
                    font.family: look.font
                    font.pixelSize: look.textSize
                    Accessible.name: "Message"
                    onCursorRectangleChanged: scroll.follow(cursorRectangle)
                    Component.onCompleted: bar.highlight()
                    onTextChanged: bar.findBoxes()
                    onCursorPositionChanged: Qt.callLater(bar.settle)

                    background: Item {
                        Repeater {
                            model: bar.boxes
                            Rectangle {
                                required property var modelData
                                // Asked again whenever lines may have moved.
                                readonly property var edges: {
                                    area.contentHeight, area.width
                                    const last = area.positionToRectangle(Math.min(modelData.close, area.length))
                                    return [area.positionToRectangle(Math.min(modelData.start, area.length)).y, last.y + last.height]
                                }
                                x: 8
                                y: edges[0] + 4
                                width: area.width - 16
                                height: edges[1] - edges[0] - 8
                                radius: Math.min(look.r, 8)
                                color: look.page.bg
                                border.color: look.card.line
                                Text {
                                    anchors { right: parent.right; rightMargin: 8; top: parent.top; topMargin: 4 }
                                    text: modelData.language
                                    color: look.card.muted
                                    font.family: look.font
                                    font.pixelSize: 11
                                    textFormat: Text.PlainText
                                }
                            }
                        }
                    }

                    Keys.onMenuPressed: areaMenu.showMenu(cursorRectangle.x, cursorRectangle.y + cursorRectangle.height)
                    EditMenu { id: areaMenu; field: area; look: bar.look }
                    Keys.onPressed: (event) => {
                        const ctrl = event.modifiers & Qt.ControlModifier
                        if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                            // The other way round for those who like Enter to start a line.
                            const plain = !ctrl && !(event.modifiers & Qt.ShiftModifier)
                            if (App.prefs.enter === "send" ? !plain && !ctrl : !ctrl) {
                                event.accepted = true
                                // By itself, Shift+Enter would stay in the same paragraph, which the colours go by.
                                if (!bar.continueCode() && !bar.continueList()) bar.swap(area.selectionStart, area.selectionEnd, "\n")
                                return
                            }
                            // Somebody who holds Enter in the title for too long does not want to send yet.
                            if (!event.isAutoRepeat) bar.send()
                        } else if (ctrl && event.key === Qt.Key_B) bar.emphasize("bold")
                        else if (ctrl && event.key === Qt.Key_I) bar.emphasize("italic")
                        else if (ctrl && event.key === Qt.Key_K) bar.link()
                        else if (event.key === Qt.Key_Tab && !event.modifiers) bar.indent()
                        else if (event.key === Qt.Key_Backspace && !event.modifiers && bar.deleteIndent()) {}
                        else if ((event.key === Qt.Key_Backspace || event.key === Qt.Key_Delete) && bar.deleteAtBox(event.key === Qt.Key_Backspace)) {}
                        else if (event.key === Qt.Key_Down && !(event.modifiers & ~Qt.KeypadModifier) && bar.leaveList()) {}
                        else return
                        event.accepted = true
                    }

                    Text {
                        x: 16
                        y: 14
                        visible: area.length === 0 && area.preeditText === ""
                        text: `Message ${App.currentLabel}`
                        color: look.card.muted
                        font: area.font
                        textFormat: Text.PlainText
                    }
                }
            }

            Text {
                visible: text !== ""
                x: 16
                width: parent.width - 32
                topPadding: 4
                bottomPadding: 4
                text: bar.note
                color: bar.failed ? look.colors.hot : look.card.muted
                font.family: look.font
                font.pixelSize: look.smallSize
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
            }

            // Above the buttons, so that these stay where they are when something is added. What
            // is being set already has its place here, so that its panel stays in place as well.
            Flow {
                visible: [titlePill, tagsPill, priorityPill, whenPill, gifPill, filePill].some((pill) => pill.used)
                x: 12
                width: parent.width - 24
                topPadding: 4
                bottomPadding: 2
                spacing: 6

                Pill {
                    look: bar.look
                    id: titlePill
                    what: "title"
                    used: titleFlyout.opened || titleField.text.trim() !== ""
                    text: `Title: ${titleField.text.trim()}`
                    onClicked: titleFlyout.toggle()
                    onRemoved: { titleField.clear(); titleFlyout.close() }
                }
                Pill {
                    look: bar.look
                    id: tagsPill
                    readonly property var first: bar.tags.slice(0, 5)
                    readonly property string names: first.filter((t) => picker.iconOf(t) === "").join(", ")
                    readonly property string more: bar.tags.length > 5 ? ` +${bar.tags.length - 5}` : ""
                    what: "tags"
                    used: picker.opened || bar.tags.length > 0
                    emoji: first.map((t) => picker.iconOf(t)).filter((icon) => icon !== "").join(" ")
                    tail: (names.length > 24 ? `${names.slice(0, 23)}…` : names) + more
                    text: emoji === "" ? `Tags: ${tail}` : "Tags:"
                    onClicked: picker.toggle()
                    onRemoved: { bar.tags = []; picker.close() }
                }
                Pill {
                    look: bar.look
                    id: priorityPill
                    what: "priority"
                    used: priorityFlyout.opened || bar.priority !== 3
                    text: `Priority: ${bar.names[bar.priority - 1]}`
                    ink: bar.priority > 3 ? look.colors.hot : look.card.text
                    onClicked: priorityFlyout.toggle()
                    onRemoved: { bar.priority = 3; priorityFlyout.close() }
                }
                Pill {
                    look: bar.look
                    id: whenPill
                    what: "schedule"
                    used: whenFlyout.opened || whenField.text.trim() !== ""
                    text: `Send: ${whenField.text.trim()}`
                    onClicked: whenFlyout.toggle()
                    onRemoved: { whenField.clear(); whenFlyout.close() }
                }
                Pill {
                    look: bar.look
                    id: gifPill
                    what: "GIF"
                    used: gifs.opened || bar.gif !== null
                    text: `GIF: ${bar.gif?.name.replace(/\.gif$/, "") ?? ""}`
                    onClicked: gifs.toggle()
                    onRemoved: { bar.gif = null; gifs.close() }
                }
                Pill {
                    look: bar.look
                    id: filePill
                    what: "file"
                    used: bar.file !== ""
                    text: `File: ${Paths.name(bar.file)}`
                    onClicked: bar.pickFile()
                    onRemoved: { bar.file = ""; area.forceActiveFocus() }
                }
            }

            Item {
                width: parent.width
                height: tools.height + 16

                Flow {
                    id: tools
                    readonly property string arrows: "row"
                    x: 10
                    y: 6
                    width: parent.width - 20 - sendButton.width - 6
                    spacing: 6

                    Row {
                        id: icons
                        spacing: 6
                        Repeater {
                            model: [
                                { tip: "Bold", stroke: 2.4, path: "M5 3h4.500a3 3 0 0 1 0 6H5zM5 9h5.500a3 3 0 0 1 0 6H5z", run: () => bar.emphasize("bold") },
                                { tip: "Italic", stroke: 1.8, path: "M8 3h6M4 15h6M11 3 7 15", run: () => bar.emphasize("italic") },
                                { tip: "Link", stroke: 1.8, path: "M7.500 10.500a3 3 0 0 0 4.300 0l2.400-2.400a3 3 0 0 0-4.300-4.300l-1 1M10.500 7.500a3 3 0 0 0-4.300 0L3.800 9.900a3 3 0 0 0 4.300 4.300l1-1", run: () => bar.link() },
                                { tip: "Code", stroke: 1.8, path: "M6 5 2 9l4 4M12 5l4 4-4 4", run: () => bar.code() },
                                { tip: "List", stroke: 1.8, path: "M7 4.500h8M7 9h8M7 13.500h8M3 4.500h.01M3 9h.01M3 13.500h.01", run: () => bar.list() }
                            ]
                            Btn {
                                look: bar.look
                                required property var modelData
                                plain: true
                                path: modelData.path
                                stroke: modelData.stroke
                                tip: modelData.tip
                                ink: look.card.muted
                                onClicked: modelData.run()
                            }
                        }
                        Item {
                            // Only between two groups on the same line.
                            opacity: options.y === 0 ? 1 : 0
                            width: 13
                            height: look.control
                            Rectangle {
                                anchors.centerIn: parent
                                width: 1
                                height: 22
                                color: look.card.line
                            }
                        }
                    }

                    Flow {
                        id: options
                        // As wide as they like where there is room, and tighter before they need a second line.
                        readonly property real words: [titleButton, tagsButton, priorityButton, whenButton, gifButton, fileButton, savedButton]
                            .reduce((sum, button) => sum + button.textWidth, 6 * spacing)
                        readonly property int beside: Math.floor((tools.width - icons.width - tools.spacing - words) / 14)
                        readonly property int pad: Math.max(4, Math.min(14, beside >= 7 ? beside : Math.floor((tools.width - words) / 14)))
                        width: Math.min(Math.ceil(words) + 14 * pad + 1, tools.width)
                        spacing: 6

                        // These never change, so that everything stays where it is.
                        Btn {
                            look: bar.look
                            id: titleButton
                            text: "Title"
                            pad: options.pad
                            selected: titleFlyout.opened
                            onClicked: titleFlyout.toggle()
                        }
                        Btn {
                            look: bar.look
                            id: tagsButton
                            text: "Tags"
                            pad: options.pad
                            selected: picker.opened
                            onClicked: picker.toggle()
                        }
                        Btn {
                            look: bar.look
                            id: priorityButton
                            text: "Priority"
                            pad: options.pad
                            selected: priorityFlyout.opened
                            onClicked: priorityFlyout.toggle()
                        }
                        Btn {
                            look: bar.look
                            id: whenButton
                            text: "Schedule"
                            pad: options.pad
                            selected: whenFlyout.opened
                            onClicked: whenFlyout.toggle()
                        }
                        Btn {
                            look: bar.look
                            id: gifButton
                            text: "GIF"
                            pad: options.pad
                            selected: gifs.opened
                            onClicked: gifs.toggle()
                        }
                        Btn {
                            look: bar.look
                            id: fileButton
                            text: "File"
                            pad: options.pad
                            onClicked: bar.pickFile()
                        }
                        Btn {
                            look: bar.look
                            id: savedButton
                            text: "Saved"
                            pad: options.pad
                            selected: savedFlyout.opened
                            onClicked: savedFlyout.toggle()
                        }
                    }
                }

                Btn {
                    look: bar.look
                    id: sendButton
                    anchors { right: parent.right; rightMargin: 10; bottom: parent.bottom; bottomMargin: 10 }
                    primary: bar.canSend
                    enabled: bar.canSend
                    text: "Send"
                    pad: 18
                    weight: Font.DemiBold
                    font.capitalization: look.shape.caps ? Font.AllUppercase : Font.MixedCase
                    onClicked: bar.send()
                }
            }

        }
    }

    Flyout {
        look: bar.look
        id: titleFlyout
        button: titleButton
        pill: titlePill
        within: box
        width: Math.min(360, box.width)
        onOpenedChanged: if (opened) Qt.callLater(titleField.forceActiveFocus)
        onClosed: area.forceActiveFocus()
        Field {
            look: bar.look
            id: titleField
            width: parent.width
            placeholderText: "Title"
            onAccepted: titleFlyout.close()
        }
    }
    TagPicker {
        look: bar.look
        id: picker
        button: tagsButton
        pill: tagsPill
        within: box
        width: Math.min(520, box.width)
        tags: bar.tags
        onChosen: (tags) => bar.tags = tags
        onClosed: area.forceActiveFocus()
    }
    Flyout {
        look: bar.look
        id: priorityFlyout
        button: priorityButton
        pill: priorityPill
        within: box
        width: Math.min(380, box.width)
        onOpenedChanged: if (opened) Qt.callLater(priorities.focusPicked)
        onClosed: area.forceActiveFocus()
        Segments {
            id: priorities
            look: bar.look
            width: parent.width
            choices: bar.names.map((name, i) => ({ value: i + 1, name: name }))
            value: bar.priority
            onPicked: (value) => { bar.priority = value; priorityFlyout.close() }
        }
    }
    Flyout {
        look: bar.look
        id: whenFlyout
        button: whenButton
        pill: whenPill
        within: box
        width: Math.min(360, box.width)
        onOpenedChanged: if (opened) Qt.callLater(whenField.forceActiveFocus)
        onClosed: area.forceActiveFocus()
        Field {
            look: bar.look
            id: whenField
            width: parent.width
            label: "Send"
            placeholderText: "tomorrow, 10am"
            onAccepted: whenFlyout.close()
        }
        Flow {
            width: parent.width
            spacing: 6
            Repeater {
                model: [{ name: "In 30 minutes", when: "30m" }, { name: "In 2 hours", when: "2h" }, { name: "Tomorrow 9am", when: "tomorrow, 9am" }]
                Btn {
                    look: bar.look
                    required property var modelData
                    implicitHeight: 30
                    pad: 10
                    text: modelData.name
                    font.pixelSize: look.smallSize
                    onClicked: { whenField.text = modelData.when; whenFlyout.close() }
                }
            }
        }
    }

    GifPicker {
        look: bar.look
        id: gifs
        button: gifButton
        pill: gifPill
        within: box
        width: Math.min(520, box.width)
        onChosen: (gif) => { bar.gif = gif; close() }
        onClosed: area.forceActiveFocus()
    }

    SavedMessages {
        look: bar.look
        id: savedFlyout
        button: savedButton
        within: box
        width: Math.min(520, box.width)
        written: titleField.text.trim() === "" && bar.finalText() === "" ? null
            : { title: titleField.text.trim(), message: bar.finalText(), tags: bar.tags, priority: bar.priority }
        onEdited: (message) => {
            area.text = message.message
            titleField.text = message.title
            bar.tags = message.tags
            bar.priority = message.priority
            area.cursorPosition = area.length
            area.forceActiveFocus()
        }
        onClosed: area.forceActiveFocus()
    }

    DropArea {
        width: parent.width
        height: parent.height
        keys: ["text/uri-list"]
        onDropped: (drop) => {
            const url = drop.urls.length > 0 ? drop.urls[0].toString() : ""
            if (url.startsWith("file:")) bar.file = Paths.path(url)
        }
    }
}
