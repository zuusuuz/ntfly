#!/bin/bash
# Makes Ntfly's own Flatpak source, a folder for a web server, from a finished .flatpak file:
#   packaging/flatpak/source.sh <file.flatpak> <new folder> <address of that folder on the web> <GPG key id>
# The key has to be in GNUPGHOME, without a passphrase. Flatpak then only takes what was signed with it.
set -euo pipefail
bundle=$1 out=$2 address=${3%/} key=$4
id=io.github.zuusuuz.Ntfly
mkdir -p "$out"
ostree init --mode=archive --repo="$out/repo"
flatpak build-import-bundle --no-update-summary "$out/repo" "$bundle"
flatpak build-sign "$out/repo" "$id" stable --gpg-sign="$key" --gpg-homedir="$GNUPGHOME"
flatpak build-update-repo "$out/repo" --title=Ntfly --default-branch=stable --generate-static-deltas \
    --gpg-sign="$key" --gpg-homedir="$GNUPGHOME"
public=$(gpg --export "$key" | base64 -w0)
cat >"$out/ntfly.flatpakrepo" <<END
[Flatpak Repo]
Title=Ntfly
Url=$address/repo/
Homepage=https://github.com/zuusuuz/ntfly
Comment=Ntfly, a client for ntfy
GPGKey=$public
END
cat >"$out/ntfly.flatpakref" <<END
[Flatpak Ref]
Name=$id
Branch=stable
Title=Ntfly
Url=$address/repo/
SuggestRemoteName=ntfly
Homepage=https://github.com/zuusuuz/ntfly
IsRuntime=false
RuntimeRepo=https://dl.flathub.org/repo/flathub.flatpakrepo
GPGKey=$public
END
cat >"$out/index.html" <<END
<!DOCTYPE html>
<html lang="en">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width">
<title>Ntfly for Flatpak</title>
<style>body { font: 1rem/1.6 system-ui; max-width: 40rem; margin: 4rem auto; padding: 0 1rem; color-scheme: light dark }
pre { overflow-x: auto }</style>
<h1>Ntfly for Flatpak</h1>
<p><a href="ntfly.flatpakref">Install Ntfly</a>, or in a terminal:</p>
<pre>flatpak install --user $address/ntfly.flatpakref</pre>
<p>Updates then come with those of your other apps. <a href="https://github.com/zuusuuz/ntfly">More about Ntfly</a></p>
</html>
END
