#!/bin/sh
# Tries the packages in the folder "packages" on a fresh container: packaging/try-all.sh <deb, rpm or none>
# The first part is only what the test needs, and what any desktop has.
set -eu
cd "$(dirname "$0")/.."
. /etc/os-release
echo "=== $PRETTY_NAME"
# Installs something. The servers of the distributions fail now and then, so it tries three times.
quietly() {
    for wait in 20 60 0; do
        "$@" >/tmp/log 2>&1 && return
        echo "Failed: $*"
        head -15 /tmp/log
        echo ...
        tail -30 /tmp/log
        sleep $wait
    done
    exit 1
}
case "$ID" in
debian | ubuntu)
    export DEBIAN_FRONTEND=noninteractive
    quietly apt-get update
    quietly apt-get install -y dbus xvfb curl procps libegl1 libgl1 libgl1-mesa-dri libfontconfig1 libxkbcommon0 \
        libx11-xcb1 fonts-noto-color-emoji xdg-utils fuse3 gdb
    ;;
fedora)
    quietly dnf install -y dbus-daemon dbus-tools xorg-x11-server-Xvfb curl procps-ng gawk findutils mesa-libEGL mesa-libGL \
        mesa-dri-drivers fontconfig google-noto-color-emoji-fonts xdg-utils fuse3 gdb
    ;;
opensuse*)
    quietly zypper -n install dbus-1 dbus-1-daemon dbus-1-tools xorg-x11-server-Xvfb curl procps gawk findutils tar gzip which \
        Mesa-libEGL1 Mesa-libGL1 Mesa-dri fontconfig google-noto-coloremoji-fonts xdg-utils fuse3 gdb
    ;;
arch)
    quietly pacman -Syu --noconfirm dbus xorg-server-xvfb curl procps-ng mesa fontconfig noto-fonts-emoji xdg-utils fuse3 gdb
    ;;
esac
export NTFY=$PWD/ntfy/ntfy

mkdir /tmp/w
cp packages/*.AppImage packages/*.tar.gz /tmp/w
chmod +x /tmp/w/*.AppImage
echo "--- AppImage"
packaging/try.sh /tmp/w/*.AppImage

echo "--- tar.gz"
tar xzf /tmp/w/*.tar.gz -C /tmp/w
/tmp/w/Ntfly-*-linux-x86_64/install.sh
packaging/try.sh "$HOME/.local/bin/ntfly"
"$HOME/.local/lib/ntfly/uninstall.sh"
left=$(find "$HOME/.local" ! -type d)
[ -z "$left" ] || { echo "Left behind: $left"; exit 1; }

case "$1" in
deb) echo "--- deb"; quietly apt-get install -y ./packages/*.deb ;;
rpm)
    echo "--- rpm"
    if [ "$ID" = fedora ]; then
        quietly dnf install -y ./packages/*.rpm
    else
        quietly zypper -n install --allow-unsigned-rpm ./packages/*.rpm
    fi
    ;;
none) exit ;;
esac
packaging/try.sh /usr/bin/ntfly
