import QtQuick
import io.github.zuusuuz.ntfly

/// The scroll bar of the messages. By itself, a list guesses its length from the few messages that exist at the
/// moment. Where these are of very different heights, the bar would change its size all the time. So this one
/// remembers how high each message was, and guesses from its text for those that were never on screen.
ScrollBar {
    id: bar
    required property ListView list

    property var heights: ({})
    property var guesses: ({})
    // As last measured: the height of each message, how far each is from the first one, and the whole length.
    // While the bar is held, all of this stays, so that the bar stays under the mouse.
    property var each: []
    property var starts: []
    property real length: 0
    property bool stale: true

    readonly property bool down: list.verticalLayoutDirection === ListView.TopToBottom
    readonly property int perLine: Math.max(20, Math.min(820, list.width - 48) / 7.5)

    function report(key, height) {
        if (heights[key] === height || height <= 0) return
        heights[key] = height
        remeasure()
    }
    function remeasure() {
        stale = true
        Qt.callLater(sync)
    }
    function guess(row) {
        if (guesses[row.key] !== undefined) return guesses[row.key]
        const m = JSON.parse(row.json)
        let lines = 0
        for (const line of m.html.split(/<br[^>]*>|<\/(?:p|li|tr|h\d|pre)>|\n/)) lines += Math.ceil(line.replace(/<[^>]*>/g, "").length / perLine)
        const file = m.file ? m.file.media === "image" ? 200 : 42 : 0
        return guesses[row.key] = 28 + (m.title !== "" ? 26 : 0) + lines * 20 + file + (m.actions.length > 0 ? 42 : 0)
    }
    function measure() {
        const all = [], from = []
        let at = list.headerItem?.height ?? 0
        for (let i = 0; i < list.count; i++) {
            const row = list.model.get(i), height = heights[row.key] ?? guess(row)
            all.push(height)
            from.push(at)
            at += height + list.spacing
        }
        each = all
        starts = from
        length = at - list.spacing + (list.footerItem?.height ?? 0)
        stale = false
    }
    /// How far the top of a message is from the top of the list.
    function topOf(i) {
        return down ? starts[i] : length - starts[i] - each[i]
    }
    /// Shows where the list is.
    function sync() {
        if (pressed) return
        if (stale) measure()
        if (each.length === 0 || length <= list.height) {
            size = 1
            position = 0
            return
        }
        const middle = list.width / 2
        let index = -1
        for (let y = 1; index < 0 && y < list.height; y += 12) index = list.indexAt(middle, list.contentY + y)
        const item = index < 0 || index >= each.length ? null : list.itemAtIndex(index)
        if (!item) return
        size = list.height / length
        position = Math.max(0, Math.min(1 - size, (topOf(index) + list.contentY - item.y) / length))
    }
    /// Moves the list to where the bar was dragged.
    function go() {
        const top = position * length, count = each.length
        const isFirst = position <= 0.0001, isLast = position >= 1 - size - 0.0001
        if (down ? isFirst : isLast) return list.positionViewAtBeginning()
        // Older ones may have been loaded in the meantime. They are for after this.
        if ((down ? isLast : isFirst) && list.count === count) return list.positionViewAtEnd()
        let low = 0, high = count - 1
        while (low < high) {
            // The last one, seen from the top, that begins above.
            const half = (low + high + 1) >> 1
            if (topOf(down ? half : count - 1 - half) <= top) low = half
            else high = half - 1
        }
        const index = down ? low : count - 1 - low
        list.positionViewAtIndex(index, ListView.Contain)
        const item = list.itemAtIndex(index)
        if (!item) return
        const inside = Math.max(0, Math.min(1, (top - topOf(index)) / each[index]))
        list.contentY = Math.round(item.y + inside * item.height)
    }

    onPositionChanged: if (pressed) go()
    onPressedChanged: if (!pressed) remeasure()
    Connections {
        target: bar.list
        function onContentYChanged() { bar.sync() }
        function onHeightChanged() { bar.sync() }
        function onCountChanged() { bar.remeasure() }
        function onContentHeightChanged() { Qt.callLater(bar.sync) }
    }
}
