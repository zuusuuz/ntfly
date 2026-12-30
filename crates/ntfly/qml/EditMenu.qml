import QtQuick
import io.github.zuusuuz.ntfly

/// The right-click menu of a text field: cut, copy, paste and so on.
Item {
    id: edit
    /// A TextField or a TextArea.
    required property var field
    property Look look: Theme
    readonly property bool secret: (field.echoMode ?? TextInput.Normal) !== TextInput.Normal

    anchors.fill: parent

    function showMenu(x, y) {
        if (!field.activeFocus) field.forceActiveFocus()
        const none = field.selectedText === ""
        menuOf.createObject(edit, { entries: [
            { name: "Undo", off: !field.canUndo, path: "M6 3.500L2.500 7 6 10.500M2.500 7h8a4 4 0 0 1 0 8H7", run: () => field.undo() },
            { name: "Redo", off: !field.canRedo, path: "M12 3.500L15.500 7 12 10.500M15.500 7h-8a4 4 0 0 0 0 8H11", run: () => field.redo() },
            null,
            { name: "Cut", off: none || secret || field.readOnly, path: "M5 3l6.500 9M13 3L6.500 12M5 11.500a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM13 11.500a2 2 0 1 0 0 4 2 2 0 0 0 0-4z", run: () => field.cut() },
            { name: "Copy", off: none || secret, path: "M6.500 6.500h8v8h-8zM11.500 6.500v-3h-8v8h3", run: () => field.copy() },
            { name: "Paste", off: !field.canPaste, path: "M6 3.500H4v11.500h10V3.500h-2M6.500 2.500h5v2.500h-5z", run: () => field.paste() },
            { name: "Delete", off: none || field.readOnly, path: "M3 4.500h12M7 4.500V3h4v1.500M4.500 4.500l.7 10.500h7.600l.7-10.500", run: () => field.remove(field.selectionStart, field.selectionEnd) },
            null,
            { name: "Select all", off: field.length === 0, path: "M3 3h12v12H3zM6 6.500h6M6 9h6M6 11.500h4", run: () => field.selectAll() }
        ] }).popup(edit, x, y)
    }

    TapHandler {
        acceptedButtons: Qt.RightButton
        // When it goes down, like in other programs.
        onPressedChanged: if (pressed) edit.showMenu(point.position.x, point.position.y)
    }
    Component {
        id: menuOf
        Menu {
            look: edit.look
            // Its entries still have to do their work.
            onClosed: destroy(500)
        }
    }
}
