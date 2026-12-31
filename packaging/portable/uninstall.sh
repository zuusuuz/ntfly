#!/bin/sh
# Removes the Ntfly that this file is part of. Your settings and messages stay.
set -eu
here=$(dirname "$(readlink -f "$0")")
to=${here%/lib/ntfly}
if [ "$to" = "$here" ]; then
    echo "Run the copy that was installed, such as ~/.local/lib/ntfly/uninstall.sh" >&2
    exit 1
fi
(cd "$here/usr/share" && find applications icons krunner metainfo -type f) | while read -r file; do
    rm -f "$to/share/$file"
done
rm -f "$to/bin/ntfly" "$to/bin/ntflyd"
rm -rf "$here"
echo "Ntfly is removed. Your settings and messages are still in ~/.config/ntfly and ~/.local/share/ntfly."
