pragma Singleton
import QtQuick
import "qrc:/ntfly/themes.js" as Themes

/// The look in use. The colours themselves are in themes.js.
QtObject {
    id: theme

    // Set by App, which knows the user's choices.
    property var prefs: ({ theme: "original", mode: "dark", own: {} })
    /// The desktop's own setting: "dark", "light", or empty if it has none.
    property string systemMode
    property string desktop: "other"

    readonly property SystemPalette system: SystemPalette {}
    readonly property bool systemIsDark: systemMode !== "" ? systemMode === "dark"
        : system.window.hslLightness < 0.5

    readonly property string desktopTheme: Themes.BY_DESKTOP[desktop]
    readonly property bool automatic: prefs.theme === "auto"
    readonly property string id_: automatic ? desktopTheme : prefs.theme
    readonly property bool dark: prefs.mode === "system" ? systemIsDark : prefs.mode === "dark"
    readonly property string mode: dark ? "dark" : "light"
    readonly property string slot: id_ + "-" + mode
    readonly property var own: prefs.own[slot] ?? ({})

    readonly property var shape: Themes.THEMES[id_]
    readonly property var colors: Themes.resolve(id_, mode, own)
    readonly property var page: colors.page
    readonly property var side: colors.side
    readonly property var head: colors.head
    readonly property var card: colors.card
    readonly property color accent: colors.accent

    readonly property string font: {
        const installed = Qt.fontFamilies()
        return shape.fonts.find((f) => installed.includes(f)) ?? Qt.application.font.family
    }
    readonly property int r: shape.r
    readonly property int textSize: 14
    readonly property int smallSize: 13
    readonly property int control: 36
}
