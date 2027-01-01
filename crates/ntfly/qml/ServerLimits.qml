import QtQuick
import io.github.zuusuuz.ntfly

/// What a server allows, as it says itself, and which of its settings decide that.
Column {
    id: page
    property string url
    property var limits: null
    property string problem
    spacing: 14
    Component.onCompleted: App.ask({ do: "limits", url: url }, (ok, answer) => {
        limits = ok ? answer : null
        problem = ok ? "" : `The limits of this server cannot be shown: ${answer}`
    })

    /// Its part of the documentation, and [what, how much, the setting on the server].
    readonly property var groups: !limits ? [] : [
        { name: "Attachments", help: "attachments", rows: [
            ["Largest file", size(limits.file_size), "attachment-file-size-limit"],
            ["Files are kept for", time(limits.file_expiry), "attachment-expiry-duration"],
            ["Your files on the server", share(limits.files, limits.files_total, App.sizeText, "used"), "visitor-attachment-total-size-limit"],
            ["Your uploads and downloads per day", size(limits.bandwidth), "visitor-attachment-daily-bandwidth-limit"]
        ] },
        { name: "Messages", help: "message-cache", rows: [
            ["Messages are kept for", time(limits.message_expiry), "cache-duration"]
        ] },
        { name: "Sending", help: "rate-limiting", rows: [
            ["Your messages in a day", share(limits.messages, limits.messages_total, App.countText, "sent"), "visitor-message-daily-limit"]
        ] }
    ].map((group) => Object.assign(group, { rows: group.rows.filter((row) => row[1] !== "") })).filter((group) => group.rows.length > 0)

    // An older server may leave some of them out.
    function size(bytes) {
        return bytes === null ? "" : App.sizeText(bytes)
    }
    function share(used, all, text, done) {
        return all === null ? "" : used === null ? text(all) : `${text(used)} of ${text(all)} ${done}`
    }
    function time(seconds) {
        return seconds === null ? "" : App.spanText(Math.round(seconds / 60))
    }

    Words {
        visible: !page.limits
        width: parent.width
        text: page.problem !== "" ? page.problem : "Asking the server…"
        color: page.problem !== "" ? Theme.colors.hot : Theme.card.muted
    }
    Repeater {
        model: page.groups
        Column {
            id: group
            required property var modelData
            width: page.width
            spacing: 10
            Item {
                width: parent.width
                height: docs.height
                Words {
                    anchors.verticalCenter: parent.verticalCenter
                    text: group.modelData.name
                    font.weight: Font.DemiBold
                }
                Btn {
                    id: docs
                    anchors.right: parent.right
                    implicitHeight: 28
                    pad: 10
                    plain: true
                    ink: Theme.colors.link
                    font.pixelSize: Theme.smallSize
                    text: "How to change this"
                    Accessible.name: `${text}: ${group.modelData.name}`
                    onClicked: Qt.openUrlExternally(group.modelData.help === "message-cache" ? App.keepingGuide : `https://docs.ntfy.sh/config/#${group.modelData.help}`)
                }
            }
            Repeater {
                model: group.modelData.rows
                Item {
                    id: row
                    required property var modelData
                    width: page.width
                    height: names.height
                    Column {
                        id: names
                        width: parent.width - amount.width - 16
                        Words { width: parent.width; text: row.modelData[0] }
                        Words {
                            width: parent.width
                            text: row.modelData[2]
                            color: Theme.card.muted
                            font.pixelSize: Theme.smallSize
                        }
                    }
                    Words {
                        id: amount
                        anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter }
                        text: row.modelData[1]
                    }
                }
            }
        }
    }
    Words {
        visible: page.limits !== null
        width: parent.width
        text: "The small names are the settings in the server's file “server.yml”, which only the person who runs the server can change. "
            + "ntfy does not tell apps about its other settings, or whether attachments are turned on."
        color: Theme.card.muted
        font.pixelSize: Theme.smallSize
    }
}
