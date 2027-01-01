import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly
import "qrc:/ntfly/themes.js" as Themes

/// Settings: themes and colours.
Column {
    id: page
    spacing: 36

    Section {
        name: "Theme"

        Toggle {
            width: parent.width
            implicitHeight: 44
            text: "Match my desktop"
            help: `You are on ${Themes.DESKTOP_NAMES[Theme.desktop]}, so Ntfly uses the ${Themes.THEMES[Theme.desktopTheme].name} theme `
                + "and follows your desktop's light or dark setting."
            value: Theme.automatic
            onFlipped: (on) => {
                App.setPref("theme", on ? "auto" : Theme.name)
                if (on) App.setPref("mode", "system")
            }
        }
        Grid {
            id: themes
            readonly property string arrows: "list"
            width: parent.width
            columns: Math.max(2, Math.floor((width + 10) / 106))
            spacing: 10
            Repeater {
                model: Themes.IDS
                T.AbstractButton {
                    id: choice
                    required property string modelData
                    readonly property var colors: Themes.palette(modelData, Theme.mode, App.prefs.kde ? Themes.fromDesktop(modelData, Theme.mode, Theme.kde) : {}, App.prefs.own[`${modelData}-${Theme.mode}`] ?? {})
                    readonly property int corner: Theme.square ? 0 : Math.min(7, Themes.THEMES[modelData].rc)
                    readonly property bool picked: Theme.name === modelData
                    readonly property bool current: picked
                    width: Math.floor((themes.width - 10 * (themes.columns - 1)) / themes.columns)
                    height: 100
                    hoverEnabled: true
                    focusPolicy: Qt.TabFocus
                    Accessible.name: Themes.THEMES[modelData].name
                    Accessible.role: Accessible.RadioButton
                    Accessible.checked: picked
                    onClicked: App.setPref("theme", modelData)
                    background: Rectangle {
                        radius: Theme.r
                        color: choice.hovered ? Theme.card.soft : "transparent"
                        border.width: 2
                        border.color: choice.visualFocus ? Theme.card.text : choice.picked ? Theme.accent : "transparent"
                    }
                    contentItem: Item {
                        // A small picture of the window.
                        Rectangle {
                            x: 6
                            y: 6
                            width: parent.width - 12
                            height: 60
                            radius: Math.min(6, Theme.r)
                            color: choice.colors.side
                            border.color: Theme.card.line
                            Rectangle {
                                x: Math.round(parent.width * 0.3)
                                y: 1
                                width: parent.width - x - 1
                                height: parent.height - 2
                                radius: Math.max(0, parent.radius - 1)
                                color: choice.colors.bg
                                // Its left corners belong to the sidebar's edge.
                                Rectangle { width: 6; height: parent.height; color: parent.color }
                                Rectangle {
                                    x: 7
                                    y: 21
                                    width: parent.width - 14
                                    height: 14
                                    radius: choice.corner
                                    color: choice.colors.card
                                    border.color: choice.colors.line
                                    border.width: Theme.outlines && Themes.THEMES[choice.modelData].cardLine ? 1 : 0
                                }
                                Rectangle {
                                    x: 7
                                    y: 40
                                    width: Math.round(parent.width * 0.45)
                                    height: 12
                                    radius: Math.min(6, choice.corner)
                                    color: choice.colors.accent
                                }
                            }
                        }
                        Words {
                            x: 8
                            y: 72
                            width: parent.width - 12
                            text: Themes.THEMES[choice.modelData].name
                            wrapMode: Text.NoWrap
                            elide: Text.ElideRight
                        }
                    }
                }
            }
        }
        Segments {
            width: parent.width
            implicitHeight: 40
            choices: [{ value: "system", name: "System" }, { value: "light", name: "Light" }, { value: "dark", name: "Dark" }]
            value: App.prefs.mode
            onPicked: (value) => App.setPref("mode", value)
        }
        Toggle {
            width: parent.width
            implicitHeight: 44
            text: "Square corners"
            help: "Messages, buttons, fields and menus get square corners in every theme."
            value: Theme.square
            onFlipped: (on) => App.setPref("square", on)
        }
        Toggle {
            width: parent.width
            implicitHeight: 44
            text: "Outlines"
            help: "The thin lines around messages, buttons and fields. Urgent and highlighted messages always keep theirs."
            value: Theme.outlines
            onFlipped: (on) => App.setPref("outlines", on)
        }
        Toggle {
            visible: Theme.bare
            width: parent.width
            implicitHeight: 44
            text: "Minimise and maximise buttons"
            help: "Shows both beside the close button at the top right. Without them, double-click the header to maximise the window."
            value: App.prefs.frameButtons === true
            onFlipped: (on) => App.setPref("frameButtons", on)
        }
        Column {
            width: parent.width
            spacing: 10
            Item {
                width: parent.width
                height: Theme.control
                Words {
                    anchors.verticalCenter: parent.verticalCenter
                    text: "Colours"
                    font.weight: Font.DemiBold
                }
                Btn {
                    anchors.right: parent.right
                    text: "Reset colours"
                    enabled: Object.keys(Theme.own).length > 0
                    onClicked: App.resetColors()
                }
            }
            Grid {
                id: colours
                readonly property string arrows: "list"
                width: parent.width
                columns: Math.max(1, Math.floor(width / 200))
                rowSpacing: 4
                Repeater {
                    model: [["accent", "Accent"], ["bg", "Background"], ["side", "Sidebar"], ["head", "Header"], ["card", "Messages"], ["hot", "Urgent"]]
                    T.AbstractButton {
                        id: colour
                        required property var modelData
                        width: Math.floor(colours.width / colours.columns)
                        height: 44
                        focusPolicy: Qt.TabFocus
                        Accessible.name: `${modelData[1]} colour`
                        onClicked: {
                            picker.key = modelData[0]
                            const at = colour.mapToItem(picker.parent, 0, colour.height)
                            picker.x = at.x
                            picker.y = at.y
                            picker.show(swatch.color)
                        }
                        contentItem: Item {
                            Rectangle {
                                id: swatch
                                anchors.verticalCenter: parent.verticalCenter
                                width: 44
                                height: 32
                                radius: Math.min(Theme.r, 8)
                                color: Themes.palette(Theme.name, Theme.mode, Theme.given, Theme.own)[colour.modelData[0]]
                                border.width: colour.visualFocus ? 2 : 1
                                border.color: colour.visualFocus ? Theme.accent : Theme.card.muted
                            }
                            Words {
                                x: 56
                                anchors.verticalCenter: parent.verticalCenter
                                text: colour.modelData[1]
                            }
                        }
                    }
                }
            }
            Words {
                width: parent.width
                text: "Text adjusts by itself to stay readable on the colours you pick."
                color: Theme.card.muted
                font.pixelSize: Theme.smallSize
            }
        }
        Toggle {
            visible: Theme.desktop === "kde" && Themes.takesDesktopColors(Theme.name)
            width: parent.width
            implicitHeight: 44
            text: "Use my desktop's colours"
            help: Object.keys(Theme.given).length > 0 || !App.prefs.kde
                ? "Takes the colours from KDE's settings, so that the window matches its title bar."
                : `Your desktop's colours are not ${Theme.mode}, so Ntfly shows the theme's own colours.`
            value: App.prefs.kde
            onFlipped: (on) => App.setPref("kde", on)
        }
        ColorPicker {
            id: picker
            property string key
            parent: T.Overlay.overlay
            onPicked: (color) => App.setColor(key, color)
        }
    }
}
