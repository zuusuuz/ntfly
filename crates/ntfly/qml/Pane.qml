import QtQuick

/// A surface at edges of the window. Where two of these meet, its corner is as round as the window's.
Item {
    property alias color: surface.color
    property real round: 0
    property bool atLeft: false
    property bool atRight: false
    property bool atTop: false
    property bool atBottom: false

    clip: round > 0
    Rectangle {
        id: surface
        anchors.fill: parent
        // The other corners are out of sight.
        anchors.leftMargin: parent.atLeft ? 0 : -radius
        anchors.rightMargin: parent.atRight ? 0 : -radius
        anchors.topMargin: parent.atTop ? 0 : -radius
        anchors.bottomMargin: parent.atBottom ? 0 : -radius
        radius: parent.round
    }
}
