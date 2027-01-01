#!/bin/bash
# Builds what runs on most distributions because it brings its own Qt, into target/portable:
# Ntfly-<version>-x86_64.AppImage, and Ntfly-<version>-linux-x86_64.tar.gz with an install script.
#
# Needs Rust, a C++ compiler, curl, and a Qt made by the Qt project (6.8 or newer, with Qt Multimedia and Qt
# Image Formats) whose bin folder is in PATH. Build on an old distribution: the result needs a C library at
# least as new as the one here.
set -euo pipefail
cd "$(dirname "$0")/../.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
out=$PWD/target/portable
tools=$out/tools
app=$out/AppDir
export APPIMAGE_EXTRACT_AND_RUN=1
export QMAKE=${QMAKE:-$(command -v qmake6 || command -v qmake)}
qt() { "$QMAKE" -query "$1" 2>/dev/null; }

mkdir -p "$tools"
get() { # <name> <address> <checksum>
    [ -e "$tools/$1" ] || curl -fsSL --retry 3 -o "$tools/$1" "https://github.com/$2"
    echo "$3  $tools/$1" | sha256sum -c --quiet
    chmod +x "$tools/$1"
}
get linuxdeploy linuxdeploy/linuxdeploy/releases/download/1-alpha-20251107-1/linuxdeploy-x86_64.AppImage \
    c20cd71e3a4e3b80c3483cef793cda3f4e990aca14014d23c544ca3ce1270b4d
get linuxdeploy-plugin-qt linuxdeploy/linuxdeploy-plugin-qt/releases/download/1-alpha-20250213-1/linuxdeploy-plugin-qt-x86_64.AppImage \
    15106be885c1c48a021198e7e1e9a48ce9d02a86dd0a1848f00bdbf3c1c92724
get appimagetool AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage \
    ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
get runtime AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 \
    2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d

cargo build --release --locked

rm -rf "$app"
packaging/install.sh "$app" /usr
# What the scan of the QML files does not find: Wayland, and the parts that Qt chooses by itself when it runs.
plugins=$(qt QT_INSTALL_PLUGINS)
wayland=$(cd "$plugins/platforms" && ls libqwayland*.so | paste -sd ';')
export EXTRA_PLATFORM_PLUGINS=$wayland EXTRA_QT_MODULES='svg;waylandcompositor'
export QML_SOURCES_PATHS=$PWD/crates/ntfly/qml
export LD_LIBRARY_PATH=$(qt QT_INSTALL_LIBS)
export PATH=$tools:$PATH
"$tools/linuxdeploy" --appdir "$app" --plugin qt
rm -rf "$app/AppRun" "$app/AppRun.wrapped" "$app/apprun-hooks"
install -m755 packaging/portable/AppRun "$app/AppRun"

# Parts of Qt that the window does not use: it draws its own controls, and its texts are English.
rm -rf "$app/usr/translations" "$app"/usr/qml/QtQuick/{NativeStyle,Particles,LocalStorage,VectorImage,tooling}
for style in Material Imagine Universal FluentWinUI3 designer; do
    rm -rf "$app/usr/qml/QtQuick/Controls/$style" "$app/usr/lib/libQt6QuickControls2$style"*
done
rm -f "$app"/usr/lib/libQt6{QuickParticles,QmlLocalStorage,Sql,QuickVectorImage,QuickVectorImageGenerator}.so*

# Formats of pictures that no message shows. Less code to read what others send.
rm -f "$app"/usr/plugins/imageformats/libq{tiff,tga,wbmp,mng,jp2,pdf}.so

# Linuxdeploy expects these two on every system, but some do without.
for name in libcom_err.so.2 libgpg-error.so.0; do
    cp -L "$(ldconfig -p | sed -n "s|.*$name .*=> ||p" | head -1)" "$app/usr/lib/$name"
done

# The notices of what comes along.
notices=$app/usr/share/licenses/ntfly/libraries
mkdir -p "$notices/system"
cp packaging/libraries/* "$notices"
for library in "$app"/usr/lib/*.so*; do
    name=$(basename "$library")
    [ ! -e "$LD_LIBRARY_PATH/$name" ] || continue
    owner=$(dpkg -S "*/$name" 2>/dev/null | head -1 | cut -d: -f1)
    [ -n "$owner" ] || { echo "no notice was found for $name" >&2; exit 1; }
    cp -L "/usr/share/doc/$owner/copyright" "$notices/system/$owner.txt"
done
unset LD_LIBRARY_PATH

rm -f "$out"/Ntfly-*
"$tools/appimagetool" --no-appstream --runtime-file "$tools/runtime" "$app" "$out/Ntfly-$version-x86_64.AppImage"

name=Ntfly-$version-linux-x86_64
rm -rf "${out:?}/$name"
mkdir "$out/$name"
cp -R "$app/usr" packaging/portable/install.sh packaging/portable/uninstall.sh LICENSE "$out/$name"
tar -C "$out" --owner=0 --group=0 --sort=name -czf "$out/$name.tar.gz" "$name"
rm -rf "${out:?}/$name"
ls -lh "$out"/Ntfly-*
