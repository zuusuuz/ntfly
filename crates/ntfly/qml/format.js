.pragma library

// Bold and italic for the message box. A line is taken apart into its characters and what each one is,
// changed, and written again. So marks never pile up, and parts that were bold before join in.

const SPACE = /\s/
const WORD = /[\p{L}\p{N}]/u

/// What a line begins with that is no text: quotes, headings and list items.
function prefixOf(line) {
    return line.match(/^\s*(?:(?:>\s?|#{1,6}\s+|[-*+]\s+(?:\[[ xX]\]\s+)?|\d{1,9}[.)]\s+)\s*)*/)[0]
}

/// The characters without the marks for bold and italic: { c, at, bold, italic }, where `at` is the place in the line.
function read(line, offset) {
    const parts = [], openers = []
    const push = (at, length) => {
        for (let i = at; i < at + length; i++) parts.push({ c: line[i], at: offset + i, bold: false, italic: false })
    }
    for (let at = 0; at < line.length;) {
        // Nothing inside of code, addresses and escaped characters is a mark.
        const whole = line.slice(at).match(/^(?:\\[!-\/:-@\[-`{-~]|(`+)(?!`)[^]*?[^`]\1(?!`)|\]\([^)\s]*\)|<[^>\s]+>|https?:\/\/[^\s*]+)/)
        if (whole) {
            push(at, whole[0].length)
            at += whole[0].length
            continue
        }
        const mark = line[at]
        if (mark !== "*" && mark !== "_") {
            push(at++, 1)
            continue
        }
        let length = 1
        while (line[at + length] === mark) length++
        const before = line[at - 1] ?? " ", after = line[at + length] ?? " "
        const opens = !SPACE.test(after) && (mark === "*" || !WORD.test(before))
        const closes = !SPACE.test(before) && (mark === "*" || !WORD.test(after))
        let left = length
        for (let i = openers.length - 1; closes && left > 0 && i >= 0; i--) {
            const opener = openers[i]
            // As in markdown: the single one in **a*b** closes nothing.
            const apart = (opens || opener.closes) && (opener.length + length) % 3 === 0 && (opener.length % 3 !== 0 || length % 3 !== 0)
            if (opener.mark !== mark || apart) continue
            openers.length = i + 1
            while (left > 0 && opener.marks.length > 0) {
                const both = left > 1 && opener.marks.length > 1
                for (const part of parts.slice(opener.end)) {
                    if (!part.mark) part[both ? "bold" : "italic"] = true
                }
                for (let n = both ? 2 : 1; n > 0; n--, left--) opener.marks.pop().mark = true
            }
            if (opener.marks.length === 0) openers.pop()
        }
        // What no other one closes stays as it is written.
        const first = parts.length
        push(at + length - left, left)
        if (opens && left > 0) openers.push({ mark: mark, length: length, closes: closes, marks: parts.slice(first), end: parts.length })
        at += length
    }
    return parts.filter((part) => !part.mark)
}

/// Writes the characters with their marks, and notes for each its new place as `to`.
function write(parts, offset) {
    // Marks must touch the text, not a space. So a space is only as much as the text on both of its sides.
    for (let i = 0; i < parts.length; i++) {
        if (!SPACE.test(parts[i].c)) continue
        const next = parts.slice(i).find((part) => !SPACE.test(part.c)), before = parts[i - 1]
        for (const style of ["bold", "italic"]) parts[i][style] = !!before?.[style] && !!next?.[style]
    }
    const marks = { bold: "**", italic: "*" }, open = []
    const lasts = (style, from) => {
        let i = from
        while (i < parts.length && parts[i][style]) i++
        return i
    }
    let text = ""
    for (let i = 0; i <= parts.length; i++) {
        const part = parts[i]
        const ends = open.findIndex((style) => !part?.[style])
        while (ends >= 0 && open.length > ends) text += marks[open.pop()]
        if (!part) break
        const begins = ["bold", "italic"].filter((style) => part[style] && !SPACE.test(part.c) && !open.includes(style))
        // The longer one goes around the other.
        for (const style of begins.sort((a, b) => lasts(b, i) - lasts(a, i))) {
            open.push(style)
            text += marks[style]
        }
        part.to = offset + text.length
        text += part.c
    }
    return text
}

/// Makes a part of the text bold or italic, or takes that away where all of it is so already. With nothing
/// selected, that part is everything. Returns the new text and selection, or null if there is nothing to change.
function toggle(text, from, to, style) {
    if (/^\s*\**\s*$/.test(text)) {
        // Marks around the cursor, for what is written next.
        const half = text.trim().length >> 1, now = { bold: half > 1, italic: half % 2 === 1 }
        now[style] = !now[style]
        const mark = "*".repeat((now.bold ? 2 : 0) + (now.italic ? 1 : 0))
        return { text: mark + mark, from: mark.length, to: mark.length }
    }
    const everything = from === to
    const lines = [], chosen = []
    let at = 0, fence = false
    for (const line of text.split("\n")) {
        const isFence = /^\s*(?:```|~~~)/.test(line)
        const isText = !fence && !isFence && !/^\s*([-*_])(?:\s*\1){2,}\s*$/.test(line)
        if (isFence) fence = !fence
        const prefix = isText ? prefixOf(line) : line
        const parts = read(line.slice(prefix.length), at + prefix.length)
        lines.push({ prefix: prefix, parts: parts, line: line, at: at })
        for (const part of parts) if (everything || part.at >= from && part.at < to) chosen.push(part)
        at += line.length + 1
    }
    const seen = chosen.filter((part) => !SPACE.test(part.c))
    if (seen.length === 0) return null
    const on = !seen.every((part) => part[style])
    for (const part of chosen) part[style] = on
    let result = "", cursor = -1
    lines.forEach((line, i) => {
        if (i > 0) result += "\n"
        // Lines that nothing was chosen in stay as they were written.
        const changes = line.parts.some((part) => chosen.includes(part))
        const start = result.length
        result += changes ? line.prefix + write(line.parts, start + line.prefix.length) : line.line
        if (from < line.at || from > line.at + line.line.length) return
        const next = line.parts.find((part) => part.at >= from)
        const inPrefix = from < line.at + line.prefix.length
        cursor = !changes || inPrefix ? start + from - line.at : next ? next.to : result.length
    })
    return everything ? { text: result, from: cursor, to: cursor } : { text: result, from: seen[0].to, to: seen[seen.length - 1].to + 1 }
}

/// The code boxes: finished pairs of ``` lines. Each has its `start` and `end`, and in between those of its code.
/// The colours of highlighter.cpp must see the same ones.
function boxes(text) {
    const found = []
    let at = 0, open = null
    for (const line of text.split("\n")) {
        const end = at + line.length
        const [, marks, name] = line.match(open ? /^(`{3,})\s*$/ : /^(`{3,})([^`]*)$/) ?? [null, "", ""], ticks = marks.length
        if (!open && ticks > 0) open = { start: at, ticks: ticks, code: end + 1, language: name.trim() }
        else if (open && ticks >= open.ticks) {
            // With no line in between there is no place to write.
            if (at > open.code) found.push({ start: open.start, language: open.language, code: open.code, codeEnd: at - 1, close: at, end: end })
            open = null
        }
        at = end + 1
    }
    return found
}
