import QtQuick
import QtQuick.Dialogs
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly

/// Everything needed to send a message, in one place.
Item {
    id: bar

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
        for (const flyout of [titleFlyout, picker, priorityFlyout, whenFlyout, gifs]) flyout.close()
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
        area.forceActiveFocus()
    }

    function send() {
        if (!canSend) return
        const at = App.current, delay = whenField.text.trim()
        sending = true
        note = file !== "" ? "Sending the file…" : ""
        failed = false
        App.ask({
            do: "publish", server: at.server, topic: at.topic, title: titleField.text.trim(), message: area.text,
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
        App.backend.highlight(area.textDocument, Theme.card.muted, Theme.colors.link, Theme.card.line)
    }
    Connections {
        target: Theme
        function onColorsChanged() { bar.highlight() }
    }

    Card {
        id: box
        readonly property int most: 820
        x: Math.max(0, (parent.width - width) / 2)
        width: Math.min(most, parent.width)
        height: column.height
        radius: Theme.shape.rb
        line: area.activeFocus ? Theme.accent : Theme.card.line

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
                T.ScrollBar.vertical: ScrollBar { on: Theme.card }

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
                    color: Theme.card.text
                    selectionColor: Theme.accent
                    selectedTextColor: Theme.colors.onAccent
                    selectByMouse: true
                    wrapMode: TextEdit.Wrap
                    textFormat: TextEdit.PlainText
                    font.family: Theme.font
                    font.pixelSize: Theme.textSize
                    Accessible.name: "Message"
                    onCursorRectangleChanged: scroll.follow(cursorRectangle)
                    Component.onCompleted: bar.highlight()

                    Keys.onPressed: (event) => {
                        const ctrl = event.modifiers & Qt.ControlModifier
                        if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                            if (event.modifiers & Qt.ShiftModifier) return
                            bar.send()
                        } else if (ctrl && event.key === Qt.Key_B) bar.wrap("**", "**", "bold")
                        else if (ctrl && event.key === Qt.Key_I) bar.wrap("*", "*", "italic")
                        else if (ctrl && event.key === Qt.Key_K) bar.wrap("[", "](https://)", "link text")
                        else return
                        event.accepted = true
                    }

                    Text {
                        x: 16
                        y: 14
                        visible: area.length === 0 && area.preeditText === ""
                        text: `Message ${App.currentLabel}`
                        color: Theme.card.muted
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
                color: bar.failed ? Theme.colors.hot : Theme.card.muted
                font.family: Theme.font
                font.pixelSize: Theme.smallSize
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
                    id: titlePill
                    what: "title"
                    used: titleFlyout.opened || titleField.text.trim() !== ""
                    text: `Title: ${titleField.text.trim()}`
                    onClicked: titleFlyout.toggle()
                    onRemoved: { titleField.clear(); titleFlyout.close() }
                }
                Pill {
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
                    id: priorityPill
                    what: "priority"
                    used: priorityFlyout.opened || bar.priority !== 3
                    text: `Priority: ${bar.names[bar.priority - 1]}`
                    ink: bar.priority > 3 ? Theme.colors.hot : Theme.card.text
                    onClicked: priorityFlyout.toggle()
                    onRemoved: { bar.priority = 3; priorityFlyout.close() }
                }
                Pill {
                    id: whenPill
                    what: "schedule"
                    used: whenFlyout.opened || whenField.text.trim() !== ""
                    text: `Send: ${whenField.text.trim()}`
                    onClicked: whenFlyout.toggle()
                    onRemoved: { whenField.clear(); whenFlyout.close() }
                }
                Pill {
                    id: gifPill
                    what: "GIF"
                    used: gifs.opened || bar.gif !== null
                    text: `GIF: ${bar.gif?.name.replace(/\.gif$/, "") ?? ""}`
                    onClicked: gifs.toggle()
                    onRemoved: { bar.gif = null; gifs.close() }
                }
                Pill {
                    id: filePill
                    what: "file"
                    used: bar.file !== ""
                    text: `File: ${bar.file.split("/").pop()}`
                    onClicked: fileDialog.open()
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
                                required property var modelData
                                plain: true
                                path: modelData.path
                                stroke: modelData.stroke
                                tip: modelData.tip
                                ink: Theme.card.muted
                                onClicked: modelData.run()
                            }
                        }
                        Item {
                            // Only between two groups on the same line.
                            opacity: options.y === 0 ? 1 : 0
                            width: 13
                            height: Theme.control
                            Rectangle {
                                anchors.centerIn: parent
                                width: 1
                                height: 22
                                color: Theme.card.line
                            }
                        }
                    }

                    Flow {
                        id: options
                        // As wide as they like where there is room, and tighter before they need a second line.
                        readonly property real words: [titleButton, tagsButton, priorityButton, whenButton, gifButton, fileButton]
                            .reduce((sum, button) => sum + button.textWidth, 5 * spacing)
                        readonly property int beside: Math.floor((tools.width - icons.width - tools.spacing - words) / 12)
                        readonly property int pad: Math.max(4, Math.min(14, beside >= 7 ? beside : Math.floor((tools.width - words) / 12)))
                        width: Math.min(Math.ceil(words) + 12 * pad + 1, tools.width)
                        spacing: 6

                        // These never change, so that everything stays where it is.
                        Btn {
                            id: titleButton
                            text: "Title"
                            pad: options.pad
                            selected: titleFlyout.opened
                            onClicked: titleFlyout.toggle()
                        }
                        Btn {
                            id: tagsButton
                            text: "Tags"
                            pad: options.pad
                            selected: picker.opened
                            onClicked: picker.toggle()
                        }
                        Btn {
                            id: priorityButton
                            text: "Priority"
                            pad: options.pad
                            selected: priorityFlyout.opened
                            onClicked: priorityFlyout.toggle()
                        }
                        Btn {
                            id: whenButton
                            text: "Schedule"
                            pad: options.pad
                            selected: whenFlyout.opened
                            onClicked: whenFlyout.toggle()
                        }
                        Btn {
                            id: gifButton
                            text: "GIF"
                            pad: options.pad
                            selected: gifs.opened
                            onClicked: gifs.toggle()
                        }
                        Btn {
                            id: fileButton
                            text: "File"
                            pad: options.pad
                            onClicked: fileDialog.open()
                        }
                    }
                }

                Btn {
                    id: sendButton
                    anchors { right: parent.right; rightMargin: 10; bottom: parent.bottom; bottomMargin: 10 }
                    primary: bar.canSend
                    enabled: bar.canSend
                    text: "Send"
                    pad: 18
                    font.weight: Font.DemiBold
                    font.capitalization: Theme.shape.caps ? Font.AllUppercase : Font.MixedCase
                    onClicked: bar.send()
                }
            }

        }
    }

    Flyout {
        id: titleFlyout
        button: titleButton
        pill: titlePill
        within: box
        width: Math.min(360, box.width)
        onOpenedChanged: if (opened) Qt.callLater(titleField.forceActiveFocus)
        onClosed: area.forceActiveFocus()
        Field {
            id: titleField
            width: parent.width
            placeholderText: "Title"
            onAccepted: titleFlyout.close()
        }
    }
    TagPicker {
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
        id: priorityFlyout
        button: priorityButton
        pill: priorityPill
        within: box
        width: Math.min(380, box.width)
        onClosed: area.forceActiveFocus()
        Segments {
            width: parent.width
            choices: bar.names.map((name, i) => ({ value: i + 1, name: name }))
            value: bar.priority
            onPicked: (value) => { bar.priority = value; priorityFlyout.close() }
        }
    }
    Flyout {
        id: whenFlyout
        button: whenButton
        pill: whenPill
        within: box
        width: Math.min(360, box.width)
        onOpenedChanged: if (opened) Qt.callLater(whenField.forceActiveFocus)
        onClosed: area.forceActiveFocus()
        Field {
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
                    required property var modelData
                    implicitHeight: 30
                    pad: 10
                    text: modelData.name
                    font.pixelSize: Theme.smallSize
                    onClicked: { whenField.text = modelData.when; whenFlyout.close() }
                }
            }
        }
    }

    GifPicker {
        id: gifs
        button: gifButton
        pill: gifPill
        within: box
        width: Math.min(520, box.width)
        onChosen: (gif) => { bar.gif = gif; close() }
        onClosed: area.forceActiveFocus()
    }

    FileDialog {
        id: fileDialog
        title: "Attach a file"
        onAccepted: { bar.file = decodeURIComponent(selectedFile.toString().replace(/^file:\/\//, "")); area.forceActiveFocus() }
    }
    DropArea {
        width: parent.width
        height: parent.height
        keys: ["text/uri-list"]
        onDropped: (drop) => {
            const url = drop.urls.length > 0 ? drop.urls[0].toString() : ""
            if (url.startsWith("file:///")) bar.file = decodeURIComponent(url.slice(7))
        }
    }
}
