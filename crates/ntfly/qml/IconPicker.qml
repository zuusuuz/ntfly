import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly
import "qrc:/ntfly/icons.js" as Icons

/// Picks the icon of a topic: one of ours, letters, or a picture of the user's own.
Column {
    id: picker
    /// The topic as the service knows it.
    property var topic: ({})
    property string server
    /// Something else was chosen for a topic: { icon, icon_color, icon_image }.
    signal picked(string server, var topic, var change)

    // What the user sees at once, before the service has it.
    property string kind
    property string color
    property string picture
    property string tab
    property string problem
    readonly property string place: `${server} ${topic.name ?? ""}`
    onPlaceChanged: start()
    Component.onCompleted: start()
    function start() {
        save.stop()
        kind = topic.icon ?? ""
        color = topic.icon_color ?? ""
        picture = topic.icon_image ?? ""
        tab = kind.startsWith("text:") ? "text" : kind === "image" ? "image" : "preset"
        letters.text = tab === "text" ? kind.slice(5) : ""
        problem = ""
        search.clear()
    }
    // Those of apps come first.
    readonly property var groups: [
        { name: "Apps", icons: App.backend.appNames().split("\n").map((line) => line.split("\t")) },
        ...Icons.GROUPS
    ]

    spacing: 14

    function pick(next, color) {
        kind = next
        picker.color = color
        problem = ""
        save.restart()
    }
    function choose(name, color) {
        letters.clear()
        pick(name, color)
    }
    function finish() {
        save.stop()
        const [at, of, icon, tint] = [server, topic, kind, color]
        const change = (image) => picked(at, of, { icon: icon, icon_color: tint, icon_image: image })
        if (kind === "" && color === "") return change(null)
        // Popups are drawn by the desktop, which needs a file.
        const drawn = large.grabToImage((result) => {
            const path = App.backend.newIcon()
            change(path !== "" && result.saveToFile(path) ? path : null)
        }, Qt.size(128, 128))
        if (!drawn) change(null)
    }
    function choosePicture() {
        App.pickFile("Pick an icon", "svg png ico jpg jpeg webp gif bmp avif", (path) => {
            const made = App.backend.makeIcon(path)
            if (made === "") return problem = "This file is not a picture that can be read."
            problem = ""
            save.stop()
            kind = "image"
            color = ""
            picture = made
            picked(server, topic, { icon: "image", icon_color: "", icon_image: made })
        })
    }
    Timer {
        id: save
        // A colour changes many times while it is dragged.
        interval: 250
        onTriggered: picker.finish()
    }
    Component.onDestruction: if (save.running) picked(server, topic, { icon: kind, icon_color: color, icon_image: null })

    Row {
        width: parent.width
        spacing: 14
        TopicIcon {
            id: sample
            anchors.verticalCenter: parent.verticalCenter
            size: 48
            solid: true
            name: picker.topic.name ?? ""
            kind: picker.kind
            color: picker.color
            picture: picker.picture
            // The one that is saved as a file. It is out of sight.
            Item {
                clip: true
                TopicIcon {
                    id: large
                    size: 128
                    solid: true
                    name: sample.name
                    kind: sample.kind
                    color: sample.color
                }
            }
        }
        Segments {
            width: parent.width - 62
            anchors.verticalCenter: parent.verticalCenter
            choices: [{ value: "preset", name: "Icons" }, { value: "text", name: "Letters" }, { value: "image", name: "Your picture" }]
            value: picker.tab
            onPicked: (value) => {
                picker.tab = value
                if (value === "text") Qt.callLater(letters.forceActiveFocus)
            }
        }
    }

    Column {
        visible: picker.tab === "preset"
        readonly property string arrows: "row"
        width: parent.width
        spacing: 8
        Field {
            id: search
            width: parent.width
            placeholderText: `Search ${picker.groups.reduce((sum, g) => sum + g.icons.length, 0)} icons`
        }
        // Only the lines on screen exist.
        ListView {
            id: found
            readonly property string arrows: "list"
            keyNavigationEnabled: false
            readonly property var words: search.text.trim().toLowerCase().split(/\s+/)
            readonly property int perLine: Math.max(1, Math.floor((width - 10) / 42))
            /// The name of a group, or some of its icons.
            readonly property var lines: {
                const all = []
                for (const group of picker.groups) {
                    const hits = group.icons.filter((i) => words.every((w) => `${i[1]} ${i[0]}`.toLowerCase().includes(w)))
                    if (hits.length > 0) all.push(group.name)
                    for (let at = 0; at < hits.length; at += perLine) all.push(hits.slice(at, at + perLine))
                }
                return all
            }
            width: parent.width
            height: 216
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            model: lines
            onLinesChanged: positionViewAtBeginning()
            T.ScrollBar.vertical: ScrollBar {}
            delegate: Item {
                id: line
                required property var modelData
                readonly property bool isName: typeof modelData === "string"
                width: found.width
                height: isName ? 26 : 42
                Words {
                    visible: line.isName
                    width: parent.width
                    height: 26
                    verticalAlignment: Text.AlignVCenter
                    text: line.isName ? line.modelData : ""
                    color: Theme.card.muted
                    font.pixelSize: Theme.smallSize
                }
                Row {
                    Repeater {
                        model: line.isName ? [] : line.modelData
                        T.AbstractButton {
                            id: cell
                            required property var modelData
                            readonly property bool isPicked: picker.kind === modelData[0]
                            readonly property bool current: isPicked
                            readonly property bool isApp: modelData.length === 2
                            width: 42
                            height: 42
                            hoverEnabled: true
                            focusPolicy: Qt.TabFocus
                            Accessible.name: modelData[1]
                            onClicked: picker.choose(isPicked ? "" : modelData[0], picker.color)
                            background: Rectangle {
                                radius: Theme.r
                                color: cell.isPicked || cell.hovered ? Theme.card.soft : "transparent"
                                border.width: cell.visualFocus ? 2 : cell.isPicked ? 1 : 0
                                border.color: Theme.accent
                            }
                            contentItem: Item {
                                Icon {
                                    anchors.centerIn: parent
                                    size: 22
                                    box: 24
                                    stroke: 1.8
                                    color: Theme.card.text
                                    svg: cell.isApp ? App.backend.appIcon(cell.modelData[0]) : cell.modelData[2]
                                    filled: cell.isApp
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    Labelled {
        visible: picker.tab === "text"
        width: parent.width
        name: "One or two letters, or an emoji"
        Field {
            id: letters
            width: 160
            maximumLength: 8
            placeholderText: (picker.topic.display_name || picker.topic.name || "").slice(0, 1).toUpperCase()
            onTextEdited: {
                // Emoji can be made of several signs. Only plain letters are counted.
                const typed = text.trim(), plain = /^[\u0000-\u2bff\u3000-\ud7ff]*$/.test(typed)
                const kept = plain ? typed.slice(0, 2) : typed
                picker.pick(kept === "" ? "" : `text:${kept}`, picker.color)
            }
        }
    }
    Column {
        visible: picker.tab === "image"
        width: parent.width
        spacing: 8
        Btn {
            text: picker.kind === "image" ? "Pick another picture" : "Pick a picture"
            onClicked: picker.choosePicture()
        }
        Words {
            width: parent.width
            text: "SVG, PNG, ICO, JPG, WebP, GIF and others. Ntfly keeps a small copy, so the file may move."
            color: Theme.card.muted
            font.pixelSize: Theme.smallSize
        }
    }
    Words {
        visible: text !== ""
        width: parent.width
        text: picker.problem
        color: Theme.colors.hot
    }
    Swatches {
        visible: picker.tab !== "image"
        width: parent.width
        none: "Automatic"
        value: picker.color
        onPicked: (value) => picker.pick(picker.kind === "image" ? "" : picker.kind, value)
    }
    Btn {
        visible: picker.kind !== "" || picker.color !== ""
        text: "Use the standard icon"
        onClicked: { letters.clear(); picker.pick("", "") }
    }
}
