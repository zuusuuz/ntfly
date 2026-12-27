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
    property bool sending: false
    property string note
    property bool failed: false
    readonly property var names: ["Min", "Low", "Default", "High", "Urgent"]
    readonly property bool canSend: !sending && (area.text.trim() !== "" || file !== "" || titleField.text.trim() !== "")

    implicitHeight: box.height
    z: 1

    Connections {
        target: App
        function onCurrentChanged() { bar.changeTopic() }
    }
    Component.onCompleted: changeTopic()

    function changeTopic() {
        drafts[draftOf] = { text: area.text, title: titleField.text, tags: tags, priority: priority, file: file, when: whenField.text }
        draftOf = App.current ? `${App.current.server} ${App.current.topic}` : ""
        fill(drafts[draftOf])
        note = ""
        area.forceActiveFocus()
    }
    function fill(draft) {
        area.text = draft?.text ?? ""
        titleField.text = draft?.title ?? ""
        titleField.open = titleField.text !== ""
        tags = draft?.tags ?? []
        priority = draft?.priority ?? 3
        priorityChoice.open = false
        file = draft?.file ?? ""
        whenField.text = draft?.when ?? ""
        whenField.open = whenField.text !== ""
        picker.close()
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
            tags: tags, priority: priority === 3 ? 0 : priority, delay: delay, file: file === "" ? null : file
        }, (ok, answer) => {
            sending = false
            failed = !ok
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

            Item {
                visible: bar.file !== ""
                width: parent.width
                height: 44
                Btn {
                    x: 12
                    y: 12
                    width: Math.min(implicitWidth, parent.width - 24)
                    height: 32
                    text: `${bar.file.split("/").pop()}   ×`
                    tip: "Remove the file"
                    onClicked: bar.file = ""
                }
            }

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
                        text: `Message ${App.current?.topic ?? ""}`
                        color: Theme.card.muted
                        font: area.font
                        textFormat: Text.PlainText
                    }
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
                        width: 13
                        height: Theme.control
                        Rectangle {
                            anchors.centerIn: parent
                            width: 1
                            height: 22
                            color: Theme.card.line
                        }
                    }

                    // Each of these turns into its field, right where the button was.
                    Btn {
                        visible: !titleField.open
                        text: "Title"
                        onClicked: { titleField.open = true; titleField.forceActiveFocus() }
                    }
                    Field {
                        id: titleField
                        property bool open: false
                        visible: open
                        width: 200
                        implicitHeight: Theme.control
                        label: "Title"
                        onAccepted: area.forceActiveFocus()
                        onActiveFocusChanged: if (!activeFocus && text === "") open = false
                    }

                    Btn {
                        id: tagsButton
                        selected: picker.opened
                        readonly property var shown: bar.tags.slice(0, 4)
                        readonly property string names: shown.filter((t) => picker.iconOf(t) === "").join(", ")
                        readonly property string more: bar.tags.length > 4 ? ` +${bar.tags.length - 4}` : ""
                        emoji: shown.map((t) => picker.iconOf(t)).filter((icon) => icon !== "").join(" ")
                        tail: names + more
                        text: bar.tags.length === 0 ? "Tags" : emoji === "" ? `Tags: ${tail}` : "Tags:"
                        onClicked: picker.opened ? picker.close() : picker.open()
                    }

                    Btn {
                        visible: !priorityChoice.open
                        text: bar.priority === 3 ? "Priority" : `Priority: ${bar.names[bar.priority - 1]}`
                        ink: bar.priority > 3 ? Theme.colors.hot : Theme.card.text
                        onClicked: priorityChoice.open = true
                    }
                    Segments {
                        id: priorityChoice
                        property bool open: false
                        visible: open
                        even: false
                        choices: bar.names.map((name, i) => ({ value: i + 1, name: name }))
                        value: bar.priority
                        onPicked: (value) => { bar.priority = value; open = false; area.forceActiveFocus() }
                    }

                    Btn {
                        visible: !whenField.open
                        text: "Schedule"
                        onClicked: { whenField.open = true; whenField.forceActiveFocus() }
                    }
                    Field {
                        id: whenField
                        property bool open: false
                        visible: open
                        width: 200
                        implicitHeight: Theme.control
                        label: "Send"
                        placeholderText: "tomorrow, 10am"
                        onAccepted: area.forceActiveFocus()
                        onActiveFocusChanged: if (!activeFocus && text === "") open = false
                    }

                    Btn {
                        text: "File"
                        onClicked: fileDialog.open()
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

            Text {
                visible: text !== ""
                x: 16
                width: parent.width - 32
                bottomPadding: 12
                text: bar.note
                color: bar.failed ? Theme.colors.hot : Theme.card.muted
                font.family: Theme.font
                font.pixelSize: Theme.smallSize
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
            }
        }
    }

    TagPicker {
        id: picker
        x: box.x
        y: -height - 8
        width: Math.min(520, box.width)
        tags: bar.tags
        onChosen: (tags) => bar.tags = tags
        onClosed: area.forceActiveFocus()
    }

    FileDialog {
        id: fileDialog
        title: "Attach a file"
        onAccepted: bar.file = decodeURIComponent(selectedFile.toString().replace(/^file:\/\//, ""))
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
