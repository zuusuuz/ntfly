import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly

Item {
    id: item

    property var message
    /// The oldest and the newest message in the list.
    property bool first
    property bool last

    readonly property bool joined: Theme.shape.join === true
    readonly property bool urgent: message.priority === 5
    property string note
    property bool busy: false
    /// Whether moving pictures move.
    property bool playing: true

    function asText(text) {
        return text.replace(/&/g, "&amp;").replace(/</g, "&lt;")
    }
    /// The name of the message's topic, where messages of all topics are shown.
    readonly property string topicName: {
        if (!App.all) return ""
        const topic = App.servers.find((s) => s.server.url === message.server)?.topics.find((t) => t.name === message.topic)
        return topic ? App.label(topic) : message.topic
    }

    height: content.height + 28

    function timeText(seconds) {
        const at = new Date(seconds * 1000), now = new Date()
        const days = Math.round((new Date(now).setHours(0, 0, 0, 0) - new Date(at).setHours(0, 0, 0, 0)) / 86400000)
        const clock = at.toLocaleTimeString(Qt.locale(), Qt.locale().timeFormat(Locale.ShortFormat).replace(":ss", ""))
        if (days === 0) return clock
        if (days === 1) return `Yesterday ${clock}`
        return `${at.toLocaleDateString(Qt.locale(), Locale.ShortFormat)} ${clock}`
    }
    function press(action) {
        note = ""
        if (action.kind === "view") return App.openLink(action.value)
        if (action.kind === "copy") {
            clipboard.text = action.value
            clipboard.selectAll()
            clipboard.copy()
            note = "Copied"
            return
        }
        busy = true
        App.ask({ do: "act", server: message.server, topic: message.topic, sequence: message.sequence, index: action.index },
            (ok, why) => {
                busy = false
                note = ok ? `Done: ${action.label}` : `${action.label} did not work: ${why}`
            })
    }

    TextEdit { id: clipboard; visible: false }
    HoverHandler { id: hover }

    Card {
        anchors.fill: parent
        line: item.urgent ? Theme.colors.hot : Theme.colors.cardLine
        radius: item.joined ? 6 : Theme.shape.rc
        topRadius: item.joined && item.first ? 20 : radius
        bottomRadius: item.joined && item.last ? 20 : radius
    }

    Btn {
        x: parent.width - width - 5
        y: 8
        z: 1
        implicitHeight: 26
        opacity: hover.hovered || visualFocus ? 1 : 0
        plain: true
        path: "M5 5l8 8M13 5l-8 8"
        stroke: 1.5
        ink: Theme.card.muted
        tip: "Delete"
        onClicked: App.remove(item.message.server, item.message.topic, item.message.sequence)
    }

    Column {
        id: content
        x: 20
        y: 13
        width: parent.width - 40
        spacing: 6

        // Title, priority and time share a line while they fit.
        Item {
            id: heading
            width: parent.width
            height: !lead ? meta.height : split ? title.height + 2 + meta.height : Math.max(title.height, meta.height)
            // Whether anything but the time is there.
            readonly property bool lead: title.text !== "" || icons.text !== "" || priority.visible
            readonly property int start: icons.text !== "" ? icons.width + 7 : 0
            readonly property int besides: start + (priority.visible ? priority.width + 12 : 0)
            // The room on the right is for the button that deletes the message.
            readonly property int room: width - besides - meta.implicitWidth - 24
            readonly property bool split: lead && room < (title.text === "" ? 0 : Math.min(title.implicitWidth, 200))
            Text {
                id: icons
                visible: text !== ""
                anchors.baseline: title.baseline
                text: item.message.icons
                font.family: "Noto Color Emoji"
                font.pixelSize: 15
            }
            Text {
                id: title
                visible: parent.lead
                x: parent.start
                width: Math.min(implicitWidth, parent.split ? parent.width - parent.besides - 12 : parent.room)
                text: item.message.title
                color: Theme.card.text
                font.family: Theme.font
                font.pixelSize: 16
                font.weight: Font.DemiBold
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
                Accessible.role: Accessible.Heading
            }
            Text {
                id: priority
                visible: item.message.priority !== 3
                anchors.baseline: title.baseline
                x: title.text !== "" ? title.x + title.width + 10 : parent.start
                text: ["", "Min", "Low", "", "High", "Urgent"][item.message.priority]
                color: item.message.priority > 3 ? Theme.colors.hot : Theme.card.muted
                font.family: Theme.font
                font.pixelSize: Theme.smallSize
                font.weight: Font.DemiBold
            }
            Text {
                id: meta
                readonly property bool below: parent.split || !parent.lead
                x: below ? 0 : parent.width - width - 12
                y: !parent.lead ? 0 : parent.split ? title.height + 2 : title.baselineOffset - baselineOffset
                width: Math.min(implicitWidth, parent.width - 12)
                elide: Text.ElideRight
                text: [item.topicName && `<a href="topic">${item.asText(item.topicName)}</a>`, ...item.message.tags.map(item.asText),
                    item.message.sent ? "Sent from here" : "", item.timeText(item.message.time)].filter((t) => t !== "").join(" · ")
                color: Theme.card.muted
                linkColor: Theme.colors.link
                font.family: Theme.font
                font.pixelSize: Theme.smallSize
                textFormat: Text.StyledText
                onLinkActivated: App.open(item.message.server, item.message.topic)
                HoverHandler {
                    enabled: meta.hoveredLink !== ""
                    cursorShape: Qt.PointingHandCursor
                }
            }
        }

        // Wide code and tables scroll sideways inside the message.
        Flickable {
            id: scroll
            visible: item.message.html !== ""
            width: parent.width
            // The last paragraph ends with a space that only belongs between paragraphs.
            height: body.implicitHeight - 6 + (interactive ? 14 : 0)
            contentWidth: Math.max(width, body.contentWidth)
            contentHeight: height
            interactive: body.contentWidth > width + 1
            flickableDirection: Flickable.HorizontalFlick
            boundsBehavior: Flickable.StopAtBounds
            clip: interactive
            T.ScrollBar.horizontal: ScrollBar { on: Theme.card }

            TextEdit {
                id: body
                width: scroll.width
                text: `<style>
                    p, pre, ul, ol, table, blockquote { margin-top: 0; margin-bottom: 6px }
                    p, li { line-height: 122% }
                    ul, ol { margin-left: -20px }
                    h1, h2, h3, h4, h5, h6 { font-size: 17px; font-weight: 600; margin-top: 0; margin-bottom: 6px }
                    a { color: ${Theme.colors.link} }
                    code { font-family: monospace; background-color: ${Theme.card.line} }
                    pre { background-color: ${Theme.page.bg} }
                    blockquote { color: ${Theme.card.muted}; font-style: italic; margin-left: 12px; margin-right: 0 }
                    td, th { padding: 4px 10px }
                    </style>` + item.message.html.replace(/<pre><code[^>]*>/g, "<pre>").replace(/\n?<\/code><\/pre>/g, "</pre>")
                textFormat: TextEdit.RichText
                readOnly: true
                selectByMouse: true
                activeFocusOnPress: true
                color: Theme.card.text
                selectionColor: Theme.accent
                selectedTextColor: Theme.colors.onAccent
                font.family: Theme.font
                font.pixelSize: Theme.textSize
                wrapMode: TextEdit.Wrap
                onLinkActivated: (link) => App.openLink(link)
                onActiveFocusChanged: if (!activeFocus) deselect()
                HoverHandler {
                    enabled: body.hoveredLink !== ""
                    cursorShape: Qt.PointingHandCursor
                }
            }
        }

        Loader {
            id: holder
            visible: active
            active: item.message.file !== null
            width: parent.width
            // Inside, `item` would be the loader's own.
            readonly property var message: item.message
            readonly property bool playing: item.playing
            sourceComponent: Attachment {
                message: holder.message
                playing: holder.playing
            }
        }

        Flow {
            visible: item.message.actions.length > 0 || item.message.click !== null
            width: parent.width
            topPadding: 6
            spacing: 8
            Repeater {
                model: item.message.actions
                Btn {
                    required property var modelData
                    text: modelData.label
                    enabled: !item.busy
                    pad: 16
                    ink: Theme.colors.button
                    font.weight: Font.Medium
                    font.capitalization: Theme.shape.caps ? Font.AllUppercase : Font.MixedCase
                    onClicked: item.press(modelData)
                }
            }
            Btn {
                visible: item.message.click !== null
                text: "Open link"
                pad: 16
                ink: Theme.colors.button
                font.weight: Font.Medium
                font.capitalization: Theme.shape.caps ? Font.AllUppercase : Font.MixedCase
                onClicked: App.openLink(item.message.click)
            }
        }
        Text {
            visible: text !== ""
            width: parent.width
            text: item.note
            color: Theme.card.muted
            font.family: Theme.font
            font.pixelSize: Theme.smallSize
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
        }
    }
}
