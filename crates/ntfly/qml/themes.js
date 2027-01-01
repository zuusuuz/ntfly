.pragma library

// Every theme in one table. Each row of colours is, in this order:
// page, sidebar, header, message, field, button, line, text, quiet text, accent, selected, urgent
const KEYS = ["bg", "side", "head", "card", "field", "chip", "line", "text", "muted", "accent", "soft", "hot"]

// r, rc, rb: corners of controls, message cards and the reply bar. gap: space between messages.
// outline: lines around controls. cardLine: lines around cards. mark: a bar beside the open topic.
// ring: a line around it. join: messages form one block. flat: no line under the header.
// layer: messages lie on a sheet with a round corner. sideLine: false for no line beside the sidebar.
// around: the sidebar continues the header's colour, which is the title bar's, without lines around the messages.
// inner: the corner of the messages between the header and the sidebar is as round as a card.
// bar: height of the header, in themes where it is the title bar as well, as in GNOME. Its title is in the middle.
// under: a stronger line below text fields. bare: header buttons without a surface.
// raised: a shadow under cards. icons: topic icons. switches: their style. row: height of a topic.
// title: size and weight of the heading. on: text on the accent. stroke: the line around cards, where it is
// another one than between things on them. fonts: the first one that is installed. None is the desktop's own.
const THEMES = {
    original: { name: "Original", fonts: ["Inter"], r: 8, rc: 12, rb: 14, gap: 12, cardLine: true, tint: true, around: true, inner: true, icons: "plain",
        row: 40, title: [20, 600],
        dark: "#1a1d22 #111316 #111316 #23272d #1a1d22 #2b2f37 #32363e #eceef1 #a3aab5 #56c8a7 #1d352f #ff9a80",
        light: "#ffffff #eef0f3 #eef0f3 #f6f7f9 #ffffff #e8ebef #d9dde3 #1b1e23 #59616c #0c7458 #dff1eb #b3361a" },
    // Colours from Breeze's own colour schemes, with the title bar's for the sidebar too.
    breeze: { name: "Breeze", fonts: [], r: 5, rc: 5, rb: 6, gap: 8, outline: true, cardLine: true, tint: true,
        ring: true, around: true, bare: true, icons: "plain", switches: "breeze", row: 34, title: [18, 400],
        dark: "#141618 #292c30 #292c30 #202326 #141618 #292c30 #4b4f54 #fcfcfc #a1a9b1 #3daee9 #22485c #ed6b76",
        light: "#ffffff #dee0e2 #dee0e2 #f7f7f8 #ffffff #fcfcfc #c3c7ca #232629 #707d8a #3daee9 #c3e3f4 #c22f3f" },
    // From libadwaita's variables: window, sidebar and card colours, and buttons of 10% of the text colour.
    adwaita: { name: "libadwaita", fonts: ["Adwaita Sans", "Cantarell", "Inter"], r: 9, rc: 12, rb: 15, gap: 12,
        bar: 50, inner: true, flat: true, raised: "light", on: "#ffffff", sideLine: false, bare: true, icons: "plain", switches: "adwaita",
        row: 36, title: [16, 700], fieldLine: false,
        dark: "#222226 #2e2e32 #2e2e32 #343437 #48484b #48484b #4a4a4d #ffffff #b5b5b8 #3584e4 #434347 #ff938c",
        light: "#fafafb #ebebed #ebebed #ffffff #ebebec #ebebec #dcdcde #333338 #64646a #3584e4 #d8d8db #c30000" },
    // From WinUI: the header and the sidebar show Mica's base colour, and the content is a layer above it.
    windows: { name: "Windows 11", fonts: ["Segoe UI Variable Text", "Segoe UI", "Selawik", "Noto Sans"], r: 4, rc: 8, rb: 8,
        gap: 4, outline: true, cardLine: true, mark: true, flat: true, layer: true, sideLine: false, under: true,
        bare: true, icons: "plain", switches: "windows", row: 38, title: [22, 600],
        stroke: { dark: "#1e1e1e", light: "#e5e5e5" },
        dark: "#272727 #202020 #202020 #323232 #3d3d3d #3d3d3d #474747 #ffffff #cfcfcf #4cc2ff #2d2d2d #ff99a4",
        light: "#f9f9f9 #f3f3f3 #f3f3f3 #ffffff #fdfdfd #fbfbfb #e0e0e0 #1a1a1a #5d5d5d #0067c0 #eaeaea #c42b1c" },
    darkly: { name: "Darkly", fonts: ["Poppins"], r: 11, rc: 18, rb: 22, gap: 4, join: true, around: true, inner: true, icons: "tile",
        row: 40, title: [20, 600],
        dark: "#3b4252 #2e3440 #2e3440 #454e60 #3b4252 #535d71 #5a6479 #eceff4 #b9c1ce #88c0d0 #434c5e #f2ab96",
        light: "#f6f8fa #e3e8ef #e3e8ef #ffffff #f6f8fa #eaeef4 #ccd3de #2b303b #535d6f #2b6a82 #cdd7e5 #ad381f" },
    material: { name: "ntfy Material", fonts: ["Roboto"], r: 4, rc: 4, rb: 4, gap: 16, icons: "plain",
        raised: "both", caps: true, glassHeader: true, headEnd: { dark: "#203631", light: "#56bda8" },
        row: 40, title: [20, 500],
        dark: "#212121 #1b2124 #2a6e60 #1b2124 #212121 #2c3437 #40484b #ffffff #b3b8ba #65b5a3 #2a3a39 #fe7a62",
        light: "#f5f5f5 #ffffff #338574 #ffffff #ffffff #eeeeee #d6d6d6 #212121 #666666 #338574 #e6e6e6 #c30000" }
}

