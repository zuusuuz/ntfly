import QtQuick
import io.github.zuusuuz.ntfly

/// The file that came with a message. Pictures, videos and sounds are shown in place.
Column {
    id: attachment
    property Look look: Theme

    property var message
    property bool playing: true
    readonly property var file: message.file
    readonly property bool expired: !!file.expires && file.expires * 1000 < Date.now()
    /// Where the service keeps its copy of the file, and whether that is a picture that moves.
    property string copy
    property bool moves: false
    property string problem
    property bool busy: false
    readonly property bool isPicture: file.media === "image"
    readonly property bool isTimed: file.media === "video" || file.media === "audio"

    spacing: 6
    // Only pictures that the ntfy server keeps are shown at once. Others would tell a
    // stranger that the message was read, unless the user has said that this is fine.
    // A GIF that was sent from here has been seen already.
    Component.onCompleted: if (isPicture && (file.on_server || App.prefs.elsewhere || isGiphy && message.sent)) load()

    /// Giphy does not allow copies, so its GIFs always come from there.
    readonly property bool isGiphy: /^https:\/\/[a-z0-9-]+\.giphy\.com\//.test(file.url ?? "")

    readonly property string key: message.server + message.topic + message.sequence

    function load() {
        if (isGiphy) {
            moves = true
            copy = file.url
            return
        }
        busy = true
        problem = ""
        App.ask({ do: "file", server: message.server, topic: message.topic, sequence: message.sequence, anywhere: true }, (ok, answer) => {
            // The message may have left the list in the meantime.
            if (!attachment) return
            busy = false
            if (!ok) return problem = answer
            moves = answer.moves
            copy = "file://" + answer.path.split("/").map(encodeURIComponent).join("/")
        })
    }
    function sizeText(bytes) {
        if (!bytes) return ""
        const units = ["B", "KB", "MB", "GB"]
        let i = 0
        for (; bytes >= 1000 && i < 3; i++) bytes /= 1000
        return `${bytes.toFixed(bytes < 10 && i > 0 ? 1 : 0)} ${units[i]}`
    }

    Loader {
        id: picture
        visible: active
        active: attachment.isPicture && attachment.copy !== ""
        sourceComponent: attachment.moves ? moving : still
        readonly property bool shown: item?.status === Image.Ready
        readonly property bool failed: item?.status === Image.Error
        onFailedChanged: if (failed) attachment.problem = "it could not be loaded"
        readonly property real fit: shown ? Math.min(1, Math.min(520, attachment.width) / item.implicitWidth, 340 / item.implicitHeight) : 1
        width: shown ? item.implicitWidth * fit : 0
        height: shown ? item.implicitHeight * fit : 0
        TapHandler { onTapped: Qt.openUrlExternally(attachment.copy) }
        HoverHandler { cursorShape: Qt.PointingHandCursor }
    }
    Component {
        id: still
        Image {
            source: attachment.copy
            // Large photos are read at the size they are shown, which saves a lot of memory.
            sourceSize: Qt.size(1040, 680)
            asynchronous: true
            cache: false
            fillMode: Image.PreserveAspectFit
            Accessible.role: Accessible.Graphic
            Accessible.name: attachment.file.name
        }
    }
    Component {
        id: moving
        AnimatedImage {
            source: attachment.copy
            // Each picture is made when it is due, instead of keeping all of them.
            cache: false
            paused: !attachment.playing || !App.windowActive
            fillMode: Image.PreserveAspectFit
            Accessible.role: Accessible.Graphic
            Accessible.name: attachment.file.name
        }
    }

    // Made only once the user wants to watch or listen, because it needs far more memory than the rest.
    Loader {
        id: player
        active: attachment.isTimed && attachment.copy !== ""
        visible: status === Loader.Ready
        width: Math.min(560, attachment.width)
        source: "Player.qml"
        onLoaded: {
            item.look = Qt.binding(() => attachment.look)
            item.hasPicture = attachment.file.media === "video"
            item.onScreen = Qt.binding(() => attachment.playing)
            item.key = attachment.key
            item.source = attachment.copy
        }
        onStatusChanged: if (status === Loader.Error) attachment.problem = "the package for videos is not installed (on Arch: qt6-multimedia)"
        readonly property string failure: item?.failure ?? ""
        onFailureChanged: if (failure !== "") attachment.problem = failure
    }

    Flow {
        visible: !picture.shown && !(player.visible && player.failure === "")
        width: parent.width
        spacing: 8
        Btn {
            look: attachment.look
            visible: attachment.isTimed && attachment.copy === ""
            enabled: !attachment.busy && (!attachment.expired || attachment.problem === "")
            path: "M6 3.500l8.500 5.500L6 14.500z"
            tip: attachment.file.media === "video" ? "Play the video" : "Play the sound"
            line: look.card.line
            onClicked: attachment.load()
        }
        Btn {
            look: attachment.look
            // A copy here still opens after the server has deleted the file.
            enabled: attachment.copy !== "" || !!attachment.file.url && !attachment.expired
            text: [attachment.file.name, attachment.sizeText(attachment.file.size), attachment.busy ? "loading…" : attachment.expired ? "expired" : ""]
                .filter((t) => t !== "").join("   ")
            width: Math.min(implicitWidth, attachment.width)
            line: look.card.line
            onClicked: attachment.copy !== "" ? Qt.openUrlExternally(attachment.copy) : App.openLink(attachment.file.url)
        }
        Btn {
            look: attachment.look
            visible: attachment.isPicture && !attachment.file.on_server && attachment.copy === ""
            enabled: !attachment.busy
            text: "Show image"
            line: look.card.line
            onClicked: attachment.load()
        }
    }
    Text {
        visible: attachment.problem !== "" && !(attachment.expired && attachment.isPicture)
        width: parent.width
        text: `This cannot be shown: ${attachment.problem}`
        color: look.card.muted
        font.family: look.font
        font.pixelSize: look.smallSize
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
    }
}
