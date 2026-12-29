import QtQuick
import QtQuick.Templates as T
import QtMultimedia
import io.github.zuusuuz.ntfly

/// Plays a video or a sound. Qt's part for this is optional, so nothing else may use this file directly.
Rectangle {
    id: player
    property Look look: Theme

    property url source
    property bool hasPicture: true
    /// It pauses when the user scrolls away.
    property bool onScreen: true
    property string failure
    /// Which message this belongs to. Only one plays at a time.
    property string key

    readonly property bool running: media.playbackState === MediaPlayer.PlayingState
    readonly property size shape: output.sourceRect.width > 0 ? Qt.size(output.sourceRect.width, output.sourceRect.height) : Qt.size(16, 9)
    readonly property real fit: Math.min(1, width / shape.width, 380 / shape.height)

    function clock(ms) {
        const s = Math.floor(ms / 1000), two = (n) => String(n).padStart(2, "0")
        return s >= 3600 ? `${Math.floor(s / 3600)}:${two(Math.floor(s / 60) % 60)}:${two(s % 60)}` : `${Math.floor(s / 60)}:${two(s % 60)}`
    }
    function start() {
        App.watching = key
        media.play()
    }
    function flip() {
        running ? media.pause() : start()
    }

    Connections {
        target: App
        function onWatchingChanged() { if (App.watching !== player.key) media.pause() }
    }
    onOnScreenChanged: if (!onScreen) media.pause()

    implicitHeight: (hasPicture ? output.height : 0) + controls.height
    radius: look.r
    color: look.card.field
    border.color: look.card.line

    MediaPlayer {
        id: media
        source: player.source
        onSourceChanged: player.start()
        videoOutput: output
        audioOutput: AudioOutput { id: sound }
        onErrorOccurred: (error, text) => player.failure = text !== "" ? text : "it could not be played"
    }
    Rectangle {
        visible: player.hasPicture
        x: 1
        y: 1
        width: parent.width - 2
        height: output.height - 1
        color: "#000000"
    }
    VideoOutput {
        id: output
        visible: player.hasPicture
        anchors.horizontalCenter: parent.horizontalCenter
        width: sourceRect.width > 0 ? Math.round(player.shape.width * player.fit) : parent.width
        height: sourceRect.width > 0 ? Math.round(player.shape.height * player.fit) : 240
        TapHandler { onTapped: player.flip() }
    }
    Item {
        id: controls
        anchors.bottom: parent.bottom
        width: parent.width
        height: 44
        Btn {
            id: play
            look: player.look
            x: 4
            anchors.verticalCenter: parent.verticalCenter
            plain: true
            path: player.running ? "M6.500 4v10M11.500 4v10" : "M6 3.500l8.500 5.500L6 14.500z"
            tip: player.running ? "Pause" : "Play"
            onClicked: player.flip()
        }
        T.Slider {
            id: seek
            anchors { left: play.right; leftMargin: 8; right: time.left; rightMargin: 12; verticalCenter: parent.verticalCenter }
            height: 24
            to: Math.max(1, media.duration)
            value: media.position
            enabled: media.seekable
            Accessible.name: "Position"
            onMoved: {
                media.position = value
                value = Qt.binding(() => media.position)
            }
            background: Rectangle {
                y: 10
                width: seek.width
                height: 4
                radius: 2
                color: player.look.card.line
                Rectangle {
                    width: seek.visualPosition * parent.width
                    height: 4
                    radius: 2
                    color: player.look.accent
                }
            }
            handle: Rectangle {
                x: seek.visualPosition * (seek.width - width)
                y: 5
                width: 14
                height: 14
                radius: 7
                color: player.look.accent
                border.width: seek.visualFocus ? 2 : 0
                border.color: player.look.card.text
            }
        }
        Text {
            id: time
            anchors { right: mute.left; rightMargin: 4; verticalCenter: parent.verticalCenter }
            text: `${player.clock(media.position)} / ${player.clock(media.duration)}`
            color: player.look.card.muted
            font.family: player.look.font
            font.pixelSize: player.look.smallSize
        }
        Btn {
            id: mute
            look: player.look
            anchors { right: open.left; verticalCenter: parent.verticalCenter }
            plain: true
            stroke: 1.5
            path: sound.muted ? "M3 7v4h2.500L9 14V4L5.500 7zM12 7l4 4M16 7l-4 4" : "M3 7v4h2.500L9 14V4L5.500 7zM11.500 6.500a3.500 3.500 0 0 1 0 5M13.500 4.500a6.300 6.300 0 0 1 0 9"
            tip: sound.muted ? "Sound on" : "Sound off"
            onClicked: sound.muted = !sound.muted
        }
        Btn {
            id: open
            look: player.look
            anchors { right: parent.right; rightMargin: 4; verticalCenter: parent.verticalCenter }
            plain: true
            stroke: 1.5
            path: "M10.500 3H15v4.500M15 3l-6.500 6.500M13 10.500V15H3V5h4.500"
            tip: "Open in another program"
            onClicked: { media.pause(); Qt.openUrlExternally(player.source) }
        }
    }
}
