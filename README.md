<p align="center">
  <img src="data/io.github.zuusuuz.Ntfly.svg" width="112" alt="">
</p>

<h1 align="center">Ntfly</h1>

<p align="center">A fast, light, native ntfy client for Linux and Windows, built with Rust and Qt 6</p>

Ntfly (pronounced "notifly") brings the messages of your [ntfy](https://ntfy.sh) topics to your desktop. A small background service sits in the tray, keeps the connections open and shows the popups. The window, where you read, search and send, only uses memory while it is open. It works with ntfy.sh and with your own server, and it is not based on Electron.

![The Ntfly window, with topics on the left, messages on the right and the reply bar below](docs/images/window.png)

**Status:** early. It runs well on an Arch-based Linux with KDE Plasma and on Windows 11, and has had little testing elsewhere. Ntfly is a separate project and not affiliated with ntfy.

[Features](#features) · [Memory use](#memory-use) · [Install](#install) · [Usage](#usage) · [Security and privacy](#security-and-privacy) · [Made with AI](#made-with-ai) · [Development](#development) · [Licence](#licence-and-credits)

## Features

**Receiving**

- Any number of servers and topics, with passwords, access tokens, private certificate authorities and client certificates
- Popups with emoji tags, priorities, buttons and pictures, and with formatted text where the desktop can show it
- Messages you missed while offline are fetched, and summed up when there are many
- Quiet hours, or a weekly schedule with hours for each day. Urgent messages still come through.
- Muting for a while, and a minimum priority
- Rules for messages with certain words: highlight them, always show a popup that stays until you close it, or keep them quiet
- Urgent popups stay on screen until you close them; choose from which priority on, also for single topics
- Snooze: a popup comes back in 15 minutes, in an hour or in the morning
- Login codes (2FA) get a "copy" button, and can be deleted by themselves after some minutes
- Ntfly tells you when alerts could be missed: the tray icon changes and a popup appears when a server cannot be reached, and a warning says when messages may be missing. The background service starts again by itself after a crash
- A guide to [keeping messages on the server for longer](docs/keeping-messages.md), for when your computer is often off
- A silence alert for topics that should report regularly, such as nightly backups

**Reading**

- Images, GIFs, videos and sounds inside messages, and a large view with zoom and play controls
- History on your computer, with search by words, day and time
- Pinned messages, deleting with undo, and one view of all topics together
- Simple HTML, such as mails from a server, is shown as formatted text, and long rows of `=`, `-` or `#` become real lines. A button shows the message as it was sent
- Topics in the order you like: drag them in the sidebar
- A [PIN lock](#pin-lock) for single topics

**Sending**

- Everything is in the reply bar: markdown shown as you type, title, tags, priority, schedule, files and GIFs
- Saved replies that you send with one click
- How many messages you have sent today and how many your server still allows, with a note beside its name when few are left
- [From a terminal](#from-a-terminal), or from the right-click menu of your file manager if you turn that on

<img src="docs/images/reply-bar.png" width="640" alt="The reply bar with formatted text, a title, tags, a priority and a delay, and the list of tags above it">

**Looks**

- Six themes, light and dark: Original, Breeze, libadwaita, Windows 11, Darkly and ntfy Material. Ntfly follows your desktop unless you pick one.
- Your own colours, square corners, and a theme per topic
- An icon for every topic: over 600 to pick from, most of them app logos, or letters, or your own picture
- A narrow window hides the sidebar, so that Ntfly fits beside other windows

| Darkly | Windows 11, light |
| --- | --- |
| ![The window in the Darkly theme](docs/images/theme-darkly.png) | ![The window in the light Windows 11 theme](docs/images/theme-windows-11.png) |
| **libadwaita** | **Original, with square corners and no outlines** |
| ![The window in the libadwaita theme, with everything in one top bar](docs/images/theme-libadwaita.png) | ![The window in the Original theme with square corners](docs/images/theme-square.png) |

| Narrow window | Picking a topic's icon | Moving a topic |
| --- | --- | --- |
| ![Ntfly in a narrow window, without the sidebar](docs/images/narrow.png) | ![The icon picker with app logos and colours](docs/images/topic-icons.png) | ![A topic being dragged to another place in the sidebar](docs/images/drag.png) |

**On your desktop**

- Tray icon with unread counts, "mark as read" and a one-hour pause
- Search from KRunner on KDE
- Export and import of all settings and topics in one file, with the message history if you want, for Linux and Windows alike

| Popup on Windows 11 | Notification settings | Export and import |
| --- | --- | --- |
| ![A Windows popup with a Snooze button](docs/images/popup-windows.png) | ![Settings for popups and login codes](docs/images/notifications.png) | ![The buttons for export and import, and what is in the file](docs/images/export.png) |

## Memory use

Rough figures from everyday use, rounded up:

| | Linux | Windows |
| --- | --- | --- |
| Background service, always running | under 15 MB | under 5 MB |
| Window, only while open | 150 to 250 MB | 150 to 250 MB |

How much the window takes depends on what is in your topics: pictures, GIFs and videos need the most. Close it, and only the background service stays.

If you want the window smaller still, set "Scrolling" to "Low memory" under Settings, "General".

## Install

Download the file for your system from the [releases page](https://github.com/zuusuuz/ntfly/releases):

| System | File |
| --- | --- |
| Windows 10 and 11 | `-setup.exe` |
| Any Linux | `.flatpak` or `.AppImage` |
| Debian 12 and 13, Ubuntu 24.04 and 26.04 | `.deb` |
| Fedora, openSUSE Tumbleweed | `.rpm` |
| Any Linux, by hand | `.tar.gz` |

The Windows installer needs no administrator. It is not signed, so Windows may warn you: "More info", then "Run anyway".

**Arch Linux and relatives** build a package:

```sh
git clone https://github.com/zuusuuz/ntfly.git
cd ntfly/packaging/arch
makepkg -si
```

[INSTALL.md](INSTALL.md) has the commands for each of them, updating, removing, building from source and troubleshooting. It also says on which systems they were tried.

## Usage

1. Open Ntfly and add a topic: the server's address, and the topic's name. The first time, older messages fill the history without popups.
2. If the server needs a login, sign in under Settings, "Servers and accounts".
3. Turn on "Start when you log in" under Settings, "General", if you want Ntfly to be there from the start.
4. Close the window. Popups keep coming, and a click on the tray icon opens the window again. To stop Ntfly altogether, choose "Quit" in the tray icon's menu.

The three dots beside a topic open its menu: test notification, mute, the PIN lock, and "Topic Settings" with everything else, such as the friendly name and the icon.

Is ntfy behind a proxy? Turn on the proxy's WebSocket support (in Nginx Proxy Manager: "Websockets Support" on the proxy host). Without it, many proxies hold messages back.

### With the keyboard

- Tab and Shift+Tab go from one area to the next. In lists such as the topics, the arrow keys move and Enter selects.
- On a message, Enter opens its menu, and Tab goes to its buttons. On a topic, Shift+F10 opens its menu.
- In the message box, Tab indents by 4 spaces. Ctrl+Tab goes on to the buttons below, and Shift+Tab back to the messages.
- In the title, tags, priority and schedule panels, Tab goes on to the message text. The arrow keys move inside the panel.
- Ctrl+F goes to the search.

### From a terminal

```sh
ntfly --send photo.jpg --to photos
ntfly --to backups --title "Backup" --message "All done" --tags floppy_disk --priority high
```

`--to` takes the name or the friendly name of a topic you have in Ntfly. It uses the logins you saved there, and the window stays closed. `ntfly --help` lists everything.

### PIN lock

Choose "Lock with a PIN" in a topic's menu. Its messages stay hidden until you enter the PIN, and its popups only say that something came.

![A locked topic asks for the PIN](docs/images/pin.png)

The PIN is for people who look at your screen or use your session. It does not encrypt the messages on the disk, and it does not lock the topic on the server or on other devices.

## Security and privacy

- Logins are kept in the desktop's keyring or Windows' Credential Manager, never in a file.
- Pictures from servers other than your ntfy server load only when you ask, because loading them tells their server that you read the message. You can allow them for all topics, or for a single topic that you trust.
- Messages cannot start programs, and can only open `http`, `https` and `mailto` links.
- Messages in the history are not encrypted on the disk.

<details>
<summary>All the details</summary>

- Logins are stored in the desktop's keyring, or Windows' Credential Manager, never in a file, and are not sent over plain `http` to another computer unless the configuration allows it.
- Messages cannot open anything but `http`, `https` and `mailto` links. Simple HTML in them only becomes formatted text: scripts, styles and forms are left out, and nothing in it is loaded.
- The request of an `http` button never carries a server's login or client certificate.
- Redirects from an ntfy server are refused.
- Once a day, Ntfly asks GitHub for the newest version and shows a popup if there is one. Nothing is downloaded. You can turn this off under Settings, "About". The Flatpak does not do it, because it is updated another way.
- Giphy is only contacted after you add a key and press the GIF button, or to show a GIF from there.
- Images load by themselves only from the ntfy server, in messages and in popups. For others there is a button, because loading them tells their server that you read the message. You can change that in the settings. Videos and sounds load only once you press play. What a file is, is told from its content: PNG, JPEG, GIF and WebP images and common video and sound files are accepted. Text files and PDFs that your ntfy server keeps open in their own program, once their content is checked: Markdown, JSON, YAML, TOML and tables in the one you have set for them, all other text in your text editor. Scripts only ever open in the text editor, as a copy that cannot run, and so do tables with formulas in them. Everything else opens in the browser.
- The PIN lock is for people who look at your screen or use your session. The background service refuses to hand out messages of locked topics, to the window, KRunner and other programs, until the PIN is entered. The PIN is kept only as a slow hash (Argon2id), and wrong attempts make you wait. Messages are not encrypted on the disk, so the PIN does not stop someone who can read your files. A topic is not locked on the server or on other devices either. If you forget the PIN, it can be removed together with the messages of all locked topics.
- An exported file has no logins, certificates, PIN or Giphy key in it, and messages only if you turn on "Include message history", which leaves out topics locked with a PIN. It is not encrypted. It names your servers and topics, and anyone can read a topic without a login whose name they know, so keep the file private even without messages. An import uses no path from the file, never removes a lock, and changes neither the login nor the address of a server you already have.
- Login codes are looked for on your computer only. Messages that are deleted for having one are deleted permanently from this computer. The ntfy server keeps its copy until that expires, usually 12 hours.

</details>

## Made with AI

Ntfly is a team effort: a person decides what it should be and do, and tries it on real computers, and Claude, Anthropic's AI model, writes it. The code, the texts, the app icon and this page were made that way, in Claude Code.

Care went into keeping your logins and messages safe, as [Security and privacy](#security-and-privacy) describes, and automated tests check how the app behaves. Nobody has done an independent security review so far. All the code is here for anyone to read, so if you know your way around Rust, you are very welcome to look and to report what you find.

## Development

- `crates/ntfly-core`: messages, markdown, configuration and history. No desktop code.
- `crates/ntflyd`: the background service. It does not use Qt. What differs on Windows is in `src/windows`.
- `crates/ntfly`: the window, in Rust and QML. It talks to the service over the session bus, or on Windows a named pipe that only the user can open. The themes are in `qml/themes.js`.

[INSTALL.md](INSTALL.md#build-from-source) says how to build it. To test:

```sh
cargo test
# Also run the service against a real ntfy server program:
NTFY_BIN=/path/to/ntfy dbus-run-session -- cargo test -- --include-ignored
# On Windows, with an ntfy server that runs already:
#   $env:NTFY_URL = "http://127.0.0.1:2586"; cargo test -p ntflyd -- --include-ignored
```

## Licence and credits

Ntfly is free software under the [GNU General Public License, version 3](LICENSE) (GPL-3.0-only).

Ntfly is a client for [ntfy](https://github.com/binwiederhier/ntfy) by Philipp C. Heckel. Most topic icons are from [Lucide](https://lucide.dev) (ISC, see `data/icons-licence.txt`), and those of apps from [Simple Icons](https://simpleicons.org) (CC0). The logos are trademarks of their owners.
