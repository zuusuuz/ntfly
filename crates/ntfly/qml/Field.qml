import QtQuick
import io.github.zuusuuz.ntfly
import QtQuick.Templates as T

/// One line of text to fill in.
T.TextField {
    id: field
    property Look look: Theme

    property var on: look.card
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
    selectionColor: look.accent
    selectedTextColor: look.colors.onAccent
    selectByMouse: true
    cursorDelegate: Caret { look: field.look }
    font.family: look.font
    font.pixelSize: look.textSize
    Accessible.name: label !== "" ? label : placeholderText

    background: Rectangle {
        radius: look.r
        color: field.on.field
        border.width: under ? 1 : field.activeFocus ? 2 : field.look.shape.fieldLine === false ? 0 : 1
        border.color: field.activeFocus && !under ? field.look.accent : field.on.line
        readonly property bool under: field.look.shape.under === true
        Rectangle {
            visible: parent.under
            anchors.bottom: parent.bottom
            x: 2
            width: parent.width - 4
            height: field.activeFocus ? 2 : 1
            color: field.activeFocus ? field.look.accent : field.on.under
        }
        Text {
            id: labelText
            x: 12
            anchors.verticalCenter: parent.verticalCenter
            text: field.label
            color: field.on.muted
            font: field.font
        }
    }
    Keys.onMenuPressed: menu.showMenu(cursorRectangle.x, height)
    EditMenu { id: menu; field: field; look: field.look }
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
