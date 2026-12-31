# Installing Ntfly

The short version is in the [README](README.md#install). This page has every way to install Ntfly, how to update and remove it, and what to do when something does not work.

There is no public release yet, so you need access to the repository, and on Linux you build Ntfly yourself.

| System | How | Tried on |
| --- | --- | --- |
| [Windows](#windows) | Installer or zip | Windows 11, Windows Server 2025 |
| [Arch and relatives](#arch-linux-and-relatives) | `makepkg` | Arch, CachyOS with KDE Plasma |
| [Debian, Ubuntu](#debian-and-ubuntu) | `cargo deb` | Ubuntu 24.04: installs and starts |
| [Any Linux, from source](#build-from-source) | `cargo build` | Arch, Ubuntu 24.04 |
| [Fedora, openSUSE](#fedora-and-opensuse) | `cargo generate-rpm` | not yet |
| [Flatpak](#flatpak) | `flatpak-builder` | not yet |

An AppImage and an AUR package are ideas for later.

**Contents:** [Windows](#windows) · [Linux](#linux) · [Build from source](#build-from-source) · [The service without the window](#the-service-without-the-window) · [Where Ntfly keeps its files](#where-ntfly-keeps-its-files) · [Troubleshooting](#troubleshooting)

## Windows

Ntfly is made for 64-bit Windows 11, and for Windows 10 from version 1809 on. Windows 10 has not been tried.

### Install

1. Sign in to GitHub and open the [successful runs for `main`](https://github.com/zuusuuz/ntfly/actions/workflows/windows.yml?query=branch%3Amain+is%3Asuccess).
2. Open the newest one, and download "Ntfly for Windows" at the bottom of its page. GitHub keeps these files for a limited time.
3. Unpack the download. It holds two files, and you need only one:
   - `Ntfly-0.1.0-setup.exe` installs Ntfly for you alone, without an administrator. It adds Ntfly to the start menu, and can start it in the background when you sign in.
   - `Ntfly-0.1.0-portable.zip` runs from any folder. Unpack it and start `ntfly.exe`. Keep all its files together.

Neither file is signed, so Windows may say that it protected your PC. Click "More info", then "Run anyway".

### What is different on Windows

- Popups are Windows' own notifications. They show plain text and up to five buttons, and stay in the notification centre.
- When the first urgent message comes, Windows asks once whether Ntfly may send important notifications.
- "Send with Ntfly" is in Explorer's menu for files, under "Show more options" in Windows 11. Turn it on under Settings, "General".

### Update and remove

To update, run the newer installer. It stops Ntfly by itself, and keeps your settings and history. For the zip, choose "Quit" in the tray icon's menu first, then replace the folder.

To remove Ntfly, uninstall it under "Installed apps" in Windows' settings. Your settings, history and logins stay. [Where Ntfly keeps its files](#where-ntfly-keeps-its-files) says how to remove those too.

If you used the zip, turn off "Start when you log in" and "Send with Ntfly" in Ntfly's settings before you delete the folder.

### Build it on Windows

Install these, put Qt's `bin` folder into `PATH`, and run `packaging\windows\build.ps1`:

- [Rust](https://rustup.rs), which offers to install Microsoft's C++ build tools as well
- [Qt](https://www.qt.io/download-qt-installer-oss) 6.8 or newer for MSVC 2022, with Qt Multimedia and Qt Image Formats
- [Inno Setup 6](https://jrsoftware.org/isinfo.php)

The installer and the zip are then in `target\windows`.

## Linux

Get the code first:

```sh
git clone https://github.com/zuusuuz/ntfly.git
cd ntfly
```

### Arch Linux and relatives

```sh
cd packaging/arch
makepkg -si
```

This installs what Ntfly needs and builds a package. Optional extras:

| Package | For |
| --- | --- |
| `qt6-multimedia` | videos and sounds in messages |
| `xdg-desktop-portal` | your desktop's own file dialogs |
| `wl-clipboard` | copying login codes from popups, outside Plasma |

- **Update:** quit Ntfly from the tray, run `git pull`, then `makepkg -si` in the same folder again.
- **Remove:** `sudo pacman -R ntfly`

### Debian and Ubuntu

Install the packages for Debian and Ubuntu from [Build from source](#build-from-source), and Rust from [rustup.rs](https://rustup.rs). Then, in the `ntfly` folder:

```sh
cargo install cargo-deb
cargo deb -p ntfly
sudo apt install ./target/debian/ntfly_*.deb
```

- **Update:** quit Ntfly from the tray, delete the old file in `target/debian`, run `git pull`, then the last two commands again.
- **Remove:** `sudo apt remove ntfly`

Build the package on the version of the distribution that you use, or an older one. It needs at least the Qt and C library it was built with.

### Fedora and openSUSE

Not tried yet. Install the packages for Fedora from [Build from source](#build-from-source), then:

```sh
cargo install cargo-generate-rpm
cargo build --release
cargo generate-rpm -p crates/ntfly
sudo dnf install ./target/generate-rpm/ntfly-*.rpm
```

The names of the packages it depends on are Fedora's. openSUSE names some of them differently.

### Flatpak

Not tried yet. You need Flatpak with [Flathub](https://flathub.org/setup) and `org.flatpak.Builder`. In the `ntfly` folder:

```sh
flatpak install flathub org.flatpak.Builder
flatpak install flathub org.kde.Sdk//6.11 org.kde.Platform//6.11 org.freedesktop.Sdk.Extension.rust-stable//25.08
flatpak run org.flatpak.Builder --user --install --force-clean build-flatpak packaging/flatpak/io.github.zuusuuz.Ntfly.yml
```

"Send with Ntfly" in the file manager is not available in the Flatpak.

## Build from source

You need Rust 1.89 or newer, a C++ compiler, and Qt 6.4 or newer with Qt Quick:

| Distribution | Packages |
| --- | --- |
| Arch | `base-devel rust qt6-base qt6-declarative qt6-svg qt6-imageformats qt6-multimedia noto-fonts-emoji` |
| Debian, Ubuntu | `build-essential qt6-base-dev qt6-declarative-dev qt6-svg-dev qml6-module-qtquick qml6-module-qtquick-window qml6-module-qtquick-layouts qml6-module-qtquick-templates qml6-module-qtquick-dialogs qml6-module-qtquick-controls qml6-module-qtqml-workerscript qml6-module-qtmultimedia qt6-image-formats-plugins fonts-noto-color-emoji` |
| Fedora (not tried) | `gcc-c++ qt6-qtbase-devel qt6-qtdeclarative-devel qt6-qtsvg qt6-qtimageformats qt6-qtmultimedia google-noto-color-emoji-fonts` |

The image formats are for WebP, and the multimedia package is for videos and sounds. Without them, only those are missing. If your distribution's Rust is too old, take it from [rustup.rs](https://rustup.rs).

```sh
cargo build --release
./target/release/ntfly
```

The window starts the background service `ntflyd`, so keep both programs in the same folder.

To add Ntfly to the menu, with its icon:

```sh
sudo packaging/install.sh / /usr/local
```

To remove that again:

```sh
cd /usr/local
sudo rm bin/ntfly bin/ntflyd
sudo rm share/applications/io.github.zuusuuz.Ntfly.desktop share/metainfo/io.github.zuusuuz.Ntfly.metainfo.xml
sudo rm share/icons/hicolor/scalable/apps/io.github.zuusuuz.Ntfly.svg share/icons/hicolor/symbolic/apps/io.github.zuusuuz.Ntfly-symbolic.svg
sudo rm share/krunner/dbusplugins/ntfly.desktop share/licenses/ntfly/icons.txt
```

## The service without the window

The background service works alone, for example on a computer without Qt:

```sh
cargo build --release -p ntflyd
mkdir -p ~/.config/ntfly
cp config.example.toml ~/.config/ntfly/config.toml
```

Edit `config.toml`; the comments in it explain every setting. Then check it and start the service:

```sh
./target/release/ntflyd check
./target/release/ntflyd
```

For a server with a login, set `auth` in the file and store the password or token in your keyring with `ntflyd login https://ntfy.example.com`.

If you use the window later, changing something there rewrites `config.toml`, without any comments you put in it.

## Where Ntfly keeps its files

| | Linux | Windows |
| --- | --- | --- |
| Settings | `~/.config/ntfly` | `%APPDATA%\ntfly` |
| History and files | `~/.local/share/ntfly` | `%LOCALAPPDATA%\ntfly` |
| Logins | the keyring (KWallet, GNOME Keyring) | Credential Manager, entries that begin with "Ntfly:" |

Removing Ntfly leaves these alone. To start afresh or remove everything, quit Ntfly from the tray, then delete both folders and the logins. The history cannot be brought back after that, except for what the ntfy server still has.

On Linux, turn off "Start when you log in" and "Send with Ntfly" in the settings before you remove Ntfly, because they add small files of their own to your home folder.

To move to another computer, use "Export and import" under Settings, "Servers and accounts". Messages and logins are not part of that file.

## Troubleshooting

**Messages come late or in bursts.** ntfy is probably behind a proxy without WebSocket support. In Nginx Proxy Manager, turn on "Websockets Support" on the proxy host.

**There is no tray icon in GNOME.** GNOME shows none by itself. Install the extension [AppIndicator and KStatusNotifierItem Support](https://extensions.gnome.org/extension/615/appindicator-support/). Without the icon, Ntfly still shows popups.

**The window does not open on Linux.** Start `ntfly` in a terminal. "A Qt Quick module may be missing" means that one of the packages in [Build from source](#build-from-source) is not installed.

**A login cannot be saved on Linux.** Ntfly needs a running keyring, such as KWallet or GNOME Keyring.

**An update changed nothing.** The old background service may still be running. Choose "Quit" in the tray icon's menu, then open Ntfly again.

**Videos do not play, or WebP pictures are missing.** Install the multimedia or image formats package of your distribution, from the table in [Build from source](#build-from-source).
