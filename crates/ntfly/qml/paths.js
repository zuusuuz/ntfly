.pragma library

// Files are known to the service by their path and to Qt by their address. On Windows a path looks like
// C:\Users\me\a.png or \\server\share\a.png, and its address like file:///C:/Users/me/a.png.

function isAbsolute(path) {
    return /^([A-Za-z]:)?[\\/]/.test(path)
}

/// Whether the path is one of Windows, where a backslash cannot be part of a name.
function isOfWindows(path) {
    return /^([A-Za-z]:|\\\\)/.test(path)
}

function address(path) {
    if (!isOfWindows(path)) return "file://" + path.split("/").map(encodeURIComponent).join("/")
    const parts = path.replace(/\\/g, "/").split("/")
    const encoded = parts.map((part, i) => i === 0 ? part : encodeURIComponent(part)).join("/")
    return path.startsWith("\\\\") ? "file:" + encoded : "file:///" + encoded
}

/// The path of an address. A path stays as it is.
function path(address) {
    if (!address.startsWith("file:")) return address
    const path = decodeURIComponent(address.replace(/^file:\/\//, ""))
    if (/^\/[A-Za-z]:/.test(path)) return path.slice(1)
    return path.startsWith("/") ? path : "//" + path
}

function name(path) {
    return path.split(isOfWindows(path) ? /[\\/]/ : "/").pop()
}

function folder(path) {
    return path.slice(0, path.length - name(path).length)
}