const IDS = Object.keys(THEMES)
const BY_DESKTOP = { kde: "breeze", gnome: "adwaita", windows: "windows", other: "original" }
const DESKTOP_NAMES = { kde: "KDE Plasma", gnome: "GNOME", windows: "Windows", other: "another desktop" }

const rgb = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16))

function mix(a, b, share) {
    const x = rgb(a), y = rgb(b)
    return "#" + x.map((v, i) => Math.round(v * share + y[i] * (1 - share)).toString(16).padStart(2, "0")).join("")
}

function luminance(hex) {
    const [r, g, b] = rgb(hex).map((v) => {
        v /= 255
        return v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4)
    })
    return 0.2126 * r + 0.7152 * g + 0.0722 * b
}

function contrast(a, b) {
    const x = luminance(a), y = luminance(b)
    return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05)
}

/// Black or white, whichever can be read on a colour.
function inkOn(bg) {
    if (contrast("#ffffff", bg) >= 4.4) return "#ffffff"
    return contrast("#111316", bg) > contrast("#ffffff", bg) ? "#111316" : "#ffffff"
}

/// The colour itself, moved only as far towards black or white as reading it needs.
function readable(color, bg, wanted) {
    const end = luminance(bg) > 0.2 ? "#000000" : "#ffffff"
    for (let step = 10; step >= 0; step--) {
        const c = mix(color, end, step / 10)
        if (contrast(c, bg) >= wanted) return c
    }
    return end
}

/// A theme's twelve colours, with the desktop's and the user's own ones in place.
function palette(id, mode, given, own) {
    const colors = {}
    THEMES[id][mode].split(" ").forEach((c, i) => { colors[KEYS[i]] = c })
    return Object.assign(colors, given, own)
}

/// Whether a theme can take the colours from KDE's settings.
function takesDesktopColors(id) {
    return id === "breeze" || id === "darkly"
}

/// A theme's colours, made from those that KDE's settings hold.
function fromDesktop(id, mode, kde) {
    const window = kde["Window/BackgroundNormal"], text = kde["Window/ForegroundNormal"]
    if (!takesDesktopColors(id) || !window || !text) return {}
    // The user may want light while the desktop is dark.
    if ((luminance(window) < 0.2) !== (mode === "dark")) return {}
    const view = kde["View/BackgroundNormal"] ?? window, title = kde["Header/BackgroundNormal"] ?? kde["WM/activeBackground"] ?? window
    const accent = kde["Selection/BackgroundNormal"] ?? kde["Window/DecorationFocus"]
    const colors = { text: text, muted: kde["Window/ForegroundInactive"] ?? mix(text, window, 0.65) }
    if (accent) colors.accent = accent
    if (kde["Window/ForegroundNegative"]) colors.hot = kde["Window/ForegroundNegative"]
    if (id === "breeze") {
        return Object.assign(colors, {
            bg: view, side: title, head: title, card: mix(text, view, 0.05), field: view,
            chip: kde["Button/BackgroundNormal"] ?? window, line: mix(text, window, 0.2), soft: accent ? mix(accent, title, 0.3) : mix(text, title, 0.15)
        })
    }
    // Darkly draws its windows in the colour of the title bar. The messages lie on a lighter one.
    const dark = mode === "dark"
    const raised = luminance(view) > luminance(title) ? view : mix(text, title, 0.06)
    return Object.assign(colors, {
        bg: dark ? raised : mix("#ffffff", title, 0.7), side: title, head: title,
        card: dark ? mix(text, raised, 0.06) : view, field: dark ? raised : mix("#ffffff", title, 0.7),
        chip: mix(text, title, dark ? 0.26 : 0.07), line: mix(text, title, dark ? 0.23 : 0.16), soft: mix(text, title, 0.12)
    })
}

