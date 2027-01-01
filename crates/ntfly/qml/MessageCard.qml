import QtQuick
import io.github.zuusuuz.ntfly
import "qrc:/ntfly/themes.js" as Themes

Item {
    id: item
    property Look look: Theme

    property var message
    /// The oldest and the newest message in the list.
    property bool first
    property bool last

    readonly property bool joined: look.shape.join === true
    readonly property bool urgent: message.priority === 5
    property string note
    property bool busy: false
    /// Whether moving pictures move.
    property bool playing: true
    /// It is among the deleted ones, and can only be brought back or removed for good.
    property bool deleted: false
    readonly property string arrows: "row"
    /// Whether Tab stops at its buttons.
    property bool reachable: true
    /// The keyboard is at it.
    property bool focused: false

    function asText(text) {
        return text.replace(/&/g, "&amp;").replace(/</g, "&lt;")
    }
    /// The name of the message's topic, where messages of all topics are shown.
    readonly property string topicName: App.all && !deleted ? App.labelOf(message.server, message.topic) : ""

    /// The day stands above the message already.
    property bool underDay: false
    /// What the time takes from the first line. The buttons for the menu and to delete the message are beside it.
    readonly property int timeRoom: width - 20 - (deleted ? day.x - 10 : (source.visible ? source.x : more.x) - 4)
    /// The colour of a rule that marks the message.
    readonly property string mark: message.highlight ?? ""

    height: Math.ceil(Math.max(content.implicitHeight + 28, day.y + day.height + 13))

    // The list gives its cards from message to message.
    /// Whether to load the file. Until then, `spare` is kept free for it.
    property bool files: true
    property real spare: 0
    readonly property real pictureHeight: holder.item?.pictureHeight ?? 0
    /// The user is doing something with it.
    readonly property bool inUse: menuOpen || busy || body.marked || title.selectedText !== ""
    /// How strongly it is tinted, to be found among the others.
    property real glow: 0
    function point() { glowing.restart() }
    SequentialAnimation {
        id: glowing
        PropertyAction { target: item; property: "glow"; value: 1 }
        PauseAnimation { duration: 700 }
        NumberAnimation { target: item; property: "glow"; to: 0; duration: 900; easing.type: Easing.InOutQuad }
    }
    /// Shows another message.
    function renew(to, room) {
        glowing.stop()
        glow = 0
        files = false
        note = ""
        body.deselect()
        title.deselect()
        body.raw = false
        spare = room
        message = to
    }
    /// The same message has changed.
    function change(to) {
        const had = files
        if (JSON.stringify(message.file) !== JSON.stringify(to.file)) files = false
        message = to
        files = had
    }
    /// Puts everything in its place now, instead of with the next frame.
    function settle() {
        holder.item?.settle()
        body.settle()
        actions.forceLayout()
        content.forceLayout()
    }

    function press(action) {
        note = ""
        if (action.kind === "view") return App.openLink(action.value)
        if (action.kind === "copy") return App.copyText(action.value)
        busy = true
        App.ask({ do: "act", server: message.server, topic: message.topic, sequence: message.sequence, index: action.index },
            (ok, why) => {
                busy = false
                note = ok ? `Done: ${action.label}` : `${action.label} did not work: ${why}`
            })
    }

    property bool menuOpen: false
    function openMenu() { showMenu(more, 0, more.height + 2, holder.item !== null) }
    readonly property string rawIcon: "M6.500 5L2.500 9l4 4M11.500 5l4 4-4 4"
    /// The menu is only made when it is asked for. With `file`, it also has what can be done with that.
    function showMenu(on, x, y, file) {
        const m = message, files = file ? holder.item.entries() : [], selected = body.text(true) || title.selectedText
        const own = deleted ? [] : [
            ...(selected !== "" ? [{ name: "Copy selection", path: "M6.500 6.500h8v8h-8zM11.500 6.500v-3h-8v8h3", run: () => App.copyText(selected) }] : []),
            ...(m.code ? [{ name: `Copy ${m.code}`, path: "M6.500 6.500h8v8h-8zM11.500 6.500v-3h-8v8h3", run: () => App.copyText(m.code) }] : []),
            ...(body.pieces.length > 0 || m.title !== "" ? [{ name: "Copy text", path: "M6.500 6.500h8v8h-8zM11.500 6.500v-3h-8v8h3", run: () => App.copyText(wholeText()) }] : []),
            ...(m.raw ? [{ name: body.raw ? "Show formatted message" : "Show raw message", path: rawIcon, run: () => body.raw = !body.raw }] : []),
            { name: m.pinned ? "Unpin" : "Pin to the top", path: "M6.500 2.500h5l-.7 5 2.700 2.500h-9L7.200 7.500zM9 10v5.500", run: () => App.pin(m, !m.pinned) },
            null,
            ...(m.snoozed ? [{ name: "Cancel the snooze", path: "M9 2.500a6.500 6.500 0 1 0 0 13 6.500 6.500 0 0 0 0-13zM9 5.500V9l2.500 1.500", run: () => App.snooze(m, null) }] : [
                { name: "Snooze for 1 hour", path: "M9 2.500a6.500 6.500 0 1 0 0 13 6.500 6.500 0 0 0 0-13zM9 5.500V9l2.500 1.500", run: () => App.snooze(m, Math.round(Date.now() / 1000) + 3600) },
                { name: "Snooze until the morning", path: "M9 2.500a6.500 6.500 0 1 0 0 13 6.500 6.500 0 0 0 0-13zM9 5.500V9l2.500 1.500", run: () => App.snooze(m, App.nextMorning()) },
                { name: "Snooze for…", path: "M9 2.500a6.500 6.500 0 1 0 0 13 6.500 6.500 0 0 0 0-13zM9 5.500V9l2.500 1.500", run: () => {
                    menu.asks = true
                    App.askHowLong("Show the popup again in", "Snooze", "It comes back", (seconds) => App.snooze(m, Math.round(Date.now() / 1000) + seconds))
                } }]),
            null,
            { name: "Delete", bad: true, path: "M3 4.500h12M7 4.500V3h4v1.500M4.500 4.500l.7 10.500h7.600l.7-10.500", run: () => App.remove(m.server, m.topic, m.sequence) }
        ]
        const entries = [...files, ...(files.length > 0 && own.length > 0 ? [null] : []), ...own]
        if (entries.length === 0) return
        menuOpen = true
        const menu = menuOf.createObject(item, { entries: entries })
        menu.popup(on, x, y)
    }
    function focusMarked() {
        if (body.marked) body.focusMarked()
        else if (title.selectedText !== "") title.forceActiveFocus()
    }
    function wholeText() {
        return [message.title, body.text(false)].filter((t) => t !== "").join("\n").trim()
    }
    Component {
        id: menuOf
        Menu {
            look: item.look
            /// An entry opened a dialog, which needs the focus.
            property bool asks: false
            // Its entries still have to do their work.
            onClosed: {
                // Back to the marked text, which is unmarked once the user goes elsewhere.
                if (!asks) item.focusMarked()
                item.menuOpen = false
                destroy(500)
            }
        }
    }
    TapHandler {
        acceptedButtons: Qt.RightButton
        onTapped: (point) => {
            const at = holder.mapFromItem(item, point.position.x, point.position.y)
            item.showMenu(item, point.position.x, point.position.y, holder.item !== null && holder.contains(at))
        }
    }
    HoverHandler { id: hover }

    /// How much of its height there is room for. Its surface ends there, with its corners and its line.
    property real room: height
    readonly property bool cut: room < height

    Card {
        id: surface
        look: item.look
        width: parent.width
        height: Math.max(0, Math.min(item.height, item.room))
        lineWidth: item.focused ? 2 : 1
        line: item.focused ? look.accent : item.mark !== "" ? item.mark : item.urgent ? look.colors.hot : look.colors.cardLine
        readonly property color plain: item.mark !== "" ? Themes.mix(item.mark, item.look.card.bg, 0.16) : item.look.card.bg
        fill: item.glow > 0 ? Qt.tint(plain, Qt.alpha(item.look.accent, 0.3 * item.glow)) : plain
        radius: item.look.square ? 0 : item.joined ? 6 : item.look.shape.rc
        // Where little of it is left, the corners become smaller with it.
        readonly property int upper: item.joined && item.first && !item.look.square ? 20 : radius
        readonly property int lower: item.joined && item.last && !item.look.square ? 20 : radius
        readonly property real part: Math.min(1, height / Math.max(1, upper + lower))
        topRadius: Math.floor(upper * part)
        bottomRadius: Math.floor(lower * part)
    }

    // Ends where the surface ends. Hints of the buttons may reach over the top.
    Item {
        y: -60
        width: parent.width
        height: surface.height + 60
        clip: item.cut
        Item {
            y: 60
            width: parent.width
            // The buttons and the time are level with the first line, and always in the same place from the right.
            // The text looks very different from what was sent.
            Btn {
                id: source
                look: item.look
                x: more.x - width - 2
                y: remove.y
                z: 1
                implicitHeight: 26
                visible: !!item.message.raw && !item.deleted
                opacity: hover.hovered || item.focused || visualFocus ? 1 : 0
                plain: true
                path: item.rawIcon
                stroke: 1.5
                ink: body.raw ? look.accent : look.card.muted
                tip: body.raw ? "Show formatted message" : "Show raw message"
                onClicked: body.raw = !body.raw
            }
            Btn {
                id: more
                look: item.look
                x: day.x - width - (day.text !== "" ? 4 : 0)
                y: remove.y
                z: 1
                implicitHeight: 26
                visible: !item.deleted
                opacity: hover.hovered || item.focused || visualFocus ? 1 : 0
                plain: true
                path: "M9 4h.01M9 9h.01M9 14h.01"
                stroke: 2.6
                ink: look.card.muted
                Accessible.name: "More"
                onClicked: item.openMenu()
            }
            Btn {
                id: remove
                look: item.look
                x: parent.width - width - 6
                y: day.y + Math.round((day.height - height) / 2)
                z: 1
                implicitHeight: 26
                visible: !item.deleted
                opacity: hover.hovered || item.focused || visualFocus ? 1 : 0
                plain: true
                path: "M5 5l8 8M13 5l-8 8"
                stroke: 1.5
                ink: look.card.muted
                tip: "Delete"
                onClicked: App.remove(item.message.server, item.message.topic, item.message.sequence)
            }
            Text {
                id: day
                x: time.x - (text !== "" ? width + 10 : 4)
                y: content.y + Math.round((heading.lead ? title.baselineOffset : heading.visible ? info.baselineOffset : 14) - baselineOffset)
                text: App.dateBeside(item.message.time, item.underDay)
                color: look.card.muted
                font.family: look.font
                font.pixelSize: look.smallSize
                textFormat: Text.PlainText
            }
            Text {
                id: time
                x: (item.deleted ? parent.width - 20 : remove.x - 8) - width
                y: day.y
                width: Math.ceil(Math.max(implicitWidth, look.small.advanceWidth(App.widestTime)))
                horizontalAlignment: Text.AlignRight
                text: App.timeOnly(item.message.time)
                color: look.card.muted
                font.family: look.font
                font.pixelSize: look.smallSize
                textFormat: Text.PlainText
            }
        }
    }

    // Where it is cut, its line lies above what it holds.
    Rectangle {
        visible: item.cut && surface.line.a > 0
        z: 1
        x: surface.bottomRadius
        y: surface.height - height
        width: parent.width - 2 * x
        height: surface.lineWidth
        color: surface.line
    }

    Column {
        id: content
        x: 20
        y: 13
        width: parent.width - 40
        height: item.cut ? Math.max(0, surface.height - y) : implicitHeight
        clip: item.cut
        spacing: 6

        // The title with its icons and the priority. What else there is to say is on a line below.
        Item {
            id: heading
            visible: lead || info.text !== ""
            width: parent.width
            height: !lead ? info.height : title.height + (info.text !== "" ? 2 + info.height : 0)
            readonly property bool lead: title.text !== "" || icons.text !== "" || priority.visible
            readonly property int start: icons.text !== "" ? icons.width + 7 : 0
            readonly property int besides: start + (priority.visible ? priority.width + 12 : 0)
            Text {
                id: icons
                visible: text !== ""
                anchors.baseline: title.baseline
                text: item.message.icons
                font.family: item.look.emojiFont
                font.pixelSize: 15
            }
            // Can be marked and copied, like the text below.
            TextEdit {
                id: title
                visible: parent.lead
                x: parent.start
                width: Math.min(implicitWidth, parent.width - parent.besides - item.timeRoom)
                text: item.message.title
                color: look.card.text
                font.family: look.font
                font.pixelSize: 16
                font.weight: Font.DemiBold
                wrapMode: TextEdit.Wrap
                textFormat: TextEdit.PlainText
                readOnly: true
                selectByMouse: true
                activeFocusOnPress: true
                selectionColor: look.accent
                selectedTextColor: look.colors.onAccent
                // The menu takes the focus, but what it is about to copy stays marked.
                persistentSelection: true
                onActiveFocusChanged: if (!activeFocus && !item.menuOpen) deselect()
                Keys.onPressed: (event) => {
                    if (!event.matches(StandardKey.Copy) || selectedText === "") return
                    App.copyText(selectedText)
                    event.accepted = true
                }
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
            Text {
                id: priority
                visible: item.message.priority !== 3
                anchors.baseline: title.baseline
                x: title.text !== "" ? title.x + title.width + 10 : parent.start
                text: ["", "Min", "Low", "", "High", "Urgent"][item.message.priority]
                color: item.message.priority > 3 ? look.colors.hot : look.card.muted
                font.family: look.font
                font.pixelSize: look.smallSize
                font.weight: Font.DemiBold
            }
            Text {
                id: info
                visible: text !== ""
                y: parent.lead ? title.height + 2 : 0
                width: Math.min(implicitWidth, parent.width - (parent.lead ? 0 : item.timeRoom))
                elide: Text.ElideRight
                text: [item.topicName && `<a href="topic">${item.asText(item.topicName)}</a>`, ...item.message.tags.map(item.asText),
                    item.message.pinned ? "Pinned" : "", item.message.sent ? "Sent from here" : ""].filter((t) => t !== "").join(" · ")
                color: look.card.muted
                linkColor: look.colors.link
                font.family: look.font
                font.pixelSize: look.smallSize
                textFormat: Text.StyledText
                onLinkActivated: App.open(item.message.server, item.message.topic, item.message)
                HoverHandler {
                    enabled: info.hoveredLink !== ""
                    cursorShape: Qt.PointingHandCursor
                }
            }
        }

        MessageText {
            id: body
            look: item.look
            message: item.message
            hold: item.menuOpen
            // Without a title, the text begins beside the time.
            width: parent.width - (heading.visible ? 0 : item.timeRoom)
        }

        Item {
            visible: !item.files && item.message.file !== null
            width: 1
            height: item.spare
        }
        Loader {
            id: holder
            visible: active
            active: item.files && item.message.file !== null
            width: parent.width - (heading.visible || body.visible ? 0 : item.timeRoom)
            // Inside, `item` would be the loader's own.
            readonly property var message: item.message
            readonly property bool playing: item.playing
            readonly property real spare: item.spare
            readonly property Look look: item.look
            sourceComponent: Attachment {
                look: holder.look
                message: holder.message
                spare: holder.spare
                playing: holder.playing
            }
        }

        Flow {
            id: actions
            visible: !item.deleted && (item.message.actions.length > 0 || item.message.click !== null || item.message.code !== null)
            width: parent.width
            topPadding: 6
            spacing: 8
            Btn {
                look: item.look
                visible: item.message.code !== null
                text: `Copy ${item.message.code}`
                pad: 16
                ink: look.colors.button
                weight: Font.Medium
                onClicked: App.copyText(item.message.code)
            }
            Repeater {
                model: item.message.actions
                Btn {
                    look: item.look
                    required property var modelData
                    text: modelData.label
                    enabled: !item.busy
                    pad: 16
                    ink: look.colors.button
                    weight: Font.Medium
                    font.capitalization: look.shape.caps ? Font.AllUppercase : Font.MixedCase
                    copies: modelData.kind === "copy" ? modelData.value : ""
                    link: modelData.address ?? (modelData.kind === "view" ? modelData.value : "")
                    onClicked: item.press(modelData)
                }
            }
            Btn {
                look: item.look
                visible: item.message.click !== null
                text: "Open link"
                link: item.message.click ?? ""
                pad: 16
                ink: look.colors.button
                weight: Font.Medium
                font.capitalization: look.shape.caps ? Font.AllUppercase : Font.MixedCase
                onClicked: App.openLink(item.message.click)
            }
        }
        Flow {
            visible: item.deleted
            width: parent.width
            topPadding: 4
            spacing: 8
            Btn {
                look: item.look
                text: "Restore"
                ink: look.colors.button
                onClicked: App.restore(item.message.server, item.message.topic, item.message.sequence)
            }
            Btn {
                look: item.look
                text: "Delete permanently"
                plain: true
                ink: look.colors.hot
                onClicked: App.purge(item.message.server, item.message.topic, item.message.sequence)
            }
        }
        Text {
            visible: text !== "" && !item.deleted
            width: parent.width
            text: [item.message.snoozed ? `Snoozed: the popup comes back ${App.momentText(item.message.snoozed)}` : "",
                item.message.expires && !item.message.pinned ? `This login code is deleted ${App.momentText(item.message.expires)}` : ""].filter((t) => t !== "").join("  ·  ")
            color: look.card.muted
            font.family: look.font
            font.pixelSize: look.smallSize
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
        }
        Text {
            visible: text !== ""
            width: parent.width
            text: item.note
            color: look.card.muted
            font.family: look.font
            font.pixelSize: look.smallSize
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
        }
    }
}
