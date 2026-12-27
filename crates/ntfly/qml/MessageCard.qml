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

    height: content.height + 28

    function timeText(seconds) {
        const at = new Date(seconds * 1000), now = new Date()
        const days = Math.round((new Date(now).setHours(0, 0, 0, 0) - new Date(at).setHours(0, 0, 0, 0)) / 86400000)
        const clock = at.toLocaleTimeString(Qt.locale(), Qt.locale().timeFormat(Locale.ShortFormat).replace(":ss", ""))
        if (days === 0) return clock
        if (days === 1) return `Yesterday ${clock}`
        return `${at.toLocaleDateString(Qt.locale(), Locale.ShortFormat)} ${clock}`
    }
    function sizeText(bytes) {
        if (!bytes) return "Attachment"
        const units = ["B", "KB", "MB", "GB"]
        let i = 0
        for (; bytes >= 1000 && i < 3; i++) bytes /= 1000
        return `${bytes.toFixed(bytes < 10 && i > 0 ? 1 : 0)} ${units[i]}`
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
        App.ask({ do: "act", server: App.current.server, topic: App.current.topic, sequence: message.sequence, index: action.index },
            (ok, why) => {
                busy = false
                note = ok ? `Done: ${action.label}` : `${action.label} did not work: ${why}`
            })
    }

    TextEdit { id: clipboard; visible: false }

    Card {
        anchors.fill: parent
        line: item.urgent ? Theme.colors.hot : Theme.colors.cardLine
        radius: item.joined ? 6 : Theme.shape.rc
        topRadius: item.joined && item.first ? 20 : radius
        bottomRadius: item.joined && item.last ? 20 : radius
    }

    Column {
        id: content
        x: 20
        y: 13
        width: parent.width - 40
        spacing: 6

        // Title, priority and time share a line while they fit.
        Item {
            width: parent.width
            height: Math.max(title.height, meta.height)
            readonly property int start: icons.visible ? icons.width + 7 : 0
            Text {
                id: icons
                visible: text !== ""
                anchors.baseline: title.visible ? title.baseline : meta.baseline
                text: item.message.icons
                font.family: "Noto Color Emoji"
                font.pixelSize: 15
            }
            Text {
                id: title
                visible: text !== ""
                x: parent.start
                width: Math.min(implicitWidth, parent.width - x - meta.implicitWidth - (priority.visible ? priority.width + 12 : 0) - 12)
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
                anchors.baseline: title.visible ? title.baseline : meta.baseline
                x: title.visible ? title.x + title.width + 10 : parent.start
                text: ["", "Min", "Low", "", "High", "Urgent"][item.message.priority]
                color: item.message.priority > 3 ? Theme.colors.hot : Theme.card.muted
                font.family: Theme.font
                font.pixelSize: Theme.smallSize
                font.weight: Font.DemiBold
            }
            Text {
                id: meta
                anchors.right: title.visible || priority.visible || icons.visible ? parent.right : undefined
                anchors.baseline: title.visible ? title.baseline : undefined
                text: [...item.message.tags, item.message.sent ? "Sent from here" : "", item.timeText(item.message.time)]
                    .filter((t) => t !== "").join(" · ")
                color: Theme.card.muted
                font.family: Theme.font
                font.pixelSize: Theme.smallSize
                textFormat: Text.PlainText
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

        Btn {
            visible: item.message.file !== null
            enabled: !!item.message.file?.url
            text: item.message.file ? `${item.message.file.name}   ${item.sizeText(item.message.file.size)}` : ""
            width: Math.min(implicitWidth, parent.width)
            line: Theme.card.line
            onClicked: App.openLink(item.message.file.url)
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
