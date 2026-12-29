import QtQuick
import QtQuick.Dialogs

/// Qt's own file dialog.
FileDialog {
    signal picked(string address)
    signal closed()
    onAccepted: picked(selectedFile.toString())
    onRejected: closed()
}
