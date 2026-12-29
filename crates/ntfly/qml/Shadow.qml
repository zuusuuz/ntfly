import QtQuick

/// A soft shadow around the item that it lies under. Only the middle of the picture stretches.
BorderImage {
    /// "4" and "12" for cards with corners like that, or "popup".
    property string kind
    readonly property int reach: kind === "popup" ? 24 : 8
    readonly property int corner: reach + (kind === "4" ? 4 : 12)

    anchors.fill: parent
    anchors.margins: -reach
    source: `qrc:/ntfly/shadow-${kind}.png`
    border { left: corner; right: corner; top: corner; bottom: corner }
}
