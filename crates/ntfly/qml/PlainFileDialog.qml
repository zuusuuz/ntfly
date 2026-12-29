import QtQuick
import QtQuick.Dialogs

/// Qt's own file dialog.
FileDialog {
    /// The name of a file to save, or empty to pick one that is there.
    property string saves
    acceptLabel: saves !== "" ? "Save" : "Open"
    fileMode: saves !== "" ? FileDialog.SaveFile : FileDialog.OpenFile
    signal picked(string address)
    signal closed()
    onAccepted: picked(selectedFile.toString())
    onRejected: closed()
}
