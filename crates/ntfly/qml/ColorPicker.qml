import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly

/// Picks a colour. It is shown at once wherever it is used.
T.Popup {
    id: picker

    signal picked(string color)
    property real hue: 0
    property real saturation: 0
    property real brightness: 0
    readonly property color color: Qt.hsva(hue, saturation, brightness, 1)

    function show(color) {
        read(Qt.color(color))
        open()
    }
    function read(color) {
        // Grey has no hue of its own, so the last one stays.
        if (color.hsvHue >= 0) hue = color.hsvHue
        saturation = color.hsvSaturation
        brightness = color.hsvValue
    }
    function tell() {
        code.text = String(color)
        picked(String(color))
    }

    width: 264
    height: 268
    padding: 12
    margins: 8
    focus: true
    onOpened: { code.text = String(color); code.forceActiveFocus(); code.selectAll() }
    background: Card {
        line: Theme.card.line
        radius: Math.min(12, Theme.shape.rc)
        floating: true
    }

    contentItem: Item {
        Rectangle {
            id: field
            width: parent.width
            height: 150
            color: Qt.hsva(picker.hue, 1, 1, 1)
            Rectangle {
                anchors.fill: parent
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0; color: "#ffffffff" }
                    GradientStop { position: 1; color: "#00ffffff" }
                }
            }
            Rectangle {
                anchors.fill: parent
                gradient: Gradient {
                    GradientStop { position: 0; color: "#00000000" }
                    GradientStop { position: 1; color: "#ff000000" }
                }
            }
            Rectangle {
                x: picker.saturation * parent.width - 7
                y: (1 - picker.brightness) * parent.height - 7
                width: 14
                height: 14
                radius: 7
                color: picker.color
                border { width: 2; color: "#ffffff" }
                Rectangle { anchors.fill: parent; anchors.margins: -1; radius: 8; color: "transparent"; border.color: "#80000000" }
            }
            MouseArea {
                anchors.fill: parent
                preventStealing: true
                function move(mouse) {
                    picker.saturation = Math.max(0, Math.min(1, mouse.x / width))
                    picker.brightness = 1 - Math.max(0, Math.min(1, mouse.y / height))
                    picker.tell()
                }
                onPressed: (mouse) => move(mouse)
                onPositionChanged: (mouse) => move(mouse)
            }
        }
        Rectangle {
            id: hues
            y: 162
            width: parent.width
            height: 16
            radius: 8
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: "#ff0000" }
                GradientStop { position: 1 / 6; color: "#ffff00" }
                GradientStop { position: 2 / 6; color: "#00ff00" }
                GradientStop { position: 3 / 6; color: "#00ffff" }
                GradientStop { position: 4 / 6; color: "#0000ff" }
                GradientStop { position: 5 / 6; color: "#ff00ff" }
                GradientStop { position: 1; color: "#ff0000" }
            }
            Rectangle {
                x: picker.hue * (parent.width - width)
                y: -2
                width: 20
                height: 20
                radius: 10
                color: Qt.hsva(picker.hue, 1, 1, 1)
                border { width: 2; color: "#ffffff" }
                Rectangle { anchors.fill: parent; anchors.margins: -1; radius: 11; color: "transparent"; border.color: "#80000000" }
            }
            MouseArea {
                anchors.fill: parent
                anchors.margins: -4
                preventStealing: true
                function move(mouse) {
                    picker.hue = Math.max(0, Math.min(0.999, (mouse.x - 4) / hues.width))
                    picker.tell()
                }
                onPressed: (mouse) => move(mouse)
                onPositionChanged: (mouse) => move(mouse)
            }
        }
        Rectangle {
            y: 196
            width: 48
            height: 38
            radius: Math.min(Theme.r, 8)
            color: picker.color
            border.color: Theme.card.line
        }
        Field {
            id: code
            x: 58
            y: 196
            width: parent.width - x
            Accessible.name: "Colour code"
            onTextEdited: {
                if (!/^#?[0-9a-f]{6}$/i.test(text.trim())) return
                const color = `#${text.trim().replace("#", "").toLowerCase()}`
                picker.read(Qt.color(color))
                picker.picked(color)
            }
            onAccepted: picker.close()
        }
    }
}
