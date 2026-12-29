import QtQuick
import io.github.zuusuuz.ntfly

/// Leads to the page of a server where access tokens are made.
Column {
    id: link
    /// The server's address, as far as it is typed.
    property string server
    readonly property bool ready: /^https?:\/\/[^\/\s]+$/.test(server)
    readonly property bool official: server === "https://ntfy.sh"
    spacing: 6

    Btn {
        enabled: link.ready
        text: `Create a token on ${link.ready ? link.server.replace(/^https?:\/\//, "") : "the server"}/account`
        onClicked: App.openLink(`${link.server}/account`)
    }
    Words {
        width: parent.width
        text: link.official ? "Sign in there, then look for “Access tokens”."
            : "If your server has no such page, run “ntfy token add” with your username on the server."
        color: Theme.card.muted
        font.pixelSize: Theme.smallSize
    }
}
