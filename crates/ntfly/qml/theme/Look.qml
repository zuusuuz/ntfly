import QtQuick
import "qrc:/ntfly/themes.js" as Themes

/// One look, for a part of the window or for all of it. The colours themselves are in themes.js.
QtObject {
    id: look

    property string name: "original"
    property bool dark: true
    /// The user's own colours, by theme and mode.
    property var owns: ({})
    /// The colours that KDE's settings hold, if they should be used.
    property var desktopColors: ({})
    /// Corners that are not round, and no lines around messages, fields and buttons.
    property bool square: false
    property bool outlines: true

    readonly property string mode: dark ? "dark" : "light"
    readonly property string slot: `${name}-${mode}`
    // As texts, because those only count as changed when they are different. Other settings
    // would otherwise make the whole window work out its colours again.
    readonly property string ownText: JSON.stringify(owns[slot] ?? {})
    readonly property string givenText: JSON.stringify(Themes.fromDesktop(name, mode, desktopColors))
    readonly property var own: JSON.parse(ownText)
    /// What the desktop makes of this theme's colours. Empty if it has nothing to say about them.
    readonly property var given: JSON.parse(givenText)

    readonly property var shape: Themes.shape(name, square, outlines)
    readonly property var colors: Themes.resolve(name, mode, given, own, shape)
    readonly property var page: colors.page
    readonly property var side: colors.side
    readonly property var head: colors.head
    readonly property var card: colors.card
    readonly property color accent: colors.accent

    readonly property string font: {
        const installed = Qt.fontFamilies()
        return shape.fonts.find((f) => installed.includes(f)) ?? Qt.application.font.family
    }
    readonly property string emojiFont: Qt.platform.os === "windows" ? "Segoe UI Emoji" : "Noto Color Emoji"
    readonly property int r: shape.r
    readonly property int textSize: 14
    readonly property int smallSize: 13
    readonly property int control: 36
    readonly property FontMetrics small: FontMetrics {
        font.family: look.font
        font.pixelSize: look.smallSize
    }
}
