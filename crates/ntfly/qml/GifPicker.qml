import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly

/// Finds GIFs on GIPHY with the user's own key. Nothing is asked of GIPHY before this opens.
/// GIPHY wants its answers and pictures to come straight from its servers, so none are kept.
Flyout {
    id: picker

    signal chosen(var gif)

    property var found: []
    property string problem
    property bool busy: false
    property int asked: 0

    onOpenedChanged: {
        asked++
        found = []
        problem = ""
        field.clear()
        if (!opened || !App.hasGiphyKey) return
        Qt.callLater(field.forceActiveFocus)
        search()
    }

    function search() {
        const wanted = field.text.trim().slice(0, 50), turn = ++asked
        busy = true
        App.withGiphyKey((ok, key) => {
            if (turn !== asked) return
            if (!ok) return finish([], `The Giphy key cannot be read: ${key}`)
            const query = [`api_key=${encodeURIComponent(key)}`, "limit=24", "rating=pg-13"]
            const language = /^[a-z]{2}(?=_|$)/.exec(Qt.locale().name)
            if (wanted !== "") query.push(`q=${encodeURIComponent(wanted)}`)
            if (wanted !== "" && language) query.push(`lang=${language[0]}`)
            const request = new XMLHttpRequest()
            request.onreadystatechange = () => {
                if (request.readyState !== XMLHttpRequest.DONE || turn !== asked) return
                if (request.status === 401 || request.status === 403) return finish([], "Giphy did not accept the key. You can change it in the settings.")
                if (request.status === 429) return finish([], "Your Giphy key has reached its limit for now. Try again later.")
                if (request.status !== 200) return finish([], "Giphy cannot be reached.")
                finish(read(request.responseText), "")
            }
            request.open("GET", `https://api.giphy.com/v1/gifs/${wanted === "" ? "trending" : "search"}?${query.join("&")}`)
            request.send()
        })
    }
    function read(text) {
        try {
            return JSON.parse(text).data.map((gif) => ({
                title: gif.title || "GIF",
                preview: gif.images.fixed_width.url,
                // The largest that is still quick to load.
                url: (gif.images.downsized?.url || gif.images.original.url)
            })).filter((gif) => isGiphy(gif.preview) && isGiphy(gif.url))
        } catch (e) {
            return []
        }
    }
    function isGiphy(url) {
        return /^https:\/\/[a-z0-9-]+\.giphy\.com\//.test(url)
    }
    function finish(list, why) {
        busy = false
        found = list
        problem = why
    }

    Column {
        visible: !App.hasGiphyKey
        width: parent.width
        spacing: 10
        Text {
            width: parent.width
            text: "Searching for GIFs needs a free key from Giphy. You only need to add the key once, in the settings."
            color: look.card.text
            font.family: look.font
            font.pixelSize: look.textSize
            wrapMode: Text.Wrap
        }
        Btn {
            look: picker.look
            text: "Open settings"
            onClicked: { picker.close(); App.showSetting("giphy") }
        }
    }

    Field {
        look: picker.look
        id: field
        visible: App.hasGiphyKey
        width: parent.width
        placeholderText: "Search GIPHY"
        onTextEdited: delay.restart()
        onAccepted: { delay.stop(); picker.search() }
        Timer {
            id: delay
            // Free keys allow 100 searches an hour, so not one for every letter.
            interval: 600
            onTriggered: picker.search()
        }
    }
    GridView {
        id: grid
        readonly property string arrows: "list"
        keyNavigationEnabled: false
        visible: App.hasGiphyKey
        width: parent.width
        height: 230
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        cellWidth: Math.floor((width - 10) / 3)
        cellHeight: 112
        cacheBuffer: 0
        model: picker.found
        T.ScrollBar.vertical: ScrollBar { look: picker.look; on: look.card }
        delegate: T.AbstractButton {
            id: cell
            required property var modelData
            width: grid.cellWidth - 6
            height: grid.cellHeight - 6
            hoverEnabled: true
            focusPolicy: Qt.TabFocus
            Accessible.name: modelData.title
            onClicked: picker.chosen({ url: modelData.url, name: `${modelData.title.replace(/ GIF( by .*)?$/, "")}.gif` })
            background: Rectangle {
                color: look.card.soft
                border.width: cell.hovered || cell.visualFocus ? 2 : 0
                border.color: look.accent
            }
            contentItem: Item {
                clip: true
                AnimatedImage {
                    anchors.fill: parent
                    anchors.margins: 2
                    source: cell.modelData.preview
                    asynchronous: true
                    cache: false
                    playing: App.windowActive
                    fillMode: Image.PreserveAspectCrop
                }
            }
        }
        Text {
            anchors.centerIn: parent
            width: parent.width - 40
            visible: picker.found.length === 0
            text: picker.busy ? "Searching…" : picker.problem !== "" ? picker.problem : "No GIFs found."
            color: look.card.muted
            font.family: look.font
            font.pixelSize: look.textSize
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
        }
    }
    Text {
        visible: App.hasGiphyKey
        width: parent.width
        text: "Powered By GIPHY"
        color: look.card.text
        font.family: look.font
        font.pixelSize: look.smallSize
        font.weight: Font.Bold
        horizontalAlignment: Text.AlignRight
    }
}
