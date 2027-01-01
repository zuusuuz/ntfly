import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly

/// Shows a picture, a GIF or a video large, over everything else.
T.Popup {
    id: viewer

    /// { kind, source, name, at, save, open }. The kind is "image", "gif" or "video", and `at` where a video begins.
    property var what: null
    readonly property bool isVideo: what?.kind === "video"
    readonly property bool moves: what !== null && what.kind !== "image"
    readonly property Item shown: holder.item
    readonly property bool ready: shown?.ready ?? false
    readonly property string failure: holder.status === Loader.Error ? "the package for videos is not installed (on Arch: qt6-multimedia)" : shown?.failure ?? ""

    /// Colours for a dark surface, whatever the theme.
    readonly property var dark: ({ text: "#ffffff", muted: "#c3c7d0", soft: "#33ffffff", chip: "#1fffffff", line: "#33ffffff" })

    // How large the picture is: 1 is its own size, and `own` is 0 while it fits the window.
    property real own: 0
    readonly property real fit: ready ? Math.min(1, stage.width / shown.natureWidth, stage.height / shown.natureHeight) : 1
    readonly property real zoom: own > 0 ? own : fit
    /// How far its middle is from the middle of the window.
    property real moveX: 0
    property real moveY: 0

    function show(what) {
        viewer.what = what
        reset()
        open()
    }
    function reset() {
        own = 0
        moveX = moveY = 0
    }
    /// Zooms around a place, which stays where it is.
    function zoomTo(size, x, y) {
        if (!ready) return
        const next = Math.max(Math.min(fit, 0.25), Math.min(size, 16)), factor = next / zoom
        const px = x - stage.width / 2, py = y - stage.height / 2
        own = next
        move(px - (px - moveX) * factor, py - (py - moveY) * factor)
    }
    function zoomBy(factor) {
        zoomTo(zoom * factor, stage.width / 2, stage.height / 2)
    }
    /// No further than its edges.
    function move(x, y) {
        const roomX = Math.max(0, (shown.natureWidth * zoom - stage.width) / 2), roomY = Math.max(0, (shown.natureHeight * zoom - stage.height) / 2)
        moveX = Math.max(-roomX, Math.min(roomX, x))
        moveY = Math.max(-roomY, Math.min(roomY, y))
    }
    function flip() {
        if (!moves || !shown) return
        shown.running ? shown.pause() : shown.play()
    }

    // What it shows may be from a locked topic.
    Connections {
        target: App
        function onClosing() { viewer.close() }
    }

    parent: T.Overlay.overlay
    width: parent?.width ?? 0
    height: parent?.height ?? 0
    padding: 0
    modal: true
    focus: true
    closePolicy: T.Popup.CloseOnEscape
    onOpened: stage.forceActiveFocus()
    // Its memory is given back.
    onClosed: what = null

    T.Overlay.modal: Item {}
    background: Rectangle { color: "#eb0d0e12"; radius: App.round }

    contentItem: Item {
        id: stage
        clip: true
        onWidthChanged: if (viewer.shown) viewer.move(viewer.moveX, viewer.moveY)
        onHeightChanged: if (viewer.shown) viewer.move(viewer.moveX, viewer.moveY)

        Keys.onPressed: (event) => {
            const film = viewer.isVideo ? viewer.shown : null
            if (event.key === Qt.Key_Space) viewer.flip()
            else if (event.key === Qt.Key_Plus || event.key === Qt.Key_Equal) viewer.zoomBy(1.25)
            else if (event.key === Qt.Key_Minus) viewer.zoomBy(0.8)
            else if (event.key === Qt.Key_0) viewer.reset()
            else if (film && event.key === Qt.Key_Left) film.seek(film.position - 5000)
            else if (film && event.key === Qt.Key_Right) film.seek(film.position + 5000)
            else if (film && event.key === Qt.Key_M) film.muted = !film.muted
            else return
            event.accepted = true
        }

        // Beside the picture, a click closes. This is no TapHandler, because that would also see clicks on the buttons.
        MouseArea {
            property point from
            property bool moved
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            hoverEnabled: true
            cursorShape: pressed && moved ? Qt.ClosedHandCursor : Qt.ArrowCursor
            function onPicture(mouse) {
                return holder.contains(mapToItem(holder, mouse.x, mouse.y))
            }
            onPressed: (mouse) => {
                from = Qt.point(mouse.x - viewer.moveX, mouse.y - viewer.moveY)
                moved = false
            }
            onPositionChanged: (mouse) => {
                if (!(pressedButtons & (Qt.LeftButton | Qt.MiddleButton)) || !viewer.ready) return
                const x = mouse.x - from.x, y = mouse.y - from.y
                if (!moved && Math.abs(x - viewer.moveX) + Math.abs(y - viewer.moveY) < Qt.styleHints.startDragDistance) return
                moved = true
                viewer.move(x, y)
            }
            onClicked: (mouse) => {
                if (moved || mouse.button !== Qt.LeftButton) return
                if (!onPicture(mouse)) viewer.close()
                else if (viewer.moves) viewer.flip()
            }
            onDoubleClicked: (mouse) => {
                if (mouse.button !== Qt.LeftButton || !onPicture(mouse)) return
                // Two quick clicks on a video are still two.
                if (viewer.moves) viewer.flip()
                else if (viewer.own > 0) viewer.reset()
                else viewer.zoomTo(viewer.fit < 1 ? 1 : 2, mouse.x, mouse.y)
            }
            onWheel: (wheel) => viewer.zoomTo(viewer.zoom * Math.pow(1.2, wheel.angleDelta.y / 120), wheel.x, wheel.y)
        }
        PinchHandler {
            property real from
            target: null
            onActiveChanged: if (active) from = viewer.zoom
            onActiveScaleChanged: if (active) viewer.zoomTo(from * activeScale, centroid.position.x, centroid.position.y)
        }

        Loader {
            id: holder
            active: viewer.what !== null
            x: Math.round((parent.width - width) / 2 + viewer.moveX)
            y: Math.round((parent.height - height) / 2 + viewer.moveY)
            width: viewer.ready ? viewer.shown.natureWidth * viewer.zoom : 0
            height: viewer.ready ? viewer.shown.natureHeight * viewer.zoom : 0
            sourceComponent: viewer.what?.kind === "gif" ? moving : viewer.what?.kind === "image" ? still : null
            onLoaded: if (viewer.isVideo) {
                item.start = viewer.what.at ?? 0
                item.source = viewer.what.source
            }
            Connections {
                target: viewer
                // A loader takes either a component or a file.
                function onWhatChanged() { holder.source = viewer.isVideo ? "Film.qml" : "" }
            }
        }
        Component {
            id: still
            Image {
                readonly property bool ready: status === Image.Ready
                readonly property real natureWidth: implicitWidth
                readonly property real natureHeight: implicitHeight
                readonly property string failure: status === Image.Error ? "the picture could not be loaded" : ""
                source: viewer.what?.source ?? ""
                asynchronous: true
                cache: false
                mipmap: true
                // Single points show as such, instead of as a blur.
                smooth: viewer.zoom < 3
                Accessible.role: Accessible.Graphic
                Accessible.name: viewer.what?.name ?? ""
            }
        }
        Component {
            id: moving
            AnimatedImage {
                readonly property bool ready: status === Image.Ready
                readonly property real natureWidth: implicitWidth
                readonly property real natureHeight: implicitHeight
                readonly property string failure: status === Image.Error ? "the picture could not be loaded" : ""
                property bool running: true
                function play() { running = true }
                function pause() { running = false }
                // In a window that is not in use, it would only take up processor time.
                paused: !running || !App.windowActive
                source: viewer.what?.source ?? ""
                cache: false
                smooth: viewer.zoom < 3
                Accessible.role: Accessible.Graphic
                Accessible.name: viewer.what?.name ?? ""
            }
        }
        Text {
            anchors.centerIn: parent
            visible: text !== ""
            width: Math.min(implicitWidth, parent.width - 80)
            text: viewer.failure !== "" ? `The file cannot be shown: ${viewer.failure}` : viewer.ready ? "" : "Loading…"
            color: viewer.dark.muted
            font.family: Theme.font
            font.pixelSize: Theme.textSize
            wrapMode: Text.Wrap
            horizontalAlignment: Text.AlignHCenter
            textFormat: Text.PlainText
        }

        component Tool: Btn {
            on: viewer.dark
            plain: true
            stroke: 1.6
        }

        Rectangle {
            width: parent.width
            height: 52
            color: "#a60d0e12"
            // Clicks here are not beside the picture.
            MouseArea { anchors.fill: parent }
            Text {
                anchors { left: parent.left; leftMargin: 18; right: tools.left; rightMargin: 12; verticalCenter: parent.verticalCenter }
                text: viewer.what?.name ?? ""
                color: viewer.dark.text
                font.family: Theme.font
                font.pixelSize: Theme.textSize
                elide: Text.ElideMiddle
                textFormat: Text.PlainText
            }
            Row {
                id: tools
                anchors { right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter }
                spacing: 2
                Tool { path: "M9 3v8M5.500 8L9 11.500 12.500 8M3.500 12v3h11v-3"; Accessible.name: "Save as"; onClicked: viewer.what.save() }
                Tool { path: "M10.500 3H15v4.500M15 3l-6.500 6.500M13 10.500V15H3V5h4.500"; Accessible.name: "Open in another program"; onClicked: { if (viewer.moves) viewer.shown?.pause(); viewer.what.open() } }
                Tool { path: "M4.500 4.500l9 9M13.500 4.500l-9 9"; Accessible.name: "Close"; onClicked: viewer.close() }
            }
        }
        Rectangle {
            anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 18 }
            visible: viewer.ready
            width: viewer.isVideo ? Math.min(720, parent.width - 36) : bar.width + 16
            height: 48
            radius: Theme.square ? 0 : Math.min(Theme.r + 6, 24)
            color: "#d61b1d24"
            border.color: viewer.dark.line
            MouseArea { anchors.fill: parent }
            Row {
                id: bar
                x: 8
                anchors.verticalCenter: parent.verticalCenter
                spacing: 4
                Tool {
                    id: flip
                    visible: viewer.moves
                    path: viewer.shown?.running ? "M6.500 4v10M11.500 4v10" : "M6 3.500l8.500 5.500L6 14.500z"
                    stroke: 1.8
                    Accessible.name: viewer.shown?.running ? "Pause" : "Play"
                    onClicked: viewer.flip()
                }
                SeekBar {
                    visible: viewer.isVideo
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.max(40, parent.parent.width - 16 - 4 * flip.width - time.width - percent.width - 6 * bar.spacing)
                    enabled: viewer.shown?.seekable ?? false
                    at: viewer.shown?.position ?? 0
                    length: viewer.shown?.length ?? 0
                    ink: viewer.dark.text
                    groove: viewer.dark.line
                    ring: Theme.accent
                    onSought: (to) => viewer.shown.seek(to)
                }
                Text {
                    id: time
                    visible: viewer.isVideo
                    anchors.verticalCenter: parent.verticalCenter
                    text: visible ? `${App.lengthText(viewer.shown?.position ?? 0)} / ${App.lengthText(viewer.shown?.length ?? 0)}` : ""
                    leftPadding: 4
                    color: viewer.dark.muted
                    font.family: Theme.font
                    font.pixelSize: Theme.smallSize
                }
                Tool {
                    visible: viewer.isVideo
                    path: viewer.shown?.muted ? "M3 7v4h2.500L9 14V4L5.500 7zM12 7l4 4M16 7l-4 4" : "M3 7v4h2.500L9 14V4L5.500 7zM11.500 6.500a3.500 3.500 0 0 1 0 5M13.500 4.500a6.300 6.300 0 0 1 0 9"
                    Accessible.name: viewer.shown?.muted ? "Sound on" : "Sound off"
                    onClicked: viewer.shown.muted = !viewer.shown.muted
                }
                Tool { path: "M4 9h10"; Accessible.name: "Smaller"; onClicked: viewer.zoomBy(0.8) }
                Tool {
                    id: percent
                    text: `${Math.round(viewer.zoom * 100)}%`
                    width: 62
                    pad: 6
                    Accessible.name: "Fit the window"
                    onClicked: viewer.own > 0 ? viewer.reset() : viewer.zoomTo(1, stage.width / 2, stage.height / 2)
                }
                Tool { path: "M9 4v10M4 9h10"; Accessible.name: "Larger"; onClicked: viewer.zoomBy(1.25) }
            }
        }
    }
}
