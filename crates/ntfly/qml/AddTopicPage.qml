import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly

Flickable {
    id: page

    readonly property bool welcome: App.servers.length === 0
    /// The address of a known server, or empty for a new one.
    property string server: App.servers.length > 0 ? App.current?.server ?? App.servers[0].server.url : ""
    readonly property bool complete: /^[A-Za-z0-9_-]{1,64}$/.test(name.text.trim()) && (server !== "" || form.complete)
    property bool busy: false
    property string problem

    contentHeight: column.height + 68
    clip: true
    boundsBehavior: Flickable.StopAtBounds
    T.ScrollBar.vertical: ScrollBar {}

    function add() {
        if (!complete || busy) return
        const topic = name.text.trim()
        const finish = (url) => App.ask({ do: "save_topic", server: url, topic: { name: topic, display_name: label.text.trim() } }, (ok, why) => {
            busy = false
            if (ok) App.open(url, topic)
            else problem = why
        })
        // One that is there already keeps its settings, such as its lock.
        if (App.findTopic(server, topic)) return App.open(server, topic)
        busy = true
        problem = ""
        if (server !== "") return finish(server)
        const value = form.value()
        App.saveServer(value, form.secretText, (ok, why) => {
            if (ok) return finish(value.url)
            busy = false
            problem = why
        })
    }

    Column {
        id: column
        x: Math.round(Math.max(24, (page.width - width) / 2))
        y: 28
        width: Math.min(560, page.width - 48)
        spacing: 16

        Text {
            visible: page.welcome
            width: parent.width
            text: "Welcome to Ntfly. Pick a topic to receive its messages here."
            color: Theme.page.text
            font.family: Theme.font
            font.pixelSize: 16
            wrapMode: Text.Wrap
        }
        Card {
            width: parent.width
            height: fields.height + 36
            Column {
                id: fields
                x: 18
                y: 18
                width: parent.width - 36
                spacing: 16

                Labelled {
                    width: parent.width
                    name: "Topic"
                    help: "Letters, numbers, - and _. On a public server, anyone who knows the topic name can read its messages, so a random name is safer there."
                    Field {
                        id: name
                        width: parent.width - random.width - 8
                        maximumLength: 64
                        onAccepted: page.add()
                        Component.onCompleted: forceActiveFocus()
                    }
                    Btn {
                        id: random
                        anchors.right: parent.right
                        text: "Random name"
                        line: Theme.card.line
                        onClicked: {
                            name.text = App.backend.randomName()
                            name.forceActiveFocus()
                        }
                    }
                }
                Labelled {
                    width: parent.width
                    name: "Friendly name"
                    Field {
                        id: label
                        width: parent.width
                        placeholderText: name.text.trim() === "" ? "Optional" : name.text.trim()
                        onAccepted: page.add()
                    }
                }
                Labelled {
                    visible: !page.welcome
                    width: parent.width
                    name: "Server"
                    Flow {
                        width: parent.width
                        spacing: 8
                        Repeater {
                            model: [...App.servers.map((s) => s.server.url), ""]
                            Btn {
                                required property string modelData
                                selected: page.server === modelData
                                line: selected ? Theme.accent : Theme.card.line
                                text: modelData === "" ? "New server" : modelData.replace(/^https?:\/\//, "")
                                onClicked: page.server = modelData
                            }
                        }
                    }
                }
                ServerForm {
                    id: form
                    visible: page.server === ""
                    width: parent.width
                }
                Text {
                    visible: text !== ""
                    width: parent.width
                    text: page.problem
                    color: Theme.colors.hot
                    font.family: Theme.font
                    font.pixelSize: Theme.textSize
                    wrapMode: Text.Wrap
                    textFormat: Text.PlainText
                }
                Btn {
                    primary: page.complete
                    enabled: page.complete && !page.busy
                    text: "Add topic"
                    pad: 18
                    weight: Font.DemiBold
                    onClicked: page.add()
                }
            }
        }
    }
}
