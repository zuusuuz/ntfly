import QtQuick
import QtMultimedia

/// A video on its own, for the viewer. Qt's part for this is optional, so nothing else may use this file directly.
VideoOutput {
    id: film
    property alias source: media.source
    property alias muted: sound.muted
    readonly property bool running: media.playbackState === MediaPlayer.PlayingState
    readonly property bool ready: sourceRect.width > 0
    readonly property real natureWidth: sourceRect.width
    readonly property real natureHeight: sourceRect.height
    readonly property real position: media.position
    readonly property real length: media.duration
    readonly property bool seekable: media.seekable
    property string failure
    /// Where to begin.
    property real start: 0

    function play() { media.play() }
    function pause() { media.pause() }
    function seek(to) { media.position = Math.max(0, Math.min(to, media.duration)) }

    MediaPlayer {
        id: media
        videoOutput: film
        audioOutput: AudioOutput { id: sound }
        onSourceChanged: play()
        onSeekableChanged: if (media.seekable && film.start > 0) {
            media.position = film.start
            film.start = 0
        }
        onErrorOccurred: (error, text) => film.failure = text !== "" ? text : "the file could not be played"
    }
}
