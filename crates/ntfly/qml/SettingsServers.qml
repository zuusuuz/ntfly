import QtQuick
import io.github.zuusuuz.ntfly

/// Settings: the servers, their topics, and who is signed in.
Column {
    id: page
    spacing: 36
    /// Asks the page to scroll to a place in here.
    signal showAt(real y)
    Component.onCompleted: App.countAllSent()

    Section {
        name: "Servers and logins"

        Words {
            visible: App.servers.length === 0
            text: "None yet. Add a topic to start."
        }
        Repeater {
            model: App.servers
            Column {
                id: entry
                required property var modelData
                readonly property var server: modelData.server
                property bool editing: false
                property bool showsLimits: false
                property string problem
                width: parent.width
                spacing: 10

                Row {
                    width: parent.width
                    spacing: 8
                    Column {
                        width: parent.width - limits.width - edit.width - remove.width - 24
                        Words {
                            width: parent.width
                            text: entry.server.url
                            font.weight: Font.DemiBold
                            elide: Text.ElideRight
                            wrapMode: Text.NoWrap
                        }
                        Words {
                            width: parent.width
                            text: entry.modelData.topics.length === 0 ? "No topics"
                                : !entry.modelData.problem ? "Connected"
                                : entry.modelData.problem === "connecting" ? "Connecting…"
                                : entry.modelData.problem.startsWith("no login saved") ? "No login is saved for this server. Click “Edit login” to sign in."
                                : entry.modelData.problem
                            color: Theme.card.muted
                            font.pixelSize: Theme.smallSize
                        }
                    }
                    Btn {
                        id: limits
                        text: "Limits"
                        selected: entry.showsLimits
                        onClicked: entry.showsLimits = !entry.showsLimits
                    }
                    Btn {
                        id: edit
                        text: entry.editing ? "Close" : entry.server.auth === "none" ? "Add login" : "Edit login"
                        onClicked: entry.editing = !entry.editing
                    }
                    Btn {
                        id: remove
                        text: "Remove"
                        onClicked: App.confirm({
                            title: `Remove ${entry.server.url}?`, yes: "Remove",
                            text: "The topics of this server, their messages and the saved login are permanently removed.",
                            run: () => App.ask({ do: "remove_server", url: entry.server.url })
                        })
                    }
                }

                Column {
                    id: today
                    readonly property var count: App.sentToday[entry.server.url]
                    readonly property color ink: App.runsLow(count) ? Theme.colors.hot : Theme.accent
                    visible: count !== undefined
                    width: parent.width
                    spacing: 6
                    Words {
                        width: parent.width
                        text: !today.count ? "" : `${App.countText(today.count.sent)} of ${App.countText(today.count.total)} messages sent today, ${App.countText(today.count.left)} left`
                            + (today.count.resets ? `. Starts over: ${App.momentText(today.count.resets)}.` : "")
                        color: App.runsLow(today.count) ? Theme.colors.hot : Theme.card.text
                        font.pixelSize: Theme.smallSize
                    }
                    Rectangle {
                        width: parent.width
                        height: 4
                        radius: Math.min(2, Theme.r)
                        color: Theme.card.line
                        Rectangle {
                            width: today.count ? parent.width * Math.min(1, today.count.sent / today.count.total) : 0
                            height: parent.height
                            radius: parent.radius
                            color: today.ink
                        }
                    }
                }
                Loader {
                    active: entry.showsLimits
                    visible: active
                    width: parent.width
                    sourceComponent: ServerLimits { url: entry.server.url }
                }
                Loader {
                    id: formLoader
                    active: entry.editing
                    visible: active
                    width: parent.width
                    sourceComponent: Column {
                        spacing: 12
                        ServerForm {
                            id: form
                            width: parent.width
                            server: entry.server
                        }
                        Btn {
                            text: "Save"
                            primary: form.complete
                            enabled: form.complete
                            onClicked: App.saveServer(form.value(), form.secretText, (ok, why) => {
                                entry.problem = ok ? "" : why
                                if (ok) entry.editing = false
                            })
                        }
                    }
                }
                Words {
                    visible: text !== ""
                    width: parent.width
                    text: entry.problem
                    color: Theme.colors.hot
                }

                Repeater {
                    model: entry.modelData.topics
                    Item {
                        id: topic
                        required property var modelData
                        width: entry.width
                        height: 44
                        Rectangle { width: parent.width; height: 1; color: Theme.card.line }
                        Words {
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - options.width - 12
                            text: (topic.modelData.display_name ? `${topic.modelData.display_name} (${topic.modelData.name})` : topic.modelData.name)
                                + (topic.modelData.refused ? "  ·  No access" : "") + (topic.modelData.quiet ? "  ·  Muted" : "")
                            elide: Text.ElideRight
                            wrapMode: Text.NoWrap
                        }
                        Btn {
                            id: options
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            plain: true
                            text: "Topic Settings"
                            onClicked: App.showOptions(entry.server.url, topic.modelData.name)
                        }
                    }
                }
            }
        }
        Words {
            visible: Object.keys(App.sentToday).length > 0
            width: parent.width
            text: "Only messages that you send count towards a server's daily limit, not the ones you receive. "
                + "Unless you have a paid plan, the server counts everything sent from your internet connection together, also from other devices and programs."
            color: Theme.card.muted
            font.pixelSize: Theme.smallSize
        }
        Btn {
            text: "Add topic or server"
            onClicked: App.view = "add"
        }
    }

    Section {
        name: "While your computer is off"
        visible: App.servers.length > 0
        Words {
            width: parent.width
            text: "When your computer is on again, Ntfly fetches the messages it missed from the server. "
                + "A server keeps messages only for a limited time, usually 12 hours. Older messages are deleted there, and Ntfly cannot get them any more."
        }
        Column {
            width: parent.width
            spacing: 4
            Repeater {
                model: App.servers
                Item {
                    id: kept
                    required property var modelData
                    readonly property var minutes: App.keeps[modelData.server.url]
                    width: parent.width
                    height: 24
                    Words {
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - time.width - 16
                        text: kept.modelData.server.url
                        elide: Text.ElideRight
                        wrapMode: Text.NoWrap
                    }
                    Words {
                        id: time
                        anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                        text: kept.minutes === undefined ? "Not known" : kept.minutes === 0 ? "Keeps no messages" : `Keeps messages for ${App.spanText(kept.minutes)}`
                        color: Theme.card.muted
                    }
                }
            }
        }
        Setting {
            name: "Keep messages longer"
            help: "On your own server, this is the setting “cache-duration”. The guide shows how to change it with Docker, Linux, Windows and others, and what you can do on ntfy.sh."
            Btn {
                text: "Open the guide"
                onClicked: Qt.openUrlExternally(App.keepingGuide)
            }
        }
    }

    Section {
        name: "Accounts"
        SignIn { width: parent.width }
        Setting {
            name: "Manage your ntfy.sh account"
            help: "On the ntfy website you can reserve topic names so that only you can use them, create access tokens, and add phone numbers for calls.\nTo change your password, or to see your plan and billing, click “Open account page”."
            Btn {
                text: "Open account page"
                onClicked: Qt.openUrlExternally("https://ntfy.sh/account")
            }
        }
    }

    Section {
        id: transfer
        name: "Export and import"
        Transfer {
            id: plans
            width: parent.width
            onPlanned: scroll.start()
            // The page has its full height only once it was drawn again.
            Timer {
                id: scroll
                interval: 50
                onTriggered: page.showAt(transfer.y + plans.mapToItem(transfer, 0, plans.planY).y)
            }
        }
    }
}
