.pragma library
.import "qrc:/ntfly/themes.js" as Themes

// The window's part of an export: its settings, without those that belong to this computer. A file may be
// damaged or made by someone else, so nothing in it is taken without a look.

const CHOICES = {
    theme: ["auto", ...Themes.IDS], mode: ["system", "light", "dark"], enter: ["send", "line"],
    order: ["up", "down"], dates: ["older", "always", "never"], scrolling: ["smooth", "low"]
}
const COLOR = /^#[0-9a-f]{6}$/i
const isObject = (value) => value !== null && typeof value === "object" && !Array.isArray(value)

/// The settings that go into a file, for these topics: ["server name", ...].
function pack(prefs, places) {
    const out = pick(prefs, prefs)
    out.looks = looks(prefs, places)
    return out
}

/// The app's settings in a file, as far as they are fine. `known` has all that there are.
function pick(given, known) {
    const out = {}
    if (!isObject(given)) return out
    for (const key of ["theme", "mode", "square", "outlines", "frameButtons", "tray", "kde", "date", "time", "enter", "order", "days", "dates", "seconds", "scrolling"]) {
        const value = given[key]
        const fine = CHOICES[key] ? CHOICES[key].includes(value)
            : typeof value === typeof known[key] && (typeof value !== "string" || value.length <= 40)
        if (fine) out[key] = value
    }
    if (isObject(given.own)) {
        out.own = {}
        for (const slot in given.own) {
            const colors = {}
            for (const key in given.own[slot]) if (COLOR.test(given.own[slot][key])) colors[key] = given.own[slot][key]
            out.own[slot] = colors
        }
    }
    if (Array.isArray(given.saved)) out.saved = given.saved.filter(isMessage)
        .map((m) => ({ title: m.title, message: m.message, tags: m.tags, priority: m.priority }))
    return out
}

function isMessage(m) {
    return isObject(m) && typeof m.title === "string" && typeof m.message === "string" && Array.isArray(m.tags)
        && m.tags.every((tag) => typeof tag === "string") && [1, 2, 3, 4, 5].includes(m.priority)
}

/// The looks that these topics have of their own.
function looks(given, places) {
    const out = {}
    for (const place of places) {
        const look = given?.looks?.[place], fine = (value, all) => value === "" || all.includes(value)
        if (look && fine(look.theme, Themes.IDS) && fine(look.mode, ["light", "dark"])) out[place] = { theme: look.theme, mode: look.mode }
    }
    return out
}

/// The messages in a file that are not saved here yet.
function newMessages(given, saved) {
    const known = saved.map((m) => JSON.stringify([m.title, m.message, m.tags, m.priority]))
    return (given.saved ?? []).filter((m) => !known.includes(JSON.stringify([m.title, m.message, m.tags, m.priority])))
}

/// Whether two values are the same, whatever the order of their parts.
function same(a, b) {
    if (!isObject(a) || !isObject(b)) return JSON.stringify(a) === JSON.stringify(b)
    return [...Object.keys(a), ...Object.keys(b)].every((key) => same(a[key], b[key]))
}
