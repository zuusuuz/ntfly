import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly

/// All tags that ntfy turns into icons, to browse and to search.
Item {
    id: picker

    property var tags: []
    property bool opened: false
    signal chosen(var tags)
    signal closed()

    /// [name, icon, group], loaded when they are first needed.
    property var all: []
    readonly property var icons: new Map(all.map((t) => [t[0], t[1]]))
    readonly property var common: ["white_check_mark", "warning", "rotating_light", "x", "bell", "tada", "skull", "fire",
        "computer", "package", "floppy_disk", "lock", "key", "house", "door", "car", "zap", "droplet", "sunny",
        "thermometer", "email", "calendar", "moneybag", "shopping_cart", "chart_with_upwards_trend", "hourglass", "gear",
        "wrench", "rocket", "heart", "+1", "eyes"]
    readonly property var groups: ["Common", ...new Set(all.map((t) => t[2]))]
    property string group: "Common"
    readonly property string wanted: field.text.trim().toLowerCase().replace(/[\s,]+/g, "_")

    visible: opened
    height: panel.height
    z: 10

    function iconOf(tag) {
        if (all.length === 0 && tags.length > 0) all = JSON.parse(App.backend.tags())
        return icons.get(tag) ?? ""
    }
    function open() {
        if (all.length === 0) all = JSON.parse(App.backend.tags())
        field.clear()
        opened = true
        field.forceActiveFocus()
    }
    function close() {
        if (!opened) return
        opened = false
        closed()
    }
    function flip(tag) {
        chosen(tags.includes(tag) ? tags.filter((t) => t !== tag) : [...tags, tag])
    }
    /// One entry for each icon, although many have several names.
    function unique(list) {
        const seen = new Set()
        return list.filter((t) => !seen.has(t[1]) && seen.add(t[1]))
    }
    readonly property var shown: {
        if (!opened) return []
        if (wanted === "") {
            return group === "Common" ? common.map((name) => [name, icons.get(name)])
                : unique(all.filter((t) => t[2] === group))
        }
        const rank = (name) => name === wanted ? 0 : name.startsWith(wanted) ? 1 : 2
        const found = all.filter((t) => t[0].includes(wanted))
        return unique(found.map((t) => [t, rank(t[0])]).sort((a, b) => a[1] - b[1]).map((t) => t[0]))
    }

    // A click anywhere else closes it.
    MouseArea {
        parent: picker.opened ? picker.Window.contentItem : picker
        anchors.fill: parent
        visible: picker.opened
        z: 0
        onPressed: (mouse) => {
            const p = mapToItem(panel, mouse.x, mouse.y)
            const inside = panel.contains(p)
            mouse.accepted = false
            if (!inside) Qt.callLater(picker.close)
        }
    }

    Card {
        id: panel
        width: parent.width
        height: column.height + 28
        line: Theme.card.line

        // Clicks between the buttons must not reach the messages behind.
        MouseArea { anchors.fill: parent; hoverEnabled: true; onWheel: (wheel) => wheel.accepted = true }

        Column {
            id: column
            x: 14
            y: 14
            width: parent.width - 28
            spacing: 10

            Field {
                id: field
                width: parent.width
                placeholderText: `Search ${picker.all.length.toLocaleString(Qt.locale(), "f", 0)} tags, or type your own`
                Keys.onEscapePressed: picker.close()
                onAccepted: {
                    if (picker.wanted === "") return picker.close()
                    const best = picker.shown[0]
                    const tag = best ? best[0] : picker.wanted
                    if (!picker.tags.includes(tag)) picker.flip(tag)
                    clear()
                }
            }

            Flow {
                visible: picker.tags.length > 0
                width: parent.width
                spacing: 6
                Repeater {
                    model: picker.tags
                    Btn {
                        required property string modelData
                        implicitHeight: 30
                        pad: 10
                        selected: true
                        readonly property string symbol: picker.iconOf(modelData)
                        emoji: symbol
                        tail: `${modelData}  ×`
                        text: symbol === "" ? tail : ""
                        tip: `Remove ${modelData}`
                        font.pixelSize: Theme.smallSize
                        onClicked: picker.flip(modelData)
                    }
                }
            }

            Flow {
                id: groupRow
                visible: picker.wanted === ""
                width: parent.width
                spacing: 2
                Repeater {
                    model: picker.groups
                    Btn {
                        required property string modelData
                        implicitHeight: 30
                        pad: 9
                        plain: true
                        selected: picker.group === modelData
                        text: modelData
                        font.pixelSize: Theme.smallSize
                        onClicked: picker.group = modelData
                    }
                }
            }

            GridView {
                id: grid
                readonly property bool named: picker.wanted !== ""
                readonly property int columns: Math.max(1, Math.floor(width / (named ? 230 : 44)))
                width: parent.width
                // As tall as when browsing, so that the panel stays where it is.
                height: named ? groupRow.height + 10 + 168 - (own.visible ? own.height + 10 : 0) : 168
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                cellWidth: Math.floor((width - 10) / columns)
                cellHeight: 42
                model: picker.shown
                T.ScrollBar.vertical: ScrollBar { on: Theme.card }
                delegate: T.AbstractButton {
                    id: cell
                    required property var modelData
                    readonly property bool picked: picker.tags.includes(modelData[0])
                    width: grid.cellWidth - 2
                    height: 40
                    hoverEnabled: true
                    Accessible.name: modelData[0]
                    onClicked: picker.flip(modelData[0])
                    background: Rectangle {
                        radius: Theme.r
                        color: cell.picked || cell.hovered ? Theme.card.soft : "transparent"
                        border.width: cell.picked ? 1 : 0
                        border.color: Theme.accent
                    }
                    contentItem: Item {
                        Text {
                            x: grid.named ? 8 : (parent.width - width) / 2
                            anchors.verticalCenter: parent.verticalCenter
                            text: cell.modelData[1]
                            font.family: "Noto Color Emoji"
                            font.pixelSize: 21
                        }
                        Text {
                            visible: grid.named
                            x: 42
                            width: parent.width - x - 6
                            height: parent.height
                            verticalAlignment: Text.AlignVCenter
                            text: cell.modelData[0]
                            color: Theme.card.text
                            font.family: Theme.font
                            font.pixelSize: Theme.textSize
                            elide: Text.ElideRight
                        }
                    }
                }
            }
            Btn {
                id: own
                visible: picker.wanted !== "" && !picker.icons.has(picker.wanted)
                text: `Add “${picker.wanted}” as a text tag`
                onClicked: { picker.flip(picker.wanted); field.clear() }
            }
        }
    }
}
