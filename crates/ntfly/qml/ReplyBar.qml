import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly
import "qrc:/ntfly/paths.js" as Paths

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

    implicitHeight: box.height
    z: 1

    Connections {
        target: App
        function onCurrentChanged() { bar.changeTopic() }
        function onAttach(file) { bar.file = file }
    }
    Component.onCompleted: changeTopic()
    // Ready to type after coming back from the settings.
    onVisibleChanged: if (visible) area.forceActiveFocus()

    function changeTopic() {
        drafts[draftOf] = { text: area.text, title: titleField.text, tags: tags, priority: priority, file: file, gif: gif, when: whenField.text }
        draftOf = App.current ? `${App.current.server} ${App.current.topic}` : ""
        fill(drafts[draftOf])
        note = ""
        area.forceActiveFocus()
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

    function wrap(before, after, sample) {
        const from = area.selectionStart, to = area.selectionEnd
        const inner = area.text.slice(from, to) || sample
        area.remove(from, to)
        area.insert(from, before + inner + after)
        area.select(from + before.length, from + before.length + inner.length)
        area.forceActiveFocus()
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
        return area.text.replace(/\s+$/, "").replace(/(\n)\s*(?:[-*+]|\d{1,9}[.)])(?: \[ \])?$/, "").replace(/\s+$/, "")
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
        line: area.activeFocus && !under ? look.accent : look.card.line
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
                    textFormat: TextEdit.PlainText
                    font.family: look.font
                    font.pixelSize: look.textSize
                    Accessible.name: "Message"
                    onCursorRectangleChanged: scroll.follow(cursorRectangle)
                    Component.onCompleted: bar.highlight()

                    Keys.onMenuPressed: areaMenu.showMenu(cursorRectangle.x, cursorRectangle.y + cursorRectangle.height)
                    EditMenu { id: areaMenu; field: area; look: bar.look }
                    Keys.onPressed: (event) => {
                        const ctrl = event.modifiers & Qt.ControlModifier
                        if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                            // The other way round for those who like Enter to start a line.
                            const plain = !ctrl && !(event.modifiers & Qt.ShiftModifier)
                            if (App.prefs.enter === "send" ? !plain && !ctrl : !ctrl) {
                                event.accepted = bar.continueList()
                                return
                            }
                            bar.send()
                        } else if (ctrl && event.key === Qt.Key_B) bar.wrap("**", "**", "bold")
                        else if (ctrl && event.key === Qt.Key_I) bar.wrap("*", "*", "italic")
                        else if (ctrl && event.key === Qt.Key_K) bar.wrap("[", "](https://)", "link text")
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
                    x: 10
                    y: 6
                    width: parent.width - 20 - sendButton.width - 6
                    spacing: 6

                    Row {
                        id: icons
                        spacing: 6
                        Repeater {
                            model: [
                                { tip: "Bold", stroke: 2.4, path: "M5 3h4.500a3 3 0 0 1 0 6H5zM5 9h5.500a3 3 0 0 1 0 6H5z", run: () => bar.wrap("**", "**", "bold") },
                                { tip: "Italic", stroke: 1.8, path: "M8 3h6M4 15h6M11 3 7 15", run: () => bar.wrap("*", "*", "italic") },
                                { tip: "Link", stroke: 1.8, path: "M7.500 10.500a3 3 0 0 0 4.300 0l2.400-2.400a3 3 0 0 0-4.300-4.300l-1 1M10.500 7.500a3 3 0 0 0-4.300 0L3.800 9.900a3 3 0 0 0 4.300 4.300l1-1", run: () => bar.wrap("[", "](https://)", "link text") },
                                { tip: "Code", stroke: 1.8, path: "M6 5 2 9l4 4M12 5l4 4-4 4", run: () => bar.wrap("`", "`", "code") },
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
        onClosed: area.forceActiveFocus()
        Segments {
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
