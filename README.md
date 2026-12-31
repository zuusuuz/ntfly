# Ntfly

A native [ntfy](https://ntfy.sh) client for Linux and Windows: small, quick, and at home in the system tray. Not Electron.

**Status:** early. The background service and the window work. There is no download yet: build it, or a package, yourself.

## What works now

- Subscribes to topics on any number of ntfy servers, over WebSockets, and reconnects by itself, also after sleep
- Shows popups with markdown, emoji tags, priorities, links and buttons (`view`, `http` and `copy` actions)
- Follows updates, clears and deletes of a message
- Fetches messages missed while offline, and sums them up when there are many
- Tray icon with unread counts, "mark as read" and a one-hour pause
- Password, access token, private certificate authority and client certificate support
- Signing in to your own server or ntfy.sh in the window. A password is swapped for an access token where the server allows it, and the topics of your account can be added with a click
- Local history, with search by words, day and time of day, the latest first or last, and grouped by day if you like
- A window to read, send (title, tags, priority, schedule, file, with markdown shown as you type, and code in a box) and change settings
- Friendly names and icons for topics (208 to pick from, letters, or a picture of your own), and a view of all topics together
- Quiet hours that let urgent messages through, and rules that highlight, mute or always show messages with certain words
- "Send with Ntfly" in the menus of Dolphin, Files (Nautilus), Thunar, Nemo and Caja, if you turn it on
- A menu for every topic: rename, edit, mute (also for a while), test notification, options, unsubscribe
- Images, GIFs, videos and sounds shown inside messages, and kept after the server has deleted them. A click shows a picture or video large, with zoom and play controls
- Deleting messages, with undo and a list of deleted ones, by topic, to bring back or remove for good
- Pinned messages at the top of a topic, and saved messages that you send with one click
- A PIN lock for single topics: their messages stay hidden until you enter the PIN, and their popups only say that something came
- Snooze: a popup comes back in 15 minutes, in an hour or in the morning
- Login codes (2FA) are recognised: a button on the popup copies the code, and these messages can be deleted by themselves after some minutes
- A silence alert for topics that should report regularly, such as nightly backups
- Export and import of all settings and topics in one file, for Linux and Windows alike. You see what will change first
- Search from KRunner on KDE (put `ntfy` in front of the words to see messages first), and sending from a terminal
- Pictures in popups, large on Windows and KDE
- Notification sounds, a minimum priority, and popups without the text
- A GIF button that searches Giphy, with your own free key
- Six themes, light and dark, with colours you can change. It follows the desktop's look unless you pick one, and Breeze and Darkly take the colours of KDE's colour scheme. A topic can have a theme of its own.

## Build and run

You need Rust 1.89 or newer, a C++ compiler, and Qt 6.4 or newer with Qt Quick:

| Distribution | Packages |
| --- | --- |
| Arch | `qt6-base qt6-declarative qt6-svg qt6-imageformats qt6-multimedia noto-fonts-emoji` |
| Fedora | `qt6-qtbase-devel qt6-qtdeclarative-devel qt6-qtsvg qt6-qtimageformats qt6-qtmultimedia google-noto-color-emoji-fonts` |
| Debian, Ubuntu | `qt6-base-dev qt6-declarative-dev qt6-svg-dev qml6-module-qtquick qml6-module-qtquick-window qml6-module-qtquick-layouts qml6-module-qtquick-templates qml6-module-qtquick-dialogs qml6-module-qtquick-controls qml6-module-qtmultimedia qt6-image-formats-plugins fonts-noto-color-emoji` |

The Arch and Ubuntu 24.04 lists have been tried so far. The image formats are for WebP and the multimedia package is for videos and sounds: without them, only those are missing.

```sh
cargo build --release
./target/release/ntfly
```

To add it to the menu with its own icon, run `sudo packaging/install.sh / /usr/local`, or make a package as below.

The window starts the background service, which stays in the tray after the window closes. Keep both programs in the same folder.

To use the service without the window, build it alone with `cargo build --release -p ntflyd`. That needs no Qt. Copy `config.example.toml` to `~/.config/ntfly/config.toml`, edit it, then run `./target/release/ntflyd check` and `./target/release/ntflyd`. For a server with a login, set `auth` in the file and run `ntflyd login https://ntfy.example.com`.

Changing something in the window rewrites `config.toml`, without any comments you put in it.

## Sending from a terminal

```sh
ntfly --send photo.jpg --to photos
ntfly --to backups --title "Backup" --message "All done" --tags floppy_disk --priority high
```

`--to` takes the name or the friendly name of a topic you have in Ntfly. The logins are those you saved there, and the window stays closed. `ntfly --help` lists everything.

If ntfy is behind a proxy, turn on the proxy's WebSocket support (in Nginx Proxy Manager: "Websockets Support" on the proxy host). Without it, many proxies hold messages back.

## Packages

| For | From this folder | Tried |
| --- | --- | --- |
| Debian, Ubuntu | `cargo install cargo-deb`, then `cargo deb -p ntfly`. The file is in `target/debian`. | Ubuntu 24.04 |
| Arch | `cd packaging/arch && makepkg -si`. The same after a `git pull` updates it. | Arch, Qt 6.12 |
| Fedora, openSUSE | `cargo install cargo-generate-rpm`, then `cargo build --release` and `cargo generate-rpm -p crates/ntfly`. The file is in `target/generate-rpm`. | not yet |
| Windows | `packaging/windows/build.ps1`, see [Windows](#windows). | Windows Server 2025 |
| Flatpak | The commands are at the top of `packaging/flatpak/io.github.zuusuuz.Ntfly.yml`. | not yet |

Build a deb or rpm on the distribution you want to use it on, or an older one: it needs at least the Qt and C library it was built with.

## Windows

The same programs run on Windows 10 (1809) and 11. The installer needs no administrator, adds Ntfly to the start menu, and can start the service at login. The zip runs from any folder. Neither is signed yet, so Windows warns before the first start: "More info", then "Run anyway".

What is different there:

- Popups are Windows' own notifications. They show plain text and up to five buttons, and stay in the notification centre.
- Logins are in the Credential Manager, the settings in `%APPDATA%\ntfly`, and the history in `%LOCALAPPDATA%\ntfly`.
- "Send with Ntfly" is in Explorer's menu for files, under "Show more options" in Windows 11.

To build it, install these, put Qt's `bin` folder into `PATH`, and run `packaging\windows\build.ps1`:

- [Rust](https://rustup.rs), which offers to install Microsoft's C++ build tools as well
- [Qt](https://www.qt.io/download-qt-installer-oss) 6.8 or newer for MSVC 2022, with Qt Multimedia and Qt Image Formats
- [Inno Setup 6](https://jrsoftware.org/isinfo.php)

GitHub does the same for every pull request: the installer is among the files of the "Windows" workflow's run.

## Security

- Logins are stored in the desktop's keyring, or Windows' Credential Manager, never in a file, and are not sent over plain `http` to another computer unless the configuration allows it.
- Messages cannot open anything but `http`, `https` and `mailto` links, and HTML in them is shown as text.
- The request of an `http` button never carries a server's login or client certificate.
- Redirects from an ntfy server are refused.
- Giphy is only contacted after you add a key and press the GIF button, or to show a GIF from there.
- Images load by themselves only from the ntfy server, in messages and in popups. For others there is a button, because loading them tells their server that you read the message. You can change that in the settings. Videos and sounds load only once you press play. What a file is, is told from its content: PNG, JPEG, GIF and WebP images and common video and sound files are accepted, and anything else opens in the browser.

- The PIN lock is for people who look at your screen or use your session. The background service refuses to hand out messages of locked topics, to the window, KRunner and other programs, until the PIN is entered. The PIN is kept only as a slow hash (Argon2id), and wrong attempts make you wait. Messages are not encrypted on the disk, so the PIN does not stop someone who can read your files. A topic is not locked on the server or on other devices either. If you forget the PIN, it can be removed together with the messages of all locked topics.
- An exported file has no messages, logins, certificates, PIN or Giphy key in it. It does name your servers and topics, and anyone can read a topic without a login whose name they know, so keep the file private. An import uses no path from the file, never removes a lock, and changes neither the login nor the address of a server you already have.
- Login codes are looked for on your computer only. Messages that are deleted for having one are deleted permanently from this computer. The ntfy server keeps its copy until that expires, usually 12 hours.

## Layout

- `crates/ntfly-core`: messages, markdown, configuration and history. No desktop code.
- `crates/ntflyd`: the background service. It does not use Qt. What differs on Windows is in `src/windows`.
- `crates/ntfly`: the window, in Rust and QML. It talks to the service over the session bus, or on Windows a named pipe that only the user can open, and all its memory is freed when it closes. The themes are in `qml/themes.js`.

## Icons

Most topic icons are from [Lucide](https://lucide.dev) (ISC, see `data/icons-licence.txt`), and those of apps from [Simple Icons](https://simpleicons.org) (CC0). The logos are trademarks of their owners.

## Tests

```sh
cargo test
# Also run the service against a real ntfy server program:
NTFY_BIN=/path/to/ntfy dbus-run-session -- cargo test -- --include-ignored
# On Windows, with an ntfy server that runs already:
#   $env:NTFY_URL = "http://127.0.0.1:2586"; cargo test -p ntflyd -- --include-ignored
```
