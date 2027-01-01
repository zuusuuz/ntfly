import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly

/// Asks for a number of minutes, hours or days.
T.Popup {
    id: dialog

    property string title
    property string yes
    property string before
    property var done
    property int unit: 60
    readonly property int amount: /^\d{1,4}$/.test(field.text.trim()) ? Number(field.text.trim()) : 0
    /// When this was last worked out, so that the time below stays right.
    property real now: 0

    function ask(title, yes, before, done) {
        dialog.title = title
        dialog.yes = yes
        dialog.before = before
        dialog.done = done
        field.text = "30"
        unit = 60
        open()
    }
    function finish() {
        if (amount === 0) return
        close()
        done(amount * unit)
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
        running: dialog.visible
        repeat: true
        triggeredOnStart: true
        onTriggered: dialog.now = Date.now()
    }

    T.Overlay.modal: Rectangle { color: "#80000000"; radius: App.round }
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
                text: dialog.title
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
                    onAccepted: dialog.finish()
                }
                Segments {
                    width: parent.width - field.width - 8
                    height: field.height
                    choices: [{ value: 60, name: "Minutes" }, { value: 3600, name: "Hours" }, { value: 86400, name: "Days" }]
                    value: dialog.unit
                    onPicked: (value) => dialog.unit = value
                }
            }
            Words {
                visible: dialog.amount === 0 || dialog.before !== ""
                width: parent.width
                text: dialog.amount === 0 ? "Type a number." : `${dialog.before} ${App.momentText(dialog.now / 1000 + dialog.amount * dialog.unit)}`
                color: Theme.card.muted
            }
            Row {
                anchors.right: parent.right
                spacing: 8
                Btn {
                    text: "Cancel"
                    pad: 18
                    onClicked: dialog.close()
                }
                Btn {
                    text: dialog.yes
                    pad: 18
                    primary: enabled
                    enabled: dialog.amount > 0
                    weight: Font.DemiBold
                    onClicked: dialog.finish()
                }
            }
        }
    }
}
