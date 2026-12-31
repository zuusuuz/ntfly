import QtQuick
import io.github.zuusuuz.ntfly

/// Who is signed in where, and signing in to ntfy.sh or a server of the user's own.
Column {
    id: accounts
    spacing: 20

    readonly property var used: App.servers.filter((s) => s.server.auth !== "none")

    Repeater {
        model: accounts.used.map((s) => s.server.url)
        Column {
            id: entry
            required property string modelData
            readonly property var server: App.servers.find((s) => s.server.url === modelData)?.server ?? ({ url: modelData, auth: "none" })
            /// What the server says about the user, once it has answered.
            property var account: null
            property string problem
            /// Such as after an import, which brings no logins.
            readonly property bool unsaved: problem.startsWith("no login saved")
            readonly property var missing: (account?.topics ?? []).filter((t) => !App.findTopic(entry.modelData, t.name))
            width: accounts.width
            spacing: 10

            function load() {
                App.ask({ do: "account", url: modelData }, (ok, answer) => {
                    account = ok ? answer : null
                    problem = ok ? "" : answer
                })
            }
            Component.onCompleted: load()

            Row {
                width: parent.width
                spacing: 8
                Column {
                    width: parent.width - out.width - 8
                    spacing: 2
                    Words {
                        width: parent.width
                        text: `${entry.unsaved ? "Not signed in" : "Signed in"} to ${entry.modelData.replace(/^https?:\/\//, "")}`
                            + (!entry.unsaved && (entry.account || entry.server.username) ? ` as ${entry.account?.username ?? entry.server.username}` : "")
                        font.weight: Font.DemiBold
                    }
                    Words {
                        width: parent.width
                        text: entry.unsaved ? "No login is saved for this server. Click “Edit login” above to sign in."
                            : entry.problem !== "" ? `The account cannot be shown: ${entry.problem}` : !entry.account ? "Asking the server…"
                            : [entry.account.tier, entry.account.messages_limit > 0 ? `${App.countText(entry.account.messages)} of ${App.countText(entry.account.messages_limit)} messages sent today` : "",
                                entry.account.files_limit > 0 ? `${App.sizeText(entry.account.files)} of ${App.sizeText(entry.account.files_limit)} for files used` : ""]
                                .filter((t) => t).join("  ·  ")
                        color: entry.problem !== "" ? Theme.colors.hot : Theme.card.muted
                        font.pixelSize: Theme.smallSize
                    }
                }
                Btn {
                    id: out
                    text: "Sign out"
                    onClicked: App.confirm({
                        title: `Sign out of ${entry.modelData.replace(/^https?:\/\//, "")}?`, yes: "Sign out",
                        text: "Your topics and messages stay, but protected topics stop until you sign in again.",
                        run: () => App.ask({ do: "sign_out", url: entry.modelData }, (ok, why) => App.say(ok ? "Signed out" : why))
                    })
                }
            }
            Flow {
                visible: entry.missing.length > 0
                width: parent.width
                spacing: 6
                Words {
                    height: 30
                    verticalAlignment: Text.AlignVCenter
                    text: "Topics of this account:"
                    color: Theme.card.muted
                    font.pixelSize: Theme.smallSize
                }
                Repeater {
                    model: entry.missing
                    Btn {
                        required property var modelData
                        implicitHeight: 30
                        pad: 10
                        text: `+ ${modelData.display_name || modelData.name}`
                        font.pixelSize: Theme.smallSize
                        onClicked: App.ask({ do: "save_topic", server: entry.modelData, topic: { name: modelData.name, display_name: modelData.display_name } },
                            (ok, why) => { if (!ok) App.say(why) })
                    }
                }
            }
        }
    }

    Btn {
        id: another
        visible: !form.opened
        text: accounts.used.length > 0 ? "Sign in somewhere else" : "Sign in"
        onClicked: {
            form.opened = true
            Qt.callLater(user.forceActiveFocus)
        }
    }
    Column {
        id: form
        property bool opened: false
        property bool busy: false
        property string problem
        property string kind: "password"
        readonly property string site: "https://ntfy.sh"
        property string place: App.servers.find((s) => s.server.auth === "none")?.server.url ?? site
        readonly property string url: (place !== "" ? place : address.text.trim()).replace(/\/+$/, "")
        readonly property bool open: /^http:\/\/(?!(localhost|127\.0\.0\.1|\[::1\])(:|\/|$))/.test(url)
        readonly property bool complete: /^https?:\/\/[^\/\s]+/.test(url) && secret.text !== ""
            && (kind === "token" || user.text.trim() !== "") && (!open || insecure.value)

        visible: opened
        width: parent.width
        spacing: 14

        function submit() {
            if (!complete || busy) return
            busy = true
            problem = ""
            const known = App.servers.find((s) => s.server.url === url)?.server
            const server = Object.assign({}, known ?? { url: url }, { auth: kind, username: kind === "password" ? user.text.trim() : null, allow_insecure_login: open })
            App.signIn(server, secret.text, (ok, answer) => {
                busy = false
                if (!ok) return problem = `This did not work: ${answer}`
                App.say(`Signed in as ${answer.username}`)
                secret.clear()
                user.clear()
                opened = false
            })
        }

        Labelled {
            width: parent.width
            name: "Where"
            Flow {
                width: parent.width
                spacing: 8
                Repeater {
                    model: [...new Set([form.site, ...App.servers.map((s) => s.server.url)]), ""]
                    Btn {
                        required property string modelData
                        selected: form.place === modelData
                        line: selected ? Theme.accent : Theme.card.line
                        text: modelData === "" ? "Another server" : modelData.replace(/^https?:\/\//, "")
                        onClicked: form.place = modelData
                    }
                }
            }
        }
        Labelled {
            visible: form.place === ""
            width: parent.width
            name: "Address"
            Field { id: address; width: parent.width; text: "https://" }
        }
        Labelled {
            width: parent.width
            name: "With"
            Segments {
                width: parent.width
                choices: [{ value: "password", name: "Username and password" }, { value: "token", name: "Access token" }]
                value: form.kind
                onPicked: (value) => form.kind = value
            }
        }
        Field {
            id: user
            visible: form.kind === "password"
            width: parent.width
            placeholderText: "Username"
            onAccepted: secret.forceActiveFocus()
        }
        Field {
            id: secret
            width: parent.width
            echoMode: TextInput.Password
            placeholderText: form.kind === "password" ? "Password" : "Access token"
            onAccepted: form.submit()
        }
        TokenLink {
            visible: form.kind === "token"
            width: parent.width
            server: form.url
        }
        Words {
            width: parent.width
            text: form.kind === "password"
                ? "Your password is not saved if the server supports access tokens: Ntfly then creates a token and stores only the token in your system keyring."
                : "The token is stored in your system keyring."
            color: Theme.card.muted
            font.pixelSize: Theme.smallSize
        }
        Toggle {
            id: insecure
            width: parent.width
            visible: form.open
            text: "Send the login without encryption"
            help: "Warning: the server address starts with http and not https, so other people on the network could read your login."
            value: false
            onFlipped: (on) => value = on
        }
        Words {
            visible: text !== ""
            width: parent.width
            text: form.problem
            color: Theme.colors.hot
        }
        Row {
            spacing: 8
            Btn {
                text: form.busy ? "Signing in…" : "Sign in"
                pad: 18
                primary: form.complete && !form.busy
                enabled: form.complete && !form.busy
                weight: Font.DemiBold
                onClicked: form.submit()
            }
            Btn {
                text: "Cancel"
                plain: true
                onClicked: { form.opened = false; secret.clear(); form.problem = "" }
            }
        }
    }
}
