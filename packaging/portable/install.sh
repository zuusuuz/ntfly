#!/bin/sh
# Installs Ntfly from this folder:
#   ./install.sh                    for you alone, in ~/.local
#   sudo ./install.sh /usr/local    for everybody
# To remove it: uninstall.sh beside it, or in the folder lib/ntfly of the place where you installed it.
set -eu
cd "$(dirname "$(readlink -f "$0")")"
to=${1:-$HOME/.local}
case "$to" in /*) ;; *) echo "The folder must begin with a slash: $to" >&2; exit 1 ;; esac
case "$to" in *[!A-Za-z0-9/._-]*) echo "The folder has letters that menus cannot deal with: $to" >&2; exit 1 ;; esac
if [ "$(readlink -f "$to/lib/ntfly" 2>/dev/null)" = "$PWD" ]; then
    echo "This is the installed copy already." >&2
    exit 1
fi
id=io.github.zuusuuz.Ntfly

[ ! -e "$to/lib/ntfly/uninstall.sh" ] || "$to/lib/ntfly/uninstall.sh" >/dev/null
mkdir -p "$to/lib/ntfly" "$to/bin"
cp -R usr install.sh uninstall.sh "$to/lib/ntfly/"
for program in ntfly ntflyd; do
    ln -sf "../lib/ntfly/usr/bin/$program" "$to/bin/$program"
done
(cd usr/share && find applications icons krunner metainfo -type f) | while read -r file; do
    install -Dm644 "usr/share/$file" "$to/share/$file"
done
# The menu does not look into every bin folder.
sed "s|^Exec=ntfly|Exec=$to/bin/ntfly|" "usr/share/applications/$id.desktop" >"$to/share/applications/$id.desktop"

echo "Installed. Ntfly is in the menu, and here: $to/bin/ntfly"
echo "To remove it: $to/lib/ntfly/uninstall.sh"
