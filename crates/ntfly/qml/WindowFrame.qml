import QtQuick
import QtQuick.Window

/// For a window without a frame from the desktop: a thin line around it, and edges to change its size with.
Item {
    id: frame
    property real round: 0
    property color line

    readonly property Window window: Window.window
    readonly property bool loose: window !== null && window.visibility === Window.Windowed

    Rectangle {
        anchors.fill: parent
        visible: frame.loose
        radius: frame.round
        color: "transparent"
        border.color: frame.line
    }

    component Edge: MouseArea {
        property int edges
        enabled: frame.loose
        cursorShape: edges === (Qt.LeftEdge | Qt.TopEdge) || edges === (Qt.RightEdge | Qt.BottomEdge) ? Qt.SizeFDiagCursor
            : edges === (Qt.RightEdge | Qt.TopEdge) || edges === (Qt.LeftEdge | Qt.BottomEdge) ? Qt.SizeBDiagCursor
            : edges & (Qt.LeftEdge | Qt.RightEdge) ? Qt.SizeHorCursor : Qt.SizeVerCursor
        onPressed: frame.window.startSystemResize(edges)
    }
    Edge { edges: Qt.TopEdge; width: parent.width; height: 4 }
    Edge { edges: Qt.BottomEdge; width: parent.width; height: 4; anchors.bottom: parent.bottom }
    Edge { edges: Qt.LeftEdge; width: 4; height: parent.height }
    Edge { edges: Qt.RightEdge; width: 4; height: parent.height; anchors.right: parent.right }
    // Last, so that the corners win over the sides.
    Edge { edges: Qt.LeftEdge | Qt.TopEdge; width: 10; height: 10 }
    Edge { edges: Qt.RightEdge | Qt.TopEdge; width: 10; height: 10; anchors.right: parent.right }
    Edge { edges: Qt.LeftEdge | Qt.BottomEdge; width: 10; height: 10; anchors.bottom: parent.bottom }
    Edge { edges: Qt.RightEdge | Qt.BottomEdge; width: 10; height: 10; anchors { right: parent.right; bottom: parent.bottom } }
}
