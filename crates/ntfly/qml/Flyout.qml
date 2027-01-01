import QtQuick
import QtQuick.Window
import io.github.zuusuuz.ntfly

/// A small panel above the message box. Nothing else moves for it.
Item {
    id: flyout
    property Look look: Theme

    property bool opened: false
    /// What opens and closes it.
    property Item button
    /// Shows what was set, and opens this as well.
    property Item pill
    /// What it is above the middle of.
    property Item within
    default property alias content: column.data
    signal closed()

    visible: opened
    height: panel.height
    y: -height - 8
    z: 10

    function place() {
        if (!opened) return
        x = Math.round(within.mapToItem(parent, 0, 0).x + (within.width - width) / 2)
    }
    function show() {
        // It would lie on top.
        App.notice = null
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
    readonly property string arrows: "row"
    /// Whoever is done here goes on writing, or back to the button.
    function tabOut(back) {
        close()
        if (back) button.forceActiveFocus(Qt.BacktabFocusReason)
    }

    // A click anywhere else closes it. Its button and pill do that by themselves.
    MouseArea {
        parent: flyout.opened ? flyout.Window.contentItem : flyout
        anchors.fill: parent
        visible: flyout.opened
        z: 0
        onPressed: (mouse) => {
            const over = (item) => item.contains(mapToItem(item, mouse.x, mouse.y))
            mouse.accepted = false
            if (![panel, flyout.button, flyout.pill].some((item) => item && over(item))) Qt.callLater(flyout.close)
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
