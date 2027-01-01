pragma Singleton
import QtQuick
import "qrc:/ntfly/themes.js" as Themes

/// The look of the window.
Look {
    id: theme

    // Set by App, which knows the user's choices.
    property var prefs: ({ theme: "original", mode: "dark", own: {} })
    /// The desktop's own setting: "dark", "light", or empty if it has none.
    property string systemMode
    property string desktop: "other"
    property var kde: ({})

    readonly property SystemPalette system: SystemPalette {}
    readonly property bool systemIsDark: systemMode !== "" ? systemMode === "dark"
        : system.window.hslLightness < 0.5

    readonly property string desktopTheme: Themes.BY_DESKTOP[desktop]
    readonly property bool automatic: prefs.theme === "auto"

    name: automatic ? desktopTheme : prefs.theme
    dark: prefs.mode === "system" ? systemIsDark : prefs.mode === "dark"
    owns: prefs.own
    square: prefs.square === true
    outlines: prefs.outlines !== false
    desktopColors: prefs.kde ? kde : ({})
    /// The header is the title bar as well. Windows has its own way to place windows side by side, which needs its frame.
    readonly property bool bare: shape.bar !== undefined && Qt.platform.os !== "windows"
}
