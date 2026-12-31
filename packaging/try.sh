#!/bin/bash
# Tries an installed package, on a screen and with settings of its own:
#   NTFY=<the ntfy server program> packaging/try.sh <command that starts Ntfly>
# For a Flatpak, set FLATPAK_USER_DIR to the folder where it is installed, unless that is the system's.
# Needs Xvfb, dbus-run-session, dbus-send and curl. With SHOT=<file.png> and ImageMagick, it takes a picture.
set -euo pipefail
if [ -z "${NTFLY_TRY:-}" ]; then
    NTFLY_TRY=$(mktemp -d)
    export NTFLY_TRY
    trap 'rm -rf "$NTFLY_TRY"' EXIT
    timeout 150 dbus-run-session -- "$0" "$@"
    exit
fi

export HOME=$NTFLY_TRY/home XDG_RUNTIME_DIR=$NTFLY_TRY/run DISPLAY=:97 QT_QPA_PLATFORM=xcb LIBGL_ALWAYS_SOFTWARE=1
unset XDG_CONFIG_HOME XDG_DATA_HOME WAYLAND_DISPLAY
id=io.github.zuusuuz.Ntfly
settings=$HOME/.config
[ "$1" != flatpak ] || settings=$HOME/.var/app/$id/config
mkdir -p "$settings/ntfly" "$XDG_RUNTIME_DIR"
chmod 700 "$XDG_RUNTIME_DIR"
url=http://127.0.0.1:2599
printf '[[server]]\nurl = "%s"\n[[server.topic]]\nname = "home"\n' $url >"$settings/ntfly/config.toml"
"$NTFY" serve --listen-http 127.0.0.1:2599 --base-url $url --cache-file "$NTFLY_TRY/cache.db" \
    --attachment-cache-dir "$NTFLY_TRY/files" >"$NTFLY_TRY/ntfy.log" 2>&1 &
Xvfb :97 -screen 0 1200x800x24 >/dev/null 2>&1 &
trap 'kill $(jobs -p) 2>/dev/null || true' EXIT

owner() { dbus-send --session --print-reply --dest=org.freedesktop.DBus / org.freedesktop.DBus.NameHasOwner "string:$1" 2>/dev/null | grep -q true; }
call() { dbus-send --session --print-reply --dest=$id /io/github/zuusuuz/Ntfly ${id}1.Call "string:$1"; }
is() { # <what> <command>
    local what=$1
    shift
    for _ in $(seq 60); do
        if "$@"; then
            echo "ok: $what"
            return
        fi
        sleep 0.25
    done
    echo "FAILED: $what" >&2
    cat "$NTFLY_TRY/errors" >&2
    ps -eo pid,ppid,stat,etimes,args >&2
    window=$(pgrep -nx ntfly) && command -v gdb >/dev/null && gdb -p "$window" -batch -ex 'thread apply all bt 16' 2>/dev/null | grep -v '^\[New' >&2
    exit 1
}
gone() { ! owner "$1"; }
has() { call '{"do":"messages","limit":9}' 2>/dev/null | grep -q "$1"; }

is 'the ntfy server answers' curl -fs -o /dev/null $url/v1/health
"$@" --version
"$@" "$url" home 2>"$NTFLY_TRY/errors" &
is 'the window opens' owner $id.Window
is 'it starts the service' owner $id
curl -fs -o /dev/null -H 'Title: Dinner' -H 'Markdown: yes' -d 'It is **ready** 🍝' $url/home
is 'a message arrives' has Dinner
curl -fs -o /dev/null -T "$(dirname "$0")/../data/windows/ntfly.png" -H 'Filename: cat.png' $url/home
is 'a picture arrives' has cat.png
"$@" --to home --title Terminal --message Sent
is 'sending from a terminal works' has Terminal
sleep 2
[ -z "${SHOT:-}" ] || import -window root "$SHOT"
if grep -iE 'cannot|could not|not installed|error|failed' "$NTFLY_TRY/errors" | grep -vE 'app ID|portal|EGL|MESA|glx|vaapi|vdpau|pipewire|pulse' ; then
    echo 'FAILED: the window complains' >&2
    exit 1
fi

# In a Flatpak, only a desktop can do this.
[ "$1" = flatpak ] || call '{"do":"start_at_login","on":true}' >/dev/null
entry=$HOME/.config/autostart/$id.desktop
[ ! -e "$entry" ] || grep ^Exec= "$entry"
dbus-send --session --print-reply --dest=$id.Window /io/github/zuusuuz/Ntfly/Window $id.Window.Quit >/dev/null
is 'the window closes' gone $id.Window
sleep 1
curl -fs -o /dev/null -d 'Still here' $url/home
is 'the service goes on without it' has 'Still here'
memory=$(grep -hs ^Pss: /proc/$(pgrep -xn ntflyd)/smaps_rollup | awk '{print $2}')
echo "the service takes ${memory:-?} kB"
"$@" 2>>"$NTFLY_TRY/errors" &
is 'the window opens again' owner $id.Window
dbus-send --session --print-reply --dest=$id.Window /io/github/zuusuuz/Ntfly/Window $id.Window.Quit >/dev/null
is 'and closes' gone $id.Window
if [ -e "$entry" ]; then
    pkill -x ntflyd
    is 'the service ends' gone $id
    sh -c "exec $(sed -n 's/^Exec=//p' "$entry")" &
    is 'what starts at login works' owner $id
fi
pkill -x ntflyd
is 'the service ends' gone $id
