# Installing Ntfly

The short version is in the [README](README.md#install). This page has every way to install Ntfly, how to update and remove it, and what to do when something does not work.

The files are on the [releases page](https://github.com/zuusuuz/ntfly/releases). They are for 64-bit PCs (x86_64).

| System | File | Tried on |
| --- | --- | --- |
| [Windows](#windows) | `-setup.exe`, or `-portable.zip` | Windows 11, Windows Server 2025 |
| [Any Linux: Flatpak](#flatpak) | `.flatpak` | Arch, CachyOS with KDE Plasma, Ubuntu 26.04 |
| [Any Linux: AppImage](#appimage) | `.AppImage` | Debian 12 and 13, Ubuntu 22.04 to 26.04, Fedora 43 to 45, openSUSE Tumbleweed and Leap 16, Arch |
| [Debian, Ubuntu](#debian-and-ubuntu) | `.deb` | Debian 12 and 13, Ubuntu 24.04 and 26.04 |
| [Fedora, openSUSE Tumbleweed](#fedora-and-opensuse-tumbleweed) | `.rpm` | Fedora 43, 44 and 45, openSUSE Tumbleweed |
| [Any Linux: by hand](#targz) | `.tar.gz` | the same as the AppImage |
| [Arch and relatives](#arch-linux-and-relatives) | none, `makepkg` builds it | Arch, CachyOS with KDE Plasma |
| [Any Linux, from source](#build-from-source) | none | Arch, Ubuntu 24.04 |

Which one on Linux? The `.deb` and the `.rpm` are the smallest, and use the Qt of your system. On other or older versions than those in the table, take the AppImage or the Flatpak, which bring what they need.

Use one of them at a time. The Flatpak has settings and messages of its own; all others share theirs. To switch, choose "Quit" in the menu of the tray icon first, and take your servers and topics along with "Export and import" under Settings, "Servers and accounts".

**Contents:** [Windows](#windows) · [Linux](#linux) · [Build from source](#build-from-source) · [The service without the window](#the-service-without-the-window) · [Where Ntfly keeps its files](#where-ntfly-keeps-its-files) · [Troubleshooting](#troubleshooting)

## Windows

Ntfly is made for 64-bit Windows 11, and for Windows 10 from version 1809 on. Windows 10 has not been tried.

### Install

Download one of these from the [releases page](https://github.com/zuusuuz/ntfly/releases):

- The file that ends in `-setup.exe` installs Ntfly for you alone, without an administrator. It adds Ntfly to the start menu, and can start it in the background when you sign in.
- The one that ends in `-portable.zip` runs from any folder. Unpack it and start `ntfly.exe`. Keep all its files together.

Neither file is signed, so Windows may say that it protected your PC. Click "More info", then "Run anyway".

### What is different on Windows

- Popups are Windows' own notifications. They show plain text and up to five buttons, and stay in the notification centre.
- Popups that stay on screen, such as those of urgent messages, count as reminders for Windows. Whether reminders show while "Do not disturb" is on is up to Windows' settings: "System", "Notifications", "Set priority notifications".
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

Run the commands in the folder with the file that you downloaded, such as `~/Downloads`. The `*` in them stands for the version, so delete older downloads of Ntfly from that folder first. For the ones that begin with `git clone`, any folder will do.

### Flatpak

You need Flatpak with [Flathub](https://flathub.org/setup), from where Qt comes.

```sh
flatpak install --user https://zuusuuz.github.io/ntfly/ntfly.flatpakref
```

This adds Ntfly's own Flatpak source, so updates come through Discover, GNOME Software or `flatpak update`. If you installed the `.flatpak` file before, remove that one first, as described under "Remove" below. Your settings and messages stay.

You can also install the file from the release, but then you have to update by hand:

```sh
cd ~/Downloads
flatpak install --user ./Ntfly-*-x86_64.flatpak
```

Ntfly is in the menu then. If Flatpak does not find a runtime, add Flathub for your user and try again:

```sh
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
```

What is different in the Flatpak:

- "Send with Ntfly" in the file manager is not available.
- Your desktop may ask once whether Ntfly may start when you log in.
- Copying login codes from popups works in Plasma only.
- The command is `flatpak run io.github.zuusuuz.Ntfly` instead of `ntfly`. Files that you send with `--send` have to be in a folder that the Flatpak may read, and by itself it may read none.
- It does not run with the Flatpak of Ubuntu 24.04 or Debian 12, whose `xdg-dbus-proxy` is older than 0.1.6. Take the `.deb` there.

- **Update:** Discover, GNOME Software or `flatpak update` do it. If you installed the file, install the newer one in the same way. Quit Ntfly from the tray and open it again for the new version to run.
- **Remove:** `flatpak uninstall --user io.github.zuusuuz.Ntfly`, and add `--delete-data` to remove its settings and messages too.

### AppImage

One file that runs without installing anything:

```sh
cd ~/Downloads
chmod +x Ntfly-*-x86_64.AppImage
./Ntfly-*-x86_64.AppImage
```

Keep it in a folder where it can stay, such as `~/Applications`. To have Ntfly in the menu with its icon, and in KRunner:

```sh
./Ntfly-*-x86_64.AppImage --add-to-menu
```

- **Update:** quit Ntfly from the tray, replace the file, and start it once. If its name changed, use `--add-to-menu` again.
- **Remove:** turn off "Start when you log in" and "Send with Ntfly" in the settings, quit Ntfly, start the file with `--remove-from-menu`, and delete it.

If it says that it cannot mount something, your system lacks FUSE. Install the package `fuse3`, or take the tar.gz, which has the same files.

### Debian and Ubuntu

```sh
cd ~/Downloads
sudo apt install ./ntfly_*_amd64.deb
```

- **Update:** quit Ntfly from the tray, then install the newer file in the same way.
- **Remove:** `sudo apt remove ntfly`

### Fedora and openSUSE Tumbleweed

```sh
cd ~/Downloads
sudo dnf install ./ntfly-*.x86_64.rpm                             # Fedora
sudo zypper install --allow-unsigned-rpm ./ntfly-*.x86_64.rpm     # openSUSE
```

- **Update:** quit Ntfly from the tray, then install the newer file in the same way.
- **Remove:** `sudo dnf remove ntfly`, or `sudo zypper remove ntfly`

openSUSE Leap 16 has an older Qt. Take the AppImage, the tar.gz or the Flatpak there.

### tar.gz

The same files as in the AppImage, with a script that puts them in place:

```sh
cd ~/Downloads
tar xf Ntfly-*-linux-x86_64.tar.gz
./Ntfly-*-linux-x86_64/install.sh
```

This installs Ntfly for you alone, in `~/.local`. For everybody on the computer, use `sudo ./Ntfly-*-linux-x86_64/install.sh /usr/local`. You can delete the unpacked folder afterwards.

- **Update:** quit Ntfly from the tray, then do the same with the newer file.
- **Remove:** `~/.local/lib/ntfly/uninstall.sh`, or `sudo /usr/local/lib/ntfly/uninstall.sh`

### Arch Linux and relatives

```sh
git clone https://github.com/zuusuuz/ntfly.git
cd ntfly/packaging/arch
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

## Build from source

You need Rust 1.89 or newer, a C++ compiler, and Qt 6.4 or newer with Qt Quick:

| Distribution | Packages |
| --- | --- |
| Arch | `base-devel rust qt6-base qt6-declarative qt6-svg qt6-imageformats qt6-multimedia noto-fonts-emoji` |
| Debian, Ubuntu | `build-essential qt6-base-dev qt6-declarative-dev qt6-svg-dev qml6-module-qtquick qml6-module-qtquick-window qml6-module-qtquick-layouts qml6-module-qtquick-templates qml6-module-qtquick-dialogs qml6-module-qtquick-controls qml6-module-qtqml-workerscript qml6-module-qtmultimedia qt6-image-formats-plugins fonts-noto-color-emoji` |
| Fedora (not tried) | `gcc-c++ lld qt6-qtbase-devel qt6-qtdeclarative-devel qt6-qtsvg qt6-qtimageformats qt6-qtmultimedia google-noto-color-emoji-fonts` |

The image formats are for WebP, and the multimedia package is for videos and sounds. Without them, only those are missing. If your distribution's Rust is too old, take it from [rustup.rs](https://rustup.rs).

```sh
git clone https://github.com/zuusuuz/ntfly.git
cd ntfly
cargo build --release
./target/release/ntfly
```

The window starts the background service `ntflyd`, so keep both programs in the same folder.

To add Ntfly to the menu, with its icon, in the same folder:

```sh
sudo packaging/install.sh / /usr/local
```

To remove that again:

```sh
cd /usr/local
sudo rm bin/ntfly bin/ntflyd
sudo rm share/applications/io.github.zuusuuz.Ntfly.desktop share/metainfo/io.github.zuusuuz.Ntfly.metainfo.xml
sudo rm share/icons/hicolor/scalable/apps/io.github.zuusuuz.Ntfly.svg share/icons/hicolor/symbolic/apps/io.github.zuusuuz.Ntfly-symbolic.svg share/icons/hicolor/symbolic/apps/io.github.zuusuuz.Ntfly-offline-symbolic.svg
sudo rm -r share/krunner/dbusplugins/ntfly.desktop share/licenses/ntfly
```

### Build the packages

In the `ntfly` folder. The packages are for your distribution and newer ones.

```sh
# .deb, in target/debian
cargo install cargo-deb
cargo deb -p ntfly

# .rpm, in target/generate-rpm. The package rpm-build has to be installed: it finds what Ntfly needs.
# An .rpm made this way only fits your version of Qt. The one to download fits later versions too.
cargo install cargo-generate-rpm
cargo build --release
cargo generate-rpm -p crates/ntfly

# Flatpak: installs it, and downloads about 2 GB of tools
flatpak install --user flathub org.flatpak.Builder org.kde.Sdk//6.11 org.kde.Platform//6.11 org.freedesktop.Sdk.Extension.rust-stable//25.08
flatpak run org.flatpak.Builder --user --install --force-clean build-flatpak packaging/flatpak/io.github.zuusuuz.Ntfly.yml
```

`packaging/portable/build.sh` makes the AppImage and the tar.gz. The comment at its top says what it needs.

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
| Both, for the Flatpak | `~/.var/app/io.github.zuusuuz.Ntfly` | |
| Logins | the keyring (KWallet, GNOME Keyring) | Credential Manager, entries that begin with "Ntfly:" |

Removing Ntfly leaves these alone. To start afresh or remove everything, quit Ntfly from the tray, then delete both folders and the logins. The history cannot be brought back after that, except for what the ntfy server still has.

On Linux, turn off "Start when you log in" and "Send with Ntfly" in the settings before you remove Ntfly, because they add small files of their own to your home folder.

To move to another computer, use "Export and import" under Settings, "Servers and accounts". Turn on "Include message history" to take your messages along, and the tick below it for their pictures, videos and sounds. Logins are not part of that file.

## Troubleshooting

**Something does not work, and nothing here fits.** Turn on "Write a log file" under Settings, "About", let the problem happen again, and choose "Open log". The log says, for example, why a message showed no popup. It has no message texts, logins, server addresses or topic names in it, and is never larger than 5 MB. It is off until you turn it on. Have a look at it before you share it, all the same.

**Messages come late or in bursts.** ntfy is probably behind a proxy without WebSocket support. In Nginx Proxy Manager, turn on "Websockets Support" on the proxy host.

**There is no tray icon in GNOME.** GNOME shows none by itself. Install the extension [AppIndicator and KStatusNotifierItem Support](https://extensions.gnome.org/extension/615/appindicator-support/). Without the icon, Ntfly still shows popups.

**The window does not open on Linux.** Start `ntfly` in a terminal. "A Qt Quick module may be missing" means that one of the packages in [Build from source](#build-from-source) is not installed.

**A login cannot be saved on Linux.** Ntfly needs a running keyring, such as KWallet or GNOME Keyring.

**"Another copy of Ntfly runs instead."** The Flatpak and an installed Ntfly run beside each other, but only one can be the background service. Choose "Quit" in the menu of the tray icon, then open the one you want. Remove the other, or turn off its "Start when you log in".

**An update changed nothing.** The old background service may still be running. Settings, "About" shows its version, and a button to restart it if it is not the version of the window. Or choose "Quit" in the tray icon's menu, then open Ntfly again.

**Videos do not play, or WebP pictures are missing.** Install the multimedia or image formats package of your distribution, from the table in [Build from source](#build-from-source).
