import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly
import "qrc:/ntfly/themes.js" as Themes

/// The servers with their topics.
Rectangle {
    id: sidebar
    color: Theme.side.bg

    component Entry: T.AbstractButton {
        id: entry
        property bool open: false
        width: parent.width
        height: 40
        hoverEnabled: true
        focusPolicy: Qt.TabFocus
        Accessible.name: text
        background: Rectangle {
            radius: Theme.r
            color: entry.open || entry.hovered ? Theme.side.soft : "transparent"
            border.width: entry.visualFocus ? 2 : 0
            border.color: Theme.accent
            Rectangle {
                visible: entry.open && Theme.shape.mark === true
                y: 12
                width: 3
                height: 16
                radius: 2
                color: Theme.accent
            }
        }
    }
    component Label: Text {
        color: Theme.side.text
        font.family: Theme.font
        font.pixelSize: Theme.textSize
        elide: Text.ElideRight
        textFormat: Text.PlainText
        verticalAlignment: Text.AlignVCenter
    }

    Rectangle {
        anchors.right: parent.right
        width: 1
        height: parent.height
        color: Theme.side.line
    }

    Flickable {
        id: flick
        anchors { left: parent.left; right: parent.right; top: parent.top; bottom: foot.top }
        contentHeight: list.height + 24
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        T.ScrollBar.vertical: ScrollBar { on: Theme.side }

        Column {
            id: list
            x: 12
            y: 16
            width: flick.width - 24
            spacing: 20

            Entry {
                visible: App.servers.reduce((sum, s) => sum + s.topics.length, 0) > 1
                text: "All notifications"
                open: App.view === "topic" && App.all
                onClicked: App.open("", "")
                contentItem: Label {
                    leftPadding: Theme.shape.icons !== undefined ? 42 : Theme.shape.mark ? 12 : 8
                    text: "All notifications"
                    font.weight: parent.open ? Font.DemiBold : Font.Normal
                    Icon {
                        visible: Theme.shape.icons !== undefined
                        x: 12
                        anchors.verticalCenter: parent.verticalCenter
                        size: 16
                        color: Theme.side.muted
                        path: "M9 2.500a4.500 4.500 0 0 0-4.500 4.500c0 4-1.500 5.500-1.500 5.500h12s-1.500-1.500-1.500-5.500A4.500 4.500 0 0 0 9 2.500zM7.500 15a1.700 1.700 0 0 0 3 0"
                    }
                }
            }

            Repeater {
                model: App.servers
                Column {
                    id: group
                    required property var modelData
                    readonly property var server: modelData.server
                    width: list.width
                    spacing: 2

                    Item {
                        width: parent.width
                        height: 28
                        Label {
                            id: serverName
                            x: 8
                            width: Math.min(implicitWidth, parent.width - 34)
                            height: parent.height
                            text: group.server.url.replace(/^https?:\/\//, "")
                            color: Theme.side.muted
                            font.pixelSize: Theme.smallSize
                            font.weight: Font.DemiBold
                        }
                        Rectangle {
                            visible: Theme.shape.join === true
                            anchors.verticalCenter: parent.verticalCenter
                            x: serverName.x + serverName.width + 10
                            width: parent.width - x - 28
                            height: 1
                            color: Theme.side.line
                        }
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.right: parent.right
                            anchors.rightMargin: 8
                            width: 8
                            height: 8
                            radius: 4
                            visible: group.modelData.topics.length > 0
                            color: !group.modelData.problem ? "#8fbf7f"
                                : group.modelData.problem === "connecting" ? Theme.side.muted : Theme.colors.hot
                            Accessible.role: Accessible.Indicator
                            Accessible.name: group.modelData.problem ? "Not connected" : "Connected"
                        }
                    }

                    Repeater {
                        model: group.modelData.topics
                        Entry {
                            id: topic
                            required property var modelData
                            readonly property bool icons: Theme.shape.icons !== undefined
                            readonly property bool tiled: Theme.shape.icons === "tile"
                            text: App.label(modelData)
                            open: App.view === "topic" && App.current?.server === group.server.url
                                && App.current?.topic === modelData.name
                            onClicked: App.open(group.server.url, modelData.name)

                            contentItem: Item {
                                Rectangle {
                                    id: tile
                                    visible: topic.icons
                                    x: 8
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 24
                                    height: 24
                                    radius: 7
                                    color: topic.tiled ? Themes.tile(topic.modelData.name) : "transparent"
                                    Icon {
                                        anchors.centerIn: parent
                                        size: 16
                                        box: 16
                                        stroke: 1.7
                                        color: topic.tiled ? "#ffffff" : Theme.side.muted
                                        path: "M2.500 3.500h11v7.500H7.500L4.500 13.500V11h-2z"
                                    }
                                }
                                Label {
                                    anchors.left: parent.left
                                    anchors.right: extra.left
                                    anchors.leftMargin: topic.icons ? 42 : Theme.shape.mark ? 12 : 8
                                    anchors.rightMargin: 8
                                    height: parent.height
                                    text: topic.text
                                    font.weight: topic.open || topic.modelData.unread > 0 ? Font.DemiBold : Font.Normal
                                }
                                Row {
                                    id: extra
                                    anchors.right: parent.right
                                    anchors.rightMargin: 10
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 8
                                    Label {
                                        visible: topic.modelData.muted
                                        text: "Muted"
                                        color: Theme.side.muted
                                        font.pixelSize: 12
                                    }
                                    Rectangle {
                                        visible: topic.modelData.unread > 0
                                        width: Math.max(22, count.implicitWidth + 14)
                                        height: 20
                                        radius: Math.min(Theme.r, 10)
                                        color: Theme.accent
                                        Label {
                                            id: count
                                            anchors.centerIn: parent
                                            text: topic.modelData.unread > 999 ? "999+" : topic.modelData.unread
                                            color: Theme.colors.onAccent
                                            font.pixelSize: 12
                                            font.weight: Font.DemiBold
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    Column {
        id: foot
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 12; bottomMargin: 16 }
        spacing: 2
        Repeater {
            model: [{ view: "add", name: "Add topic" }, { view: "settings", name: "Settings" }]
            Entry {
                required property var modelData
                text: modelData.name
                open: App.view === modelData.view
                onClicked: App.view = modelData.view
                contentItem: Label { leftPadding: 12; text: modelData.name }
            }
        }
    }
}
