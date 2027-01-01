import QtQuick
import io.github.zuusuuz.ntfly

/// Settings: which Ntfly this is, and where to find out more.
Column {
    id: page
    spacing: 36

    readonly property string home: "https://github.com/zuusuuz/ntfly"
    readonly property string screen: Qt.platform.pluginName === "xcb" ? "X11" : Qt.platform.pluginName.startsWith("wayland") ? "Wayland" : ""
    property bool checking: false
    property string updateProblem
    readonly property bool hasLog: (App.log?.file ?? null) !== null
    property string logProblem
    readonly property var facts: [
        { name: "Window", value: App.about.version + (App.about.package ? ` (${App.about.package})` : "") },
        { name: "Background service", value: App.restarting ? "Restarting…" : !App.backend.connected || !App.ready ? "Not connected"
            : App.serviceVersion || "An older version" },
        { name: "Qt", value: App.about.qt },
        { name: "System", value: [App.about.system, App.about.desktop, screen].filter((part) => part).join(", ") }
    ]

    Section {
        name: "About Ntfly"

        Row {
            width: parent.width
            spacing: 16
            Image {
                id: logo
                width: 64
                height: 64
                sourceSize: Qt.size(128, 128)
                source: "qrc:/ntfly/ntfly.svg"
                Accessible.ignored: true
            }
            Column {
                width: parent.width - logo.width - parent.spacing
                anchors.verticalCenter: parent.verticalCenter
                spacing: 2
                Words { text: "Ntfly"; font.pixelSize: 22; font.weight: Font.DemiBold }
                Words {
                    width: parent.width
                    text: "A fast, light, native ntfy client for Linux and Windows, built with Rust and Qt 6."
                    color: Theme.card.muted
                }
            }
        }

        Column {
            visible: App.outdated && !App.restarting
            width: parent.width
            spacing: 10
            Words {
                width: parent.width
                text: App.windowOutdated
                    ? "This window is older than the background service, most likely because Ntfly was updated while the window was open. Choose “Quit” in the menu of the tray icon, then open Ntfly again."
                    : "Ntfly was updated, but the background service is still the old version. Restart it to finish the update. The window stays open."
                color: Theme.colors.hot
            }
            Btn {
                visible: !App.windowOutdated
                primary: true
                text: "Restart background service"
                onClicked: App.restartService()
            }
        }

        Column {
            width: parent.width
            spacing: 8
            Repeater {
                model: page.facts
                Item {
                    id: fact
                    required property var modelData
                    readonly property int column: Math.min(180, Math.round(width * 0.42))
                    width: parent.width
                    height: Math.max(label.height, value.height)
                    Words { id: label; width: fact.column - 12; text: fact.modelData.name; color: Theme.card.muted }
                    Words { id: value; x: fact.column; width: parent.width - x; text: fact.modelData.value }
                }
            }
        }
        Flow {
            width: parent.width
            spacing: 8
            Btn {
                text: "Copy details"
                onClicked: App.copyText(page.facts.map((fact) => `${fact.name}: ${fact.value}`).join("\n"))
            }
            Btn {
                enabled: page.hasLog
                text: "Open log"
                onClicked: App.openFile(App.log.file)
            }
            Btn {
                enabled: page.hasLog
                text: "Delete log"
                onClicked: App.ask({ do: "delete_log" }, (ok, why) => page.logProblem = ok ? "" : why)
            }
        }
        Toggle {
            width: parent.width
            enabled: App.ready && App.log !== undefined
            text: "Write a log file"
            help: "Notes what Ntfly does and what goes wrong, for finding the cause of a problem. The file never gets larger than 5 MB: the oldest lines go first. It leaves out message texts, logins, server addresses and topic names, which get numbers instead."
            value: App.log?.on ?? false
            onFlipped: (on) => App.ask({ do: "save_log", on: on }, (ok, why) => page.logProblem = ok ? "" : why)
        }
        Words {
            visible: text !== ""
            width: parent.width
            text: page.logProblem
            color: Theme.colors.hot
        }
    }

    Section {
        name: "Updates"
        Setting {
            name: App.hasUpdate ? `Ntfly ${App.updates.latest} is available` : App.updates?.latest ? "This is the newest version" : "New versions"
            help: page.updateProblem ? "" : page.checking ? "Checking…" : App.updates?.checked ? `Last checked: ${App.momentText(App.updates.checked)}` : "Not checked yet"
            Btn {
                enabled: App.updates !== undefined && !page.checking
                text: "Check for updates"
                onClicked: {
                    page.checking = true
                    App.ask({ do: "check_for_updates" }, (ok, why) => {
                        page.checking = false
                        page.updateProblem = ok ? "" : why
                    })
                }
            }
        }
        Words {
            visible: text !== ""
            width: parent.width
            text: page.updateProblem
            color: Theme.colors.hot
        }
        Flow {
            visible: App.hasUpdate
            width: parent.width
            spacing: 8
            Btn {
                primary: true
                text: "Open download page"
                onClicked: App.openLink(`${page.home}/releases/tag/v${App.updates.latest}`)
            }
            Btn { text: "How to update"; onClicked: App.openLink(`${page.home}/blob/main/INSTALL.md`) }
        }
        Words {
            visible: App.about.package === "Flatpak"
            width: parent.width
            text: "This Ntfly is a Flatpak. Discover, GNOME Software or “flatpak update” bring new versions, if you installed it from Ntfly's own source."
            color: Theme.card.muted
            font.pixelSize: Theme.smallSize
        }
        Toggle {
            visible: App.about.package !== "Flatpak"
            enabled: App.updates !== undefined
            width: parent.width
            text: "Check once a day"
            help: "Asks GitHub for the newest version, and shows one popup when there is a new one. Nothing is downloaded or installed. GitHub sees your IP address and the version of Ntfly."
            value: App.updates?.check ?? false
            onFlipped: (on) => App.ask({ do: "save_updates", check: on })
        }
    }

    Section {
        name: "On the web"
        Setting {
            name: "What is new"
            help: "Every version and what changed in it, with the files to install."
            Btn { text: "Open releases"; onClicked: App.openLink(`${page.home}/releases`) }
        }
        Setting {
            name: "Report a problem"
            help: "Needs a GitHub account. Please add the details from “Copy details” above, and the log if you have one."
            Btn { text: "Open issues"; onClicked: App.openLink(`${page.home}/issues`) }
        }
        Setting {
            name: "Source code"
            help: "The code of Ntfly, and how to build it."
            Btn { text: "Open GitHub"; onClicked: App.openLink(page.home) }
        }
    }

    Section {
        name: "Licence"
        Words {
            width: parent.width
            text: "Ntfly is free software under the GNU General Public License, version 3. It comes without any warranty."
        }
        Words {
            width: parent.width
            text: "Ntfly is a separate project and not affiliated with ntfy. It is made with Claude, Anthropic’s AI model. It uses Qt, icons from Lucide and Simple Icons, and Rust packages under licences of their own."
            color: Theme.card.muted
            font.pixelSize: Theme.smallSize
        }
        Flow {
            width: parent.width
            spacing: 8
            Btn { text: "Read the licence"; onClicked: App.openLink(`${page.home}/blob/main/LICENSE`) }
            Btn { text: "Licences of the packages"; onClicked: App.openLink(`${page.home}/blob/main/data/third-party-licences.txt`) }
        }
    }
}
