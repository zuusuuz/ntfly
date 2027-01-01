import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly
import "qrc:/ntfly/paths.js" as Paths

/// Asks which topic a file from a file manager should go to.
T.Popup {
    id: send
    property string file
    readonly property var places: [].concat(...App.servers.map((s) => s.topics.map((t) => ({ server: s.server.url, topic: t }))))

    function ask(path) {
        file = path
        open()
    }

    function choose(place) {
        App.open(place.server, place.topic.name)
        App.attach(file)
        // The list goes with it, so this comes last.
        close()
    }

    parent: T.Overlay.overlay
    x: Math.round((parent.width - width) / 2)
    y: Math.round((parent.height - height) / 2)
    width: Math.min(400, parent.width - 48)
    height: Math.min(parent.height - 48, top.height + list.contentHeight + 58)
    modal: true
    focus: true
    closePolicy: T.Popup.CloseOnEscape | T.Popup.CloseOnPressOutside
    onOpened: { list.currentIndex = 0; list.forceActiveFocus() }

    T.Overlay.modal: Rectangle { color: "#80000000"; radius: App.round }
    background: Card {
        line: Theme.card.line
        radius: Math.min(14, Theme.shape.rc)
        floating: true
    }
    contentItem: Item {
        Column {
            id: top
            x: 22
            y: 20
            width: parent.width - 44
            spacing: 4
            Words {
                width: parent.width
                text: "Send to which topic?"
                font.pixelSize: 17
                font.weight: Font.DemiBold
            }
            Words {
                width: parent.width
                text: Paths.name(send.file)
                color: Theme.card.muted
                wrapMode: Text.NoWrap
                elide: Text.ElideMiddle
            }
        }
        ListView {
            id: list
            x: 12
            y: top.height + 34
            width: parent.width - 24
            height: parent.height - y - 12
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            keyNavigationWraps: true
            model: send.visible ? send.places : []
            T.ScrollBar.vertical: ScrollBar {}
            delegate: T.AbstractButton {
                id: place
                required property var modelData
                required property int index
                width: list.width
                height: 44
                hoverEnabled: true
                Accessible.name: App.label(modelData.topic)
                onClicked: send.choose(modelData)
                Keys.onReturnPressed: send.choose(modelData)
                Keys.onEnterPressed: send.choose(modelData)
                background: Rectangle {
                    radius: Theme.r
                    color: place.hovered || place.activeFocus ? Theme.card.soft : "transparent"
                }
                contentItem: Item {
                    TopicIcon {
                        x: 10
                        anchors.verticalCenter: parent.verticalCenter
                        on: Theme.card
                        name: place.modelData.topic.name
                        kind: place.modelData.topic.icon ?? ""
                        color: place.modelData.topic.icon_color ?? ""
                        picture: place.modelData.topic.icon_image ?? ""
                    }
                    Words {
                        x: 46
                        width: parent.width - x - 10
                        anchors.verticalCenter: parent.verticalCenter
                        text: App.label(place.modelData.topic) + (App.servers.length > 1 ? `  ·  ${place.modelData.server.replace(/^https?:\/\//, "")}` : "")
                        wrapMode: Text.NoWrap
                        elide: Text.ElideRight
                    }
                }
            }
        }
    }
}
