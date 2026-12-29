import QtQuick
import io.github.zuusuuz.ntfly
import QtQuick.Window

/// A line icon from an SVG path, in any colour and sharp on any screen.
Image {
    property string path
    property color color
    property real stroke: 1.8
    property int size: 18
    /// The size that the path was drawn for.
    property int box: 18

    width: size
    height: size
    sourceSize: Qt.size(size * Screen.devicePixelRatio, size * Screen.devicePixelRatio)
    // Qt complains about a drawing with nothing in it.
    source: path === "" ? "" : "data:image/svg+xml;utf8," + encodeURIComponent(
        `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${box} ${box}" fill="none" stroke="${color}" `
        + `stroke-width="${stroke}" stroke-linecap="round" stroke-linejoin="round"><path d="${path}"/></svg>`)
}
