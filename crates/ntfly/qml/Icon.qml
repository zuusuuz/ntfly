import QtQuick
import io.github.zuusuuz.ntfly
import QtQuick.Window

/// A line icon from an SVG path, in any colour and sharp on any screen.
Image {
    property string path
    /// More than a single path, as the inside of an SVG file.
    property string svg
    property bool filled: false
    property color color
    property real stroke: 1.8
    property int size: 18
    /// The size that the path was drawn for.
    property int box: 18
    readonly property string inside: svg !== "" ? svg.replace(/currentColor/g, String(color)) : path !== "" ? `<path d="${path}"/>` : ""

    width: size
    height: size
    sourceSize: Qt.size(size * Screen.devicePixelRatio, size * Screen.devicePixelRatio)
    // Qt complains about a drawing with nothing in it.
    source: inside === "" ? "" : "data:image/svg+xml;utf8," + encodeURIComponent(
        `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${box} ${box}" `
        + (filled ? `fill="${color}">` : `fill="none" stroke="${color}" stroke-width="${stroke}" stroke-linecap="round" stroke-linejoin="round">`)
        + `${inside}</svg>`)
}