/// What a theme looks like apart from its colours, with the user's wishes about corners and lines.
function shape(id, square, outlines) {
    const theme = Object.assign({ lines: outlines }, THEMES[id])
    if (square) theme.r = theme.rc = theme.rb = 0
    if (!outlines) theme.outline = theme.cardLine = theme.fieldLine = false
    return theme
}

/// Everything the window draws with. Each part of the window (page, side, head, card)
/// gets its own text and control colours, so that they stay readable on any colour picked.
function resolve(id, mode, given, own, theme) {
    const c = palette(id, mode, given, own)

    function part(key) {
        const bg = c[key], ink = inkOn(bg), changed = own[key] !== undefined
        const strong = contrast(ink, bg) > 7 ? ink : ink === "#ffffff" ? "#000000" : "#ffffff"
        const tinted = theme.tint && (changed || own.accent !== undefined)
        // Without a line around it, a field in the colour of what is behind it could not be seen.
        const unseen = (!theme.lines || theme.fieldLine === false) && contrast(c.field, bg) < 1.09
        // The same for a button.
        const lost = theme.around && !theme.outline && contrast(c.chip, bg) < 1.09
        return {
            bg: bg,
            text: readable(c.text, bg, 7),
            muted: readable(c.muted, bg, 4.6),
            line: changed ? mix(strong, bg, 0.2) : c.line,
            // Below a text field, where a theme wants to see it.
            under: mix(ink, bg, 0.55),
            chip: changed ? mix(strong, bg, 0.12) : lost ? mix(ink, bg, 0.07) : c.chip,
            field: unseen ? mix(ink, bg, 0.08) : changed ? mix(strong, bg, 0.05) : c.field,
            soft: tinted ? mix(c.accent, strong === ink ? bg : mix(strong, bg, 0.2), 0.22)
                : changed ? mix(strong, bg, 0.16) : c.soft
        }
    }

    const page = part("bg"), side = part("side"), head = part("head"), card = part("card")
    if (theme.glassHeader) {
        head.text = head.muted = inkOn(c.head)
        head.chip = head.field = "#4d000000"
        head.line = "#73ffffff"
        head.soft = "#66000000"
        card.chip = page.chip = "transparent"
    }
    // Lines are only needed there if the colours do not show where the messages begin.
    const plainHead = theme.around && contrast(head.bg, page.bg) >= 1.06
    const plainSide = theme.around && contrast(side.bg, page.bg) >= 1.06
    // Hints and short messages that float above the window.
    const tip = theme.glassHeader ? { bg: "#4a4a4a", text: "#ffffff", line: "transparent" }
        : id === "adwaita" ? { bg: mode === "dark" ? "#0e0e10" : "#2c2c30", text: "#ffffff", line: mode === "dark" ? "#48484b" : "transparent" }
        : mode === "dark" ? { bg: card.chip, text: card.text, line: card.line }
        : theme.outline ? { bg: card.bg, text: card.text, line: card.line } : { bg: page.text, text: page.bg, line: "transparent" }
    return {
        tip: tip,
        page: page, side: side, head: head, card: card,
        accent: c.accent,
        onAccent: theme.on && own.accent === undefined ? theme.on : inkOn(c.accent),
        hot: readable(c.hot, c.card, 4.5),
        link: readable(c.accent, c.card, 4.6),
        headAccent: readable(c.accent, head.bg === c.head ? c.head : head.bg, 4.5),
        headEnd: theme.headEnd && own.head === undefined ? theme.headEnd[mode] : c.head,
        headEdge: theme.flat || theme.glassHeader || plainHead ? "transparent" : page.line,
        // Around the window, where the desktop draws no frame.
        frame: mode === "dark" ? "#26ffffff" : "#33000000",
        sideEdge: theme.sideLine === false || plainSide ? "transparent" : side.line,
        // Where the messages lie on a sheet of their own.
        sheetEdge: !theme.lines ? "transparent" : theme.stroke ? theme.stroke[mode] : page.line,
        cardLine: !theme.cardLine ? "transparent" : theme.stroke && own.card === undefined ? theme.stroke[mode] : card.line,
        chipLine: theme.outline ? card.line : "transparent",
        raised: theme.raised === "both" || theme.raised === mode,
        button: theme.glassHeader ? readable(c.accent, c.card, 4.6) : card.text
    }
}

// Topic icons, picked by the topic's name so that they stay the same.
const TILES = ["#3d86c6", "#c8505a", "#8a6fc4", "#3b8f74", "#b9773a", "#5f7a94"]

function tile(topic) {
    let sum = 0
    for (let i = 0; i < topic.length; i++) sum = (sum * 31 + topic.charCodeAt(i)) % 9973
    return TILES[sum % TILES.length]
}
