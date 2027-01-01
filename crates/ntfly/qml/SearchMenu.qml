import QtQuick
import QtQuick.Templates as T
import io.github.zuusuuz.ntfly

/// Below the search field: which days and times to show, and in what order.
T.Popup {
    id: menu

    readonly property var when: App.when
    readonly property string first: when?.first ?? ""
    readonly property string last: when?.last ?? ""
    /// The first of the month that the calendar shows.
    property var month: new Date()
    readonly property var region: Qt.locale()
    property bool bad: false

    width: 316
    height: column.height + 28
    margins: 8
    padding: 14
    focus: true
    closePolicy: T.Popup.CloseOnEscape | T.Popup.CloseOnPressOutsideParent
    onAboutToShow: {
        const at = first !== "" ? App.dayOf(last) : new Date()
        month = new Date(at.getFullYear(), at.getMonth(), 1)
        from.text = App.clockOf(when?.start ?? -1)
        to.text = App.clockOf(when?.end ?? -1)
        bad = false
    }
    background: Card {
        line: Theme.card.line
        radius: Math.min(14, Theme.shape.rc)
        floating: true
    }

    function change(what) {
        const next = Object.assign({ first: "", last: "", start: -1, end: -1 }, when, what)
        App.when = next.first === "" && next.start < 0 && next.end < 0 ? null : next
    }
    function pickDays(back, until) {
        const now = new Date(), day = (n) => new Date(now.getFullYear(), now.getMonth(), now.getDate() - n)
        change({ first: App.keyOfDay(day(back)), last: App.keyOfDay(day(until)) })
        month = new Date(day(until).getFullYear(), day(until).getMonth(), 1)
    }
    /// A second day makes it a range, and a third one starts again.
    function pickDay(key) {
        if (first === "" || first !== last) change({ first: key, last: key })
        else if (key < first) change({ first: key })
        else change({ last: key })
    }
    /// Minutes since midnight of what was typed: 9, 9am, 9:30 pm or 21:30. -1 for nothing, NaN for anything else.
    function minutes(text) {
        if (text.trim() === "") return -1
        const m = /^(\d{1,2})(?:[:.](\d{2}))?\s*([ap])?\.?(?:m\.?)?$/i.exec(text.trim())
        if (!m) return NaN
        let hour = Number(m[1])
        const minute = Number(m[2] ?? 0)
        if (m[3]) {
            if (hour < 1 || hour > 12) return NaN
            hour = hour % 12 + (m[3].toLowerCase() === "p" ? 12 : 0)
        }
        return hour < 24 && minute < 60 ? hour * 60 + minute : NaN
    }
    function readTimes() {
        const start = minutes(from.text), end = minutes(to.text)
        bad = isNaN(start) || isNaN(end)
        if (!bad) change({ start: start, end: end })
    }

    contentItem: Item {
        Column {
            id: column
            readonly property string arrows: "row"
            width: parent.width
            spacing: 12

            Flow {
                width: parent.width
                spacing: 6
                Repeater {
                    model: [["Any time", null], ["Today", 0, 0], ["Yesterday", 1, 1], ["Last 7 days", 6, 0], ["Last 30 days", 29, 0]]
                    Btn {
                        required property var modelData
                        readonly property var keys: {
                            const now = App.today === "" ? new Date() : App.dayOf(App.today)
                            return [modelData[1], modelData[2]].map((n) => App.keyOfDay(new Date(now.getFullYear(), now.getMonth(), now.getDate() - n)))
                        }
                        implicitHeight: 30
                        pad: 10
                        text: modelData[0]
                        selected: modelData[1] === null ? menu.when === null : menu.first === keys[0] && menu.last === keys[1]
                        font.pixelSize: Theme.smallSize
                        onClicked: {
                            if (modelData[1] !== null) return menu.pickDays(modelData[1], modelData[2])
                            App.when = null
                            from.clear()
                            to.clear()
                            menu.bad = false
                        }
                    }
                }
            }

            Item {
                width: parent.width
                height: 30
                Words {
                    x: 6
                    anchors.verticalCenter: parent.verticalCenter
                    text: menu.month.toLocaleDateString(menu.region, "MMMM yyyy")
                    font.weight: Font.DemiBold
                }
                Row {
                    anchors.right: parent.right
                    Repeater {
                        model: [{ by: -1, tip: "Previous month", path: "M11 4L6 9l5 5" }, { by: 1, tip: "Next month", path: "M7 4l5 5-5 5" }]
                        Btn {
                            required property var modelData
                            implicitHeight: 30
                            plain: true
                            path: modelData.path
                            tip: modelData.tip
                            onClicked: menu.month = new Date(menu.month.getFullYear(), menu.month.getMonth() + modelData.by, 1)
                        }
                    }
                }
            }
            Grid {
                id: days
                readonly property string arrows: "list"
                readonly property int start: menu.region.firstDayOfWeek % 7
                readonly property int cell: Math.floor(parent.width / 7)
                columns: 7
                Repeater {
                    model: 7
                    Words {
                        required property int index
                        width: days.cell
                        height: 24
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                        text: menu.region.dayName((days.start + index) % 7, Locale.ShortFormat)
                        color: Theme.card.muted
                        font.pixelSize: 12
                    }
                }
                Repeater {
                    model: 42
                    T.AbstractButton {
                        id: day
                        required property int index
                        readonly property var date: new Date(menu.month.getFullYear(), menu.month.getMonth(),
                            1 - (menu.month.getDay() - days.start + 7) % 7 + index)
                        readonly property string key: App.keyOfDay(date)
                        readonly property bool inside: menu.first !== "" && key >= menu.first && key <= menu.last
                        readonly property bool end: menu.first !== "" && (key === menu.first || key === menu.last)
                        readonly property bool current: key === (menu.last !== "" ? menu.last : App.today)
                        width: days.cell
                        height: 32
                        enabled: key <= App.today
                        hoverEnabled: true
                        focusPolicy: Qt.TabFocus
                        Accessible.name: App.dateText(date)
                        onClicked: menu.pickDay(key)
                        background: Item {
                            // The days between the first and the last one form a band.
                            Rectangle {
                                visible: day.inside && menu.first !== menu.last
                                x: day.key === menu.first ? parent.width / 2 : 0
                                y: 1
                                width: parent.width - x - (day.key === menu.last ? parent.width / 2 : 0)
                                height: 30
                                color: Theme.card.soft
                            }
                            Rectangle {
                                anchors.centerIn: parent
                                width: 30
                                height: 30
                                radius: Math.min(15, Theme.r * 2)
                                color: day.end ? Theme.accent : day.hovered && !day.inside ? Theme.card.soft : "transparent"
                                border.width: day.visualFocus ? 2 : day.key === App.today && !day.end ? 1 : 0
                                border.color: day.visualFocus && day.end ? Theme.card.text : Theme.accent
                            }
                        }
                        contentItem: Text {
                            text: day.date.getDate()
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                            color: day.end ? Theme.colors.onAccent : day.date.getMonth() === menu.month.getMonth() ? Theme.card.text : Theme.card.muted
                            opacity: day.enabled ? 1 : 0.45
                            font.family: Theme.font
                            font.pixelSize: Theme.smallSize
                        }
                    }
                }
            }

            Row {
                width: parent.width
                spacing: 8
                Field {
                    id: from
                    width: (parent.width - 8) / 2
                    label: "From"
                    placeholderText: "9:00"
                    onTextEdited: menu.readTimes()
                }
                Field {
                    id: to
                    width: (parent.width - 8) / 2
                    label: "To"
                    placeholderText: "17:30"
                    onTextEdited: menu.readTimes()
                }
            }
            Words {
                width: parent.width
                text: menu.bad ? "Write a time like 9am or 21:30." : "Shows messages from this time of day, on each of the chosen days."
                color: menu.bad ? Theme.colors.hot : Theme.card.muted
                font.pixelSize: Theme.smallSize
            }

            Rectangle { width: parent.width; height: 1; color: Theme.card.line }
            Segments {
                width: parent.width
                choices: [{ value: "down", name: "Latest first" }, { value: "up", name: "Latest last" }]
                value: App.prefs.order
                onPicked: (value) => App.setPref("order", value)
            }
        }
    }
}
