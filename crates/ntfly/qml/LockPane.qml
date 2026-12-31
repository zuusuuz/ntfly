import QtQuick
import io.github.zuusuuz.ntfly

/// What is shown in place of a locked topic, until the user enters the PIN.
Item {
    id: pane
    property Look look: Theme
    property string label

    function start() {
        pin.clear()
        problem.text = ""
        if (visible && App.lock.pin) pin.forceActiveFocus()
    }
    function unlock() {
        if (pin.text === "" || busy) return
        busy = true
        App.unlock(pin.text, (ok, why) => {
            busy = false
            pin.clear()
            problem.text = ok ? "" : why
        })
    }
    property bool busy: false
    // A moment later, because the reply bar takes the focus when another topic opens.
    onVisibleChanged: Qt.callLater(start)
    onLabelChanged: Qt.callLater(start)
    Component.onCompleted: Qt.callLater(start)
    Connections {
        target: App
        function onRaised() { if (pane.visible) Qt.callLater(pane.start) }
    }

    component Line: Text {
        width: parent.width
        horizontalAlignment: Text.AlignHCenter
        color: pane.look.page.text
        font.family: pane.look.font
        font.pixelSize: pane.look.textSize
        wrapMode: Text.Wrap
        textFormat: Text.PlainText
    }
    Column {
        anchors.centerIn: parent
        width: Math.min(300, parent.width - 48)
        spacing: 14
        Icon {
            anchors.horizontalCenter: parent.horizontalCenter
            size: 44
            stroke: 1.2
            color: pane.look.accent
            path: App.lockPath
        }
        Column {
            width: parent.width
            spacing: 4
            Line {
                text: "This topic is locked"
                font.pixelSize: 18
                font.weight: Font.DemiBold
                Accessible.role: Accessible.Heading
            }
            Line { text: pane.label }
        }
        Line {
            text: App.lock.pin ? "Enter your PIN to view this topic." : "The file with your PIN is missing or damaged. Choose a new PIN to view this topic."
            color: pane.look.page.muted
        }
        Row {
            visible: App.lock.pin
            width: parent.width
            spacing: 8
            PinField {
                id: pin
                look: pane.look
                on: pane.look.page
                width: parent.width - go.width - 8
                placeholderText: "PIN"
                onAccepted: pane.unlock()
                onTextEdited: problem.text = ""
            }
            Btn {
                id: go
                look: pane.look
                on: pane.look.page
                height: pin.height
                text: "Unlock"
                pad: 16
                primary: enabled
                enabled: pin.text !== "" && !pane.busy
                weight: Font.DemiBold
                onClicked: pane.unlock()
            }
        }
        Line {
            id: problem
            visible: text !== ""
            color: pane.look.colors.hot
        }
        Btn {
            look: pane.look
            on: pane.look.page
            anchors.horizontalCenter: parent.horizontalCenter
            plain: App.lock.pin
            text: App.lock.pin ? "Forgot your PIN?" : "Choose a PIN"
            onClicked: App.lock.pin ? App.askToResetPin() : App.askPin("choose", null)
        }
    }
}
