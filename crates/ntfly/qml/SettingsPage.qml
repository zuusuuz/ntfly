import QtQuick
import io.github.zuusuuz.ntfly

/// The settings, on a few tabs.
Item {
    id: settings

    // On its way to a certain setting.
    Component.onCompleted: if (App.setting === "giphy") App.settingsTab = "General"

    readonly property var tabs: [
        { value: "Servers", name: width < 640 ? "Servers" : "Servers and accounts" }, { value: "General", name: "General" },
        { value: "Look", name: "Appearance" }, { value: "Popups", name: "Notifications" },
        { value: "About", name: "About" }
    ]

    Segments {
        id: strip
        x: Math.round((parent.width - width) / 2)
        y: 20
        width: Math.min(720, parent.width - (parent.width < 520 ? 24 : 48))
        implicitHeight: 40
        on: Theme.page
        even: false
        choices: settings.tabs
        value: App.settingsTab
        onPicked: (value) => App.settingsTab = value
    }
    Page {
        id: page
        // What is scrolled ends a little below the tabs, not right at them.
        anchors { fill: parent; topMargin: strip.y + strip.height + 16 }
        above: 12
        Loader {
            id: tab
            width: parent.width
            source: `Settings${App.settingsTab}.qml`
            onLoaded: page.contentY = 0
            Connections {
                target: tab.item
                ignoreUnknownSignals: true
                function onShowAt(y) { page.contentY = Math.max(0, Math.min(y, page.contentHeight - page.height)) }
            }
        }
    }
}
