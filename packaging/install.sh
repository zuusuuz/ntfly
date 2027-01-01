#!/bin/sh
# Copies a finished release build into place: packaging/install.sh <root folder> <prefix>
# Packages use it. By hand: sudo packaging/install.sh / /usr/local
set -eu
cd "$(dirname "$0")/.."
to="${1%/}$2"
id=io.github.zuusuuz.Ntfly
for program in ntfly ntflyd; do
    install -Dm755 "${CARGO_TARGET_DIR:-target}/release/$program" "$to/bin/$program"
done
install -Dm644 "data/$id.desktop" "$to/share/applications/$id.desktop"
install -Dm644 "data/$id.metainfo.xml" "$to/share/metainfo/$id.metainfo.xml"
install -Dm644 "data/$id.svg" "$to/share/icons/hicolor/scalable/apps/$id.svg"
install -Dm644 "data/$id-symbolic.svg" "$to/share/icons/hicolor/symbolic/apps/$id-symbolic.svg"
install -Dm644 "data/$id-offline-symbolic.svg" "$to/share/icons/hicolor/symbolic/apps/$id-offline-symbolic.svg"
# Lets KRunner find messages.
install -Dm644 "data/ntfly-krunner.desktop" "$to/share/krunner/dbusplugins/ntfly.desktop"
install -Dm644 LICENSE "$to/share/licenses/ntfly/LICENSE"
install -Dm644 "data/icons-licence.txt" "$to/share/licenses/ntfly/icons.txt"
install -Dm644 "data/third-party-licences.txt" "$to/share/licenses/ntfly/third-party.txt"
