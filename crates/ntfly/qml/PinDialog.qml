import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly

/// Asks for the PIN, or for a new one.
T.Popup {
    id: dialog

    /// "unlock", "choose", "change" or "remove".
    property string kind: "unlock"
    property var done
    property string problem
    property bool busy: false

    readonly property bool asks: kind !== "choose"
    readonly property bool sets: kind === "choose" || kind === "change"
    readonly property bool complete: (!asks || pin.text !== "") && (!sets || first.text.length >= 4 && first.text === second.text)

    function clear() {
        for (const field of [pin, first, second]) field.clear()
    }
    function ask(kind, done) {
        dialog.kind = kind
        dialog.done = done
        problem = ""
        clear()
        open()
    }
    function finish() {
        if (!complete || busy) return
        busy = true
        problem = ""
        const answer = (ok, why) => {
            busy = false
            if (!ok) {
                problem = why
                pin.clear()
                if (asks) pin.forceActiveFocus()
                return
            }
            close()
            if (done) done()
        }
        if (kind === "unlock") App.unlock(pin.text, answer)
        else if (kind === "remove") App.removePin(pin.text, answer)
        else App.setPin(first.text, pin.text, answer)
    }

    parent: T.Overlay.overlay
    x: Math.round((parent.width - width) / 2)
    y: Math.round((parent.height - height) / 2)
    width: Math.min(400, parent.width - 48)
    height: column.height + 44
    modal: true
    focus: true
    closePolicy: T.Popup.CloseOnEscape | T.Popup.CloseOnPressOutside
    onOpened: (asks ? pin : first).forceActiveFocus()
    // Nothing of a PIN stays behind.
    onClosed: clear()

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
                text: ({ unlock: "Unlock topics", choose: "Choose a PIN", change: "Change PIN", remove: "Remove PIN" })[dialog.kind]
                font.pixelSize: 17
                font.weight: Font.DemiBold
            }
            Words {
                width: parent.width
                text: ({
                    unlock: "The PIN unlocks all topics that you locked.",
                    choose: "4 to 12 digits. The same PIN unlocks all topics that you lock. If you forget the PIN, the messages of locked topics can only be deleted.",
                    change: "The new PIN needs 4 to 12 digits.",
                    remove: "All topics are then unlocked, and anyone who uses this computer can read their messages."
                })[dialog.kind]
                color: Theme.card.muted
            }
            PinField {
                id: pin
                visible: dialog.asks
                width: parent.width
                placeholderText: dialog.sets ? "Current PIN" : "PIN"
                onAccepted: dialog.sets ? first.forceActiveFocus() : dialog.finish()
            }
            PinField {
                id: first
                visible: dialog.sets
                width: parent.width
                placeholderText: "New PIN"
                onAccepted: second.forceActiveFocus()
            }
            PinField {
                id: second
                visible: dialog.sets
                width: parent.width
                placeholderText: "Repeat the new PIN"
                onAccepted: dialog.finish()
            }
            Words {
                visible: text !== ""
                width: parent.width
                text: dialog.problem !== "" ? dialog.problem
                    : dialog.sets && second.text.length >= first.text.length && second.text !== "" && first.text !== second.text ? "The two new PINs are different." : ""
                color: Theme.colors.hot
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
                    text: ({ unlock: "Unlock", choose: "Save PIN", change: "Save PIN", remove: "Remove PIN" })[dialog.kind]
                    pad: 18
                    primary: enabled
                    enabled: dialog.complete && !dialog.busy
                    weight: Font.DemiBold
                    onClicked: dialog.finish()
                }
            }
        }
    }
}
