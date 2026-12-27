import QtQuick
import io.github.zuusuuz.ntfly

/// The file that came with a message. Pictures are shown in place.
Column {
    id: attachment

    property var message
    property bool playing: true
    readonly property var file: message.file
    readonly property bool expired: !!file.expires && file.expires * 1000 < Date.now()
    /// Where the service keeps its copy of the picture.
    property string copy
    property string problem
    property bool busy: false

    spacing: 6
    // Only pictures that the ntfy server keeps are shown at once. Others would tell a
    // stranger that the message was read.
    // A GIF that was sent from here has been seen already.
    Component.onCompleted: if (file.image && (file.on_server || isGiphy && message.sent)) load(false)

    /// Giphy does not allow copies, so its GIFs always come from there.
    readonly property bool isGiphy: /^https:\/\/[a-z0-9-]+\.giphy\.com\//.test(file.url ?? "")

    function load(anywhere) {
        if (isGiphy) {
            copy = file.url
            return
        }
        busy = true
        problem = ""
        App.ask({ do: "image", server: message.server, topic: message.topic, sequence: message.sequence, anywhere: anywhere }, (ok, answer) => {
            // The message may have left the list in the meantime.
            if (!attachment) return
            busy = false
            if (ok) copy = "file://" + answer.split("/").map(encodeURIComponent).join("/")
            else problem = answer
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
        active: attachment.copy !== ""
        sourceComponent: attachment.file.image === "gif" ? moving : still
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
            paused: !attachment.playing
            fillMode: Image.PreserveAspectFit
            Accessible.role: Accessible.Graphic
            Accessible.name: attachment.file.name
        }
    }

    Flow {
        visible: !picture.shown
        width: parent.width
        spacing: 8
        Btn {
            enabled: !!attachment.file.url && !attachment.expired
            text: [attachment.file.name, attachment.sizeText(attachment.file.size), attachment.expired ? "expired" : ""]
                .filter((t) => t !== "").join("   ")
            width: Math.min(implicitWidth, attachment.width)
            line: Theme.card.line
            onClicked: App.openLink(attachment.file.url)
        }
        Btn {
            visible: !!attachment.file.image && !attachment.file.on_server && attachment.copy === ""
            enabled: !attachment.busy
            text: "Show image"
            line: Theme.card.line
            onClicked: attachment.load(true)
        }
    }
    Text {
        visible: attachment.problem !== "" && !attachment.expired
        width: parent.width
        text: `The image cannot be shown: ${attachment.problem}`
        color: Theme.card.muted
        font.family: Theme.font
        font.pixelSize: Theme.smallSize
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
    }
}
