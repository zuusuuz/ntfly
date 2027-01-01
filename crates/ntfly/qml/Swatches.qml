import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly
import "qrc:/ntfly/themes.js" as Themes

/// A few colours to pick from, and any other one.
Flow {
    id: swatches
    property string value
    property var colors: [...Themes.TILES, "#e5a50a", "#4a4f59"]
    /// The name of an empty value, where there may be one.
    property string none
    signal picked(string value)
    readonly property string arrows: "list"

    spacing: 6
    Btn {
        visible: swatches.none !== ""
        implicitHeight: 30
        pad: 10
        text: swatches.none
        selected: swatches.value === ""
        font.pixelSize: Theme.smallSize
        onClicked: swatches.picked("")
    }
    Repeater {
        model: swatches.colors
        T.AbstractButton {
            id: swatch
            required property string modelData
            readonly property bool isPicked: swatches.value === modelData
            readonly property bool current: isPicked
            width: 30
            height: 30
            focusPolicy: Qt.TabFocus
            Accessible.name: `Colour ${modelData}`
            onClicked: swatches.picked(modelData)
            background: Rectangle {
                radius: Math.min(Theme.r, 8)
                color: swatch.modelData
                border.width: swatch.visualFocus ? 2 : 0
                border.color: Theme.card.text
            }
            contentItem: Item {
                Icon {
                    visible: swatch.isPicked
                    anchors.centerIn: parent
                    size: 16
                    stroke: 2.4
                    color: Themes.inkOn(swatch.modelData)
                    path: "M3 9.500l4 4 8-9"
                }
            }
        }
    }
    Btn {
        id: other
        readonly property bool own: swatches.value !== "" && !swatches.colors.includes(swatches.value)
        implicitHeight: 30
        pad: 10
        text: "Other"
        selected: own
        line: own ? swatches.value : Theme.colors.chipLine
        font.pixelSize: Theme.smallSize
        onClicked: {
            const at = other.mapToItem(picker.parent, 0, other.height + 4)
            picker.x = at.x
            picker.y = at.y
            picker.show(swatches.value !== "" ? swatches.value : swatches.colors[0])
        }
    }
    ColorPicker {
        id: picker
        parent: T.Overlay.overlay
        onPicked: (color) => swatches.picked(color)
    }
}
