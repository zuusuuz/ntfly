import QtQuick
import QtQuick.Window
import io.github.zuusuuz.ntfly

/// Shows where typed text goes. Qt's own is one pixel wide, which some screens and scales swallow.
Rectangle {
    id: caret
    property Look look: Theme
    readonly property bool wanted: parent !== null && parent.activeFocus && Window.active
    property bool on: true

    width: 2
    color: parent?.color ?? look.card.text
    opacity: wanted && on ? 1 : 0

    // It stays while the user types.
    function wake() {
        on = true
        blink.restart()
    }
    onXChanged: wake()
    onYChanged: wake()
    onWantedChanged: wake()
    Timer {
        id: blink
        // Half of the time from one appearance to the next. The desktop may not want any blinking.
        interval: Math.max(100, Qt.styleHints.cursorFlashTime / 2)
        running: caret.wanted && Qt.styleHints.cursorFlashTime > 0
        repeat: true
        onTriggered: caret.on = !caret.on
    }
}
