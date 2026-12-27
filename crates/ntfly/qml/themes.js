.pragma library

// Every theme in one table. Each row of colours is, in this order:
// page, sidebar, header, message, field, button, line, text, quiet text, accent, selected, urgent
const KEYS = ["bg", "side", "head", "card", "field", "chip", "line", "text", "muted", "accent", "soft", "hot"]

// r, rc, rb: corners of controls, message cards and the reply bar. gap: space between messages.
// outline: lines around controls. mark: a bar beside the open topic. join: messages form one block.
// flat: no line under the header. raised: a shadow under cards. icons: topic icons. on: text on the accent.
// fonts: the first one that is installed. None means the desktop's own font.
const THEMES = {
    original: { name: "Original", fonts: ["Inter"], r: 8, rc: 12, rb: 14, gap: 12, cardLine: true, tint: true,
        dark: "#17191d #111316 #17191d #202329 #17191d #2b2f37 #32363e #eceef1 #a3aab5 #56c8a7 #1d352f #ff9a80",
        light: "#ffffff #f3f4f6 #ffffff #f6f7f9 #ffffff #e8ebef #d9dde3 #1b1e23 #59616c #0c7458 #dff1eb #b3361a" },
    breeze: { name: "Breeze", fonts: [], r: 5, rc: 5, rb: 6, gap: 8, outline: true, cardLine: true, tint: true,
        dark: "#141618 #202326 #292c30 #202326 #141618 #292c30 #4b4f54 #fcfcfc #a1a9b1 #3daee9 #22485c #ed6b76",
        light: "#ffffff #eff0f1 #dee0e2 #f7f7f8 #ffffff #fcfcfc #c3c7ca #232629 #707d8a #3daee9 #c3e3f4 #c22f3f" },
    adwaita: { name: "libadwaita", fonts: ["Adwaita Sans", "Cantarell", "Inter"], r: 9, rc: 12, rb: 15, gap: 12,
        flat: true, raised: "light", on: "#ffffff",
        dark: "#222226 #2e2e32 #222226 #343437 #48484b #48484b #4a4a4d #ffffff #b5b5b8 #3584e4 #434347 #ff938c",
        light: "#fafafb #ebebed #fafafb #ffffff #ebebec #ebebec #dcdcde #333338 #64646a #3584e4 #d8d8db #c30000" },
    windows: { name: "Windows 11", fonts: ["Segoe UI Variable Text", "Segoe UI", "Noto Sans"], r: 4, rc: 8, rb: 8,
        gap: 6, outline: true, cardLine: true, mark: true, flat: true, raised: "light",
        dark: "#282828 #202020 #282828 #323232 #3e3e3e #3e3e3e #484848 #ffffff #d0d0d0 #60cdff #2d2d2d #ff99a4",
        light: "#f9f9f9 #f3f3f3 #f9f9f9 #fdfdfd #ffffff #fbfbfb #dedede #1b1b1b #5f5f5f #005fb8 #e6e6e6 #c42b1c" },
    darkly: { name: "Darkly", fonts: ["Poppins"], r: 11, rc: 18, rb: 22, gap: 4, join: true, icons: "tile",
        dark: "#2e3440 #373e4c #2e3440 #3b4252 #323947 #475064 #4a5365 #eceff4 #bcc5d3 #88c0d0 #4c576c #f2ab96",
        light: "#f3f5f8 #e8ebf1 #f3f5f8 #ffffff #f3f5f8 #e6eaf1 #d3d9e3 #2b303b #535d6f #2b6a82 #d2dbe8 #ad381f" },
    material: { name: "ntfy Material", fonts: ["Roboto"], r: 4, rc: 4, rb: 4, gap: 16, icons: "plain",
        raised: "both", caps: true, glassHeader: true, headEnd: { dark: "#203631", light: "#56bda8" },
        dark: "#212121 #1b2124 #2a6e60 #1b2124 #212121 #2c3437 #40484b #ffffff #b3b8ba #65b5a3 #2a3a39 #fe7a62",
        light: "#f5f5f5 #ffffff #338574 #ffffff #ffffff #eeeeee #d6d6d6 #212121 #666666 #338574 #e6e6e6 #c30000" }
}

const IDS = Object.keys(THEMES)
const BY_DESKTOP = { kde: "breeze", gnome: "adwaita", other: "original" }
const DESKTOP_NAMES = { kde: "KDE Plasma", gnome: "GNOME", other: "another desktop" }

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

/// A theme's twelve colours, with the user's own ones in place.
function palette(id, mode, own) {
    const colors = {}
    THEMES[id][mode].split(" ").forEach((c, i) => { colors[KEYS[i]] = c })
    return Object.assign(colors, own)
}

/// Everything the window draws with. Each part of the window (page, side, head, card)
/// gets its own text and control colours, so that they stay readable on any colour picked.
function resolve(id, mode, own) {
    const theme = THEMES[id], c = palette(id, mode, own)

    function part(key) {
        const bg = c[key], ink = inkOn(bg), changed = own[key] !== undefined
        const strong = contrast(ink, bg) > 7 ? ink : ink === "#ffffff" ? "#000000" : "#ffffff"
        const tinted = theme.tint && (changed || own.accent !== undefined)
        return {
            bg: bg,
            text: readable(c.text, bg, 7),
            muted: readable(c.muted, bg, 4.6),
            line: changed ? mix(strong, bg, 0.2) : c.line,
            chip: changed ? mix(strong, bg, 0.12) : c.chip,
            field: changed ? mix(strong, bg, 0.05) : c.field,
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
    return {
        page: page, side: side, head: head, card: card,
        accent: c.accent,
        onAccent: theme.on && own.accent === undefined ? theme.on : inkOn(c.accent),
        hot: readable(c.hot, c.card, 4.5),
        link: readable(c.accent, c.card, 4.6),
        headEnd: theme.headEnd && own.head === undefined ? theme.headEnd[mode] : c.head,
        headEdge: theme.flat || theme.glassHeader ? "transparent" : page.line,
        cardLine: theme.cardLine ? card.line : "transparent",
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
