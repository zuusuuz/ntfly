import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly

/// A menu of things to do.
T.Menu {
    id: menu
    property Look look: Theme

    /// [{ name, path, run, bad, off }, ...]. `null` is a line between groups. `bad` is for what cannot be
    /// undone, and `off` for what cannot be done now.
    property var entries: []

    implicitWidth: 236
    implicitHeight: contentHeight + 12
    padding: 6
    margins: 8
    modal: false

    contentItem: ListView {
        implicitHeight: contentHeight
        model: menu.contentModel
        currentIndex: menu.currentIndex
        interactive: contentHeight > height
        boundsBehavior: Flickable.StopAtBounds
        clip: true
    }
    background: Card {
        look: menu.look
        radius: Math.min(12, menu.look.shape.rc)
        line: menu.look.card.line
        floating: true
    }

    Repeater {
        model: menu.entries
        T.MenuItem {
            id: entry
            required property var modelData
            readonly property bool gap: modelData === null
            width: menu.availableWidth
            height: gap ? 9 : 34
            enabled: !gap && modelData.off !== true
            opacity: modelData?.off === true ? 0.45 : 1
            hoverEnabled: true
            text: modelData?.name ?? ""
            Accessible.ignored: gap
            onTriggered: modelData.run()
            background: Rectangle {
                visible: !entry.gap
                radius: Math.min(menu.look.r, Math.max(2, menu.look.r - 2))
                color: entry.highlighted || entry.hovered ? menu.look.card.soft : "transparent"
            }
            contentItem: Item {
                Rectangle {
                    visible: entry.gap
                    anchors.centerIn: parent
                    width: parent.width
                    height: 1
                    color: menu.look.card.line
                }
                Icon {
                    visible: !entry.gap
                    x: 10
                    anchors.verticalCenter: parent.verticalCenter
                    size: 16
                    stroke: 1.5
                    color: entry.modelData?.bad ? menu.look.colors.hot : menu.look.card.muted
                    path: entry.modelData?.path ?? ""
                }
                Text {
                    x: 38
                    width: parent.width - x - 8
                    anchors.verticalCenter: parent.verticalCenter
                    text: entry.text
                    color: entry.modelData?.bad ? menu.look.colors.hot : menu.look.card.text
                    font.family: menu.look.font
                    font.pixelSize: menu.look.textSize
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                }
            }
        }
    }
}
