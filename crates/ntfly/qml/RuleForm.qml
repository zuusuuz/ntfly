import QtQuick
import io.github.zuusuuz.ntfly

/// What to do with messages that contain certain words.
Column {
    id: rules
    spacing: 16

    readonly property var effects: ({ highlight: "Highlight the message", mute: "Show no popup and mark as read", always: "Always show a popup" })
    /// What a rule does, in words.
    function describe(rule) {
        const parts = [effects[rule.do]]
        if (rule.do === "highlight" && rule.popup) parts.push("always show a popup")
        if (rule.do !== "mute" && rule.sticky) parts.push("sticky")
        if (rule.topic) parts.push(`only in ${App.labelOf(rule.server, rule.topic)}`)
        return parts.join("  ·  ")
    }
    /// Which rule is being changed: its place in the list, its length for a new one, or -1.
    property int editing: -1

    function save(list) {
        App.ask({ do: "save_rules", rules: list }, (ok, why) => {
            if (ok) editing = -1
            else App.say(why)
        })
    }
    function edit(index) {
        const rule = App.rules[index] ?? { words: "", do: "highlight", server: "", topic: "", color: "#e5a50a" }
        words.text = rule.words
        form.effect = rule.do
        form.place = rule.topic ? `${rule.server} ${rule.topic}` : ""
        form.color = rule.color || "#e5a50a"
        form.popup = rule.popup ?? false
        form.sticky = rule.sticky ?? false
        editing = index
        Qt.callLater(words.forceActiveFocus)
    }

    Repeater {
        model: App.rules
        Item {
            id: row
            required property var modelData
            required property int index
            width: rules.width
            height: Math.max(text.height, 36)
            Rectangle {
                y: 4
                width: 4
                height: parent.height - 8
                radius: 2
                color: row.modelData.do === "highlight" ? row.modelData.color || "#e5a50a" : row.modelData.do === "always" ? Theme.colors.hot : Theme.card.line
            }
            Column {
                id: text
                x: 16
                width: parent.width - x - buttons.width - 12
                anchors.verticalCenter: parent.verticalCenter
                Words {
                    width: parent.width
                    text: row.modelData.words
                    font.weight: Font.DemiBold
                }
                Words {
                    width: parent.width
                    text: rules.describe(row.modelData)
                    color: Theme.card.muted
                    font.pixelSize: Theme.smallSize
                }
            }
            Row {
                id: buttons
                anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                spacing: 4
                Btn { plain: true; text: "Edit"; onClicked: rules.edit(row.index) }
                Btn { plain: true; text: "Remove"; onClicked: rules.save(App.rules.filter((r, i) => i !== row.index)) }
            }
        }
    }
    Words {
        visible: App.rules.length === 0 && rules.editing < 0
        width: parent.width
        text: "For example, highlight every message that says “failed”, or keep “backup complete” quiet."
        color: Theme.card.muted
    }
    Btn {
        visible: rules.editing < 0
        text: "Add rule"
        onClicked: rules.edit(App.rules.length)
    }
    Column {
        id: form
        property string effect: "highlight"
        property string place
        property string color
        property bool popup
        property bool sticky
        visible: rules.editing >= 0
        width: parent.width
        spacing: 14
        function submit() {
            if (!done.enabled) return
            const [server, topic] = place === "" ? ["", ""] : place.split(" ")
            const list = App.rules.slice()
            const marks = effect === "highlight"
            list[rules.editing] = {
                words: words.text.trim(), do: effect, server: server, topic: topic,
                color: marks ? color : "", popup: marks && popup, sticky: effect !== "mute" && sticky
            }
            rules.save(list)
        }
        Labelled {
            width: parent.width
            name: "When a message contains"
            help: "Separate words with commas. The rule applies when the title, text or tags contain at least one of the words."
            Field {
                id: words
                width: parent.width
                placeholderText: "failed, error"
                onAccepted: form.submit()
            }
        }
        Setting {
            name: "Then"
            Select {
                id: then
                choices: Object.keys(rules.effects).map((key) => ({ value: key, name: rules.effects[key] }))
                value: form.effect
                onPicked: (value) => form.effect = value
            }
        }
        Words {
            visible: form.effect === "always"
            width: parent.width
            text: "The popup shows even when the topic is muted, during quiet hours, and at any priority."
            color: Theme.card.muted
            font.pixelSize: Theme.smallSize
        }
        Words {
            visible: form.effect === "highlight"
            width: parent.width
            text: "The message gets this colour in Ntfly, and so does the icon of its popup."
            color: Theme.card.muted
            font.pixelSize: Theme.smallSize
        }
        Swatches {
            visible: form.effect === "highlight"
            width: parent.width
            value: form.color
            onPicked: (value) => form.color = value
        }
        Toggle {
            visible: form.effect === "highlight"
            width: parent.width
            implicitHeight: 44
            text: "And always show a popup"
            help: "Even when the topic is muted, during quiet hours, and at any priority."
            value: form.popup
            onFlipped: (value) => form.popup = value
        }
        Toggle {
            visible: form.effect !== "mute"
            width: parent.width
            implicitHeight: 44
            text: "And make the popup sticky"
            help: "It stays on screen until you close it." + (Qt.platform.os === "windows" ? "" : " GNOME does this only for urgent messages.")
            value: form.sticky
            onFlipped: (value) => form.sticky = value
        }
        Setting {
            name: "In"
            Select {
                width: Math.max(implicitWidth, then.implicitWidth)
                choices: [{ value: "", name: "All topics" }, ...[].concat(...App.servers.map((s) => s.topics.map((t) => ({ value: `${s.server.url} ${t.name}`, name: App.label(t) }))))]
                value: form.place
                onPicked: (value) => form.place = value
            }
        }
        Row {
            spacing: 8
            Btn {
                id: done
                text: "Save"
                pad: 18
                primary: enabled
                enabled: words.text.replace(/[,\s]/g, "") !== ""
                weight: Font.DemiBold
                onClicked: form.submit()
            }
            Btn { text: "Cancel"; plain: true; onClicked: rules.editing = -1 }
        }
    }
}
