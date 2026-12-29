import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly

/// Asks for how long to mute a topic.
T.Popup {
    id: mute

    property string server
    property string topic
    property int unit: 60
    readonly property int amount: /^\d{1,4}$/.test(field.text.trim()) ? Number(field.text.trim()) : 0
    /// When this was last worked out, so that the time below stays right.
    property real now: 0

    function ask(server, topic) {
        mute.server = server
        mute.topic = topic
        field.text = "30"
        unit = 60
        open()
    }
    function done() {
        if (amount === 0) return
        const found = App.findTopic(server, topic)
        if (found) App.mute(server, found, amount * unit)
        close()
    }

    parent: T.Overlay.overlay
    x: Math.round((parent.width - width) / 2)
    y: Math.round((parent.height - height) / 2)
    width: Math.min(400, parent.width - 48)
    height: column.height + 44
    modal: true
    focus: true
    closePolicy: T.Popup.CloseOnEscape | T.Popup.CloseOnPressOutside
    onOpened: {
        field.forceActiveFocus()
        field.selectAll()
    }

    Timer {
        interval: 1000
        running: mute.visible
        repeat: true
        triggeredOnStart: true
        onTriggered: mute.now = Date.now()
    }

    T.Overlay.modal: Rectangle { color: "#80000000" }
    background: Card {
        line: Theme.card.line
        radius: Math.min(14, Theme.shape.rc)
        floating: true
    }
    contentItem: Item {
        Column {
            id: column
            x: 22
            y: 22
            width: parent.width - 44
            spacing: 14
            Words {
                width: parent.width
                text: `Mute ${App.labelOf(mute.server, mute.topic)} for`
                font.pixelSize: 17
                font.weight: Font.DemiBold
            }
            Row {
                width: parent.width
                spacing: 8
                Field {
                    id: field
                    width: 76
                    maximumLength: 4
                    validator: RegularExpressionValidator { regularExpression: /\d*/ }
                    Accessible.name: "How many"
                    onAccepted: mute.done()
                }
                Segments {
                    width: parent.width - field.width - 8
                    height: field.height
                    choices: [{ value: 60, name: "Minutes" }, { value: 3600, name: "Hours" }, { value: 86400, name: "Days" }]
                    value: mute.unit
                    onPicked: (value) => mute.unit = value
                }
            }
            Words {
                width: parent.width
                text: mute.amount === 0 ? "Type a number." : `Until ${App.momentText(mute.now / 1000 + mute.amount * mute.unit)}`
                color: Theme.card.muted
            }
            Row {
                anchors.right: parent.right
                spacing: 8
                Btn {
                    text: "Cancel"
                    pad: 18
                    onClicked: mute.close()
                }
                Btn {
                    text: "Mute"
                    pad: 18
                    primary: enabled
                    enabled: mute.amount > 0
                    weight: Font.DemiBold
                    onClicked: mute.done()
                }
            }
        }
    }
}
