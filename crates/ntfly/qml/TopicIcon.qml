import QtQuick
import io.github.zuusuuz.ntfly
import "qrc:/ntfly/themes.js" as Themes
import "qrc:/ntfly/icons.js" as Icons

/// The icon of a topic: the usual one, one of ours, a letter or two, or a picture.
Item {
    id: icon
    property Look look: Theme

    property var on: look.side
    property string name
    /// As in the configuration file: empty, the name of an icon, "text:…" or "image".
    property string kind
    property string color
    property string picture
    /// Always on a coloured tile, whatever the theme.
    property bool solid: false
    property int size: 24

    readonly property bool lettered: kind.startsWith("text:")
    readonly property bool pictured: kind === "image" && picture !== ""
    readonly property var preset: {
        const app = kind.startsWith("app-") ? App.backend.appIcon(kind) : ""
        return app !== "" ? { svg: app, filled: true } : Icons.BY_NAME[kind] ?? null
    }
    readonly property bool tiled: solid || lettered || color !== "" || look.shape.icons === "tile"
    readonly property string back: color !== "" ? color : Themes.tile(name)
    readonly property color ink: !tiled ? on.muted : Themes.contrast("#ffffff", back) >= 2.6 ? "#ffffff" : "#111316"

    width: size
    height: size
    Rectangle {
        anchors.fill: parent
        visible: icon.tiled && !icon.pictured
        radius: icon.look.square ? 0 : Math.round(icon.size * 0.29)
        color: icon.back
    }
    Icon {
        visible: !icon.lettered && !icon.pictured
        anchors.centerIn: parent
        // Without a tile around it, there is room for a larger one.
        size: Math.round(icon.size * (icon.preset ? icon.tiled ? 0.67 : 0.75 : 0.67))
        box: icon.preset ? 24 : 16
        stroke: icon.preset ? 2 : 1.7
        color: icon.ink
        svg: icon.preset?.svg ?? ""
        filled: icon.preset?.filled ?? false
        path: icon.preset ? "" : "M2.500 3.500h11v7.500H7.500L4.500 13.500V11h-2z"
    }
    Text {
        id: letters
        readonly property bool emoji: /[^\u0000-\u2bff\u3000-\ud7ff\uf900-\ufaff\uff00-\uffef]/.test(text)
        visible: icon.lettered
        anchors.centerIn: parent
        text: icon.lettered ? icon.kind.slice(5) : ""
        color: icon.ink
        font.family: emoji ? "Noto Color Emoji" : icon.look.font
        font.pixelSize: Math.round(icon.size * (emoji ? 0.62 : text.length > 1 ? 0.46 : 0.6))
        font.weight: Font.DemiBold
        textFormat: Text.PlainText
    }
    Image {
        visible: icon.pictured
        anchors.fill: parent
        source: icon.pictured ? "file://" + icon.picture.split("/").map(encodeURIComponent).join("/") : ""
        fillMode: Image.PreserveAspectFit
        mipmap: true
    }
}
