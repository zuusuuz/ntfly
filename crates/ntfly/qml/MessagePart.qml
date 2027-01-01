import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly

/// A piece of a message: text, a box of code, a table, or a line across it.
Item {
    id: part
    property Look look: Theme
    /// As the service describes it: { kind, html, count, text }.
    property var piece
    readonly property string kind: piece?.kind ?? "text"
    readonly property bool isLine: kind === "line"
    readonly property bool boxed: kind === "code"
    readonly property alias edit: body
    readonly property bool scrolls: !isLine && across.contentWidth > across.width
    readonly property int side: boxed ? 10 : 0
    readonly property int edge: boxed ? 7 : 0

    implicitHeight: isLine ? lines.height + 12 : across.height

    /// Whether the mouse is where text can be marked, and not on the scroll bar.
    function isText(x, y) { return !isLine && !bar.pressed && body.contains(body.mapFromItem(part, x, y)) }
    onPieceChanged: across.contentX = 0

    Rectangle {
        visible: part.boxed
        anchors.fill: parent
        radius: part.look.square ? 0 : Math.min(8, part.look.shape.rc)
        color: part.look.page.bg
    }

    // What is too wide scrolls sideways by itself, and the rest of the message stays where it is.
    Flickable {
        id: across
        visible: !part.isLine
        width: parent.width
        // The last paragraph ends with a space that only belongs between paragraphs.
        height: body.height - (part.boxed ? 0 : 6) + 2 * part.edge + (part.scrolls ? 10 : 0)
        readonly property real needed: (part.boxed ? body.implicitWidth : body.contentWidth) + 2 * part.side
        contentWidth: needed > width + 1 ? needed : width
        contentHeight: height
        interactive: part.scrolls
        flickableDirection: Flickable.HorizontalFlick
        boundsBehavior: Flickable.StopAtBounds
        clip: interactive
        T.ScrollBar.horizontal: ScrollBar {
            id: bar
            look: part.look
            on: part.look.card
        }

        TextEdit {
            id: body
            x: part.side
            y: part.edge
            width: part.boxed ? Math.max(implicitWidth, across.width - 2 * part.side) : across.width
            text: part.isLine ? "" : `<style>
                p, ul, ol, table, blockquote { margin-top: 0; margin-bottom: 6px }
                p, li { line-height: 122% }
                ul, ol { margin-left: -20px }
                h1, h2, h3, h4, h5, h6 { font-size: 17px; font-weight: 600; margin-top: 0; margin-bottom: 6px }
                h6 { font-size: 12px; font-weight: 400; color: ${look.card.muted} }
                a { color: ${look.colors.link} }
                code { font-family: monospace; background-color: ${look.card.line} }
                pre { margin-top: 0; margin-bottom: ${part.boxed ? "0" : "6px; background-color: " + look.page.bg} }
                blockquote { color: ${look.card.muted}; font-style: italic; margin-left: 12px; margin-right: 0 }
                td, th { padding: 4px 10px }
                </style>` + (part.piece?.html ?? "")
            textFormat: TextEdit.RichText
            readOnly: true
            tabStopDistance: 4 * look.small.advanceWidth(" ")
            selectByMouse: true
            activeFocusOnPress: true
            color: look.card.text
            selectionColor: look.accent
            selectedTextColor: look.colors.onAccent
            font.family: look.font
            font.pixelSize: look.textSize
            wrapMode: part.boxed ? TextEdit.NoWrap : TextEdit.Wrap
            onLinkActivated: (link) => App.openLink(link)
            onHoveredLinkChanged: App.pointAt(body, hoveredLink)
            // The menu takes the focus, but what it is about to copy stays marked.
            persistentSelection: true
            HoverHandler {
                enabled: body.hoveredLink !== ""
                cursorShape: Qt.PointingHandCursor
            }
        }
    }

    Column {
        id: lines
        visible: part.isLine
        y: 6
        width: parent.width
        spacing: 3
        Accessible.role: Accessible.Separator
        Repeater {
            model: part.isLine ? part.piece.count : 0
            Rectangle {
                width: lines.width
                height: 1
                color: part.look.card.muted
                opacity: 0.7
            }
        }
    }
}
