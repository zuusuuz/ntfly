import QtQuick
import QtQuick.Window
import io.github.zuusuuz.ntfly

/// A small panel above the button that opens it. Nothing else moves for it.
Item {
    id: flyout
    property Look look: Theme

    property bool opened: false
    property Item button
    /// Shows what was set, and opens this as well.
    property Item pill
    /// What it must stay inside of, from side to side.
    property Item within
    default property alias content: column.data
    signal closed()

    visible: opened
    height: panel.height
    y: -height - 8
    z: 10

    function place() {
        if (!opened) return
        const start = within.mapToItem(parent, 0, 0).x
        x = Math.max(start, Math.min(button.mapToItem(parent, 0, 0).x, start + within.width - width))
    }
    function show() {
        opened = true
        place()
        forceActiveFocus()
    }
    function close() {
        if (!opened) return
        opened = false
        closed()
    }
    function toggle() {
        opened ? close() : show()
    }
    onWidthChanged: place()
    Connections {
        target: flyout.within
        function onWidthChanged() { flyout.place() }
    }
    Keys.onEscapePressed: close()

    // A click anywhere else closes it. Its button and pill do that by themselves.
    MouseArea {
        parent: flyout.opened ? flyout.Window.contentItem : flyout
        anchors.fill: parent
        visible: flyout.opened
        z: 0
        onPressed: (mouse) => {
            const over = (item) => item.contains(mapToItem(item, mouse.x, mouse.y))
            mouse.accepted = false
            if (![panel, flyout.button, flyout.pill].some(over)) Qt.callLater(flyout.close)
        }
    }

    Card {
        look: flyout.look
        id: panel
        width: parent.width
        height: column.height + 28
        line: look.card.line
        floating: true

        // Clicks between the buttons must not reach the messages behind.
        MouseArea { anchors.fill: parent; hoverEnabled: true; onWheel: (wheel) => wheel.accepted = true }

        Column {
            id: column
            x: 14
            y: 14
            width: parent.width - 28
            spacing: 10
        }
    }
}
