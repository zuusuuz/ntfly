import QtQuick
import io.github.zuusuuz.ntfly
import QtQuick.Templates as T

/// One line of text to fill in.
T.TextField {
    id: field

    property var on: Theme.card
    /// A quiet word inside the field, before the text.
    property string label
    property bool bare: false

    implicitHeight: 38
    implicitWidth: 200
    leftPadding: label === "" ? 12 : 18 + labelText.implicitWidth
    rightPadding: 12
    verticalAlignment: TextInput.AlignVCenter
    color: on.text
    placeholderTextColor: on.muted
    selectionColor: Theme.accent
    selectedTextColor: Theme.colors.onAccent
    selectByMouse: true
    font.family: Theme.font
    font.pixelSize: Theme.textSize
    Accessible.name: label !== "" ? label : placeholderText

    background: Rectangle {
        radius: Theme.r
        color: field.on.field
        border.width: field.activeFocus ? 2 : 1
        border.color: field.activeFocus ? Theme.accent : field.on.line
        Text {
            id: labelText
            x: 12
            anchors.verticalCenter: parent.verticalCenter
            text: field.label
            color: field.on.muted
            font: field.font
        }
    }
    Text {
        x: field.leftPadding
        width: field.width - field.leftPadding - field.rightPadding
        anchors.verticalCenter: parent.verticalCenter
        visible: field.length === 0 && field.preeditText === ""
        text: field.placeholderText
        color: field.placeholderTextColor
        font: field.font
        elide: Text.ElideRight
    }
}
