//! Turns message text into what the window shows, which can be much more than a popup.

use std::{borrow::Cow, ops::Range};

use pulldown_cmark::{CodeBlockKind, CowStr, Event, Options, Parser, Tag, TagEnd};
use serde::Serialize;

use crate::{
    html,
    message::is_safe_link,
    render::{Target, escape, render_text},
};

/// A piece of a message, drawn across its whole width.
#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Part {
    /// Text that wraps, as HTML that was made here.
    Text { html: String },
    /// A box of code, which can be wider than the window.
    Code { html: String },
    /// This can be wider, too.
    Table { html: String },
    /// A line across the message, drawn once, twice or three times.
    Line { count: u8, text: String },
}

/// A whole message.
#[derive(Debug, Default, PartialEq)]
pub struct Page {
    pub parts: Vec<Part>,
    /// The text as it was sent, if something in it is now drawn in another way than its sender may expect.
    pub raw: Option<String>,
}

/// From this many on, signs in a row are meant as a line.
const LONG: usize = 10;

/// How many lines a row of signs stands for, if the text is nothing else.
fn line_of(text: &str) -> Option<u8> {
    let text = text.trim();
    let sign = text.chars().next()?;
    let count = match sign {
        '-' | '_' | '*' | '─' | '━' => 1,
        '=' | '═' => 2,
        '#' => 3,
        _ => return None,
    };
    (text.chars().all(|c| c == sign) && text.chars().count() >= LONG).then_some(count)
}

impl Page {
    pub fn new(text: &str, markdown: bool) -> Self {
        let free;
        let mut pages = Parts::default();
        let changed = if let Some(events) = html::read(text, markdown, None) {
            pages.read(events.into_iter().map(|event| (event, "---")));
            true
        } else if markdown {
            let options = Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS | Options::ENABLE_STRIKETHROUGH;
            free = free_lines(text, options);
            pages.read(Parser::new_ext(&free, options).into_offset_iter().map(|(event, at)| (event, &free[at])));
            pages.drawn
        } else {
            pages.read_plain(text);
            pages.drawn
        };
        Self { parts: pages.done, raw: changed.then(|| text.to_owned()) }
    }
}

/// Markdown takes a line of signs right below a list or a quote as more text of that. Puts it on its own.
fn free_lines(text: &str, options: Options) -> Cow<'_, str> {
    if !text.lines().any(|line| line.starts_with(['=', '#', '═', '─', '━']) && line_of(line).is_some()) {
        return Cow::Borrowed(text);
    }
    let mut depth = 0;
    let mut places = Vec::new();
    for (event, Range { start, end }) in Parser::new_ext(text, options).into_offset_iter() {
        match event {
            Event::Start(Tag::Item | Tag::BlockQuote(_)) => depth += 1,
            Event::End(TagEnd::Item | TagEnd::BlockQuote(_)) => depth -= 1,
            Event::Text(_) if depth > 0 && text[..start].ends_with('\n') && line_of(&text[start..end]).is_some() => {
                places.push(start);
            }
            _ => {}
        }
    }
    let mut out = text.to_owned();
    for place in places.into_iter().rev() {
        out.insert(place, '\n');
    }
    Cow::Owned(out)
}

#[derive(Default)]
struct Parts<'a> {
    done: Vec<Part>,
    /// What the next part is made of.
    events: Vec<Event<'a>>,
    /// Whether signs became a line.
    drawn: bool,
}

impl<'a> Parts<'a> {
    fn read_plain(&mut self, text: &str) {
        let mut from = 0;
        let mut at = 0;
        for line in text.split_inclusive('\n') {
            let start = at;
            at += line.len();
            if let Some(count) = line_of(line) {
                self.plain(&text[from..start]);
                self.line(count, line);
                from = at;
            }
        }
        self.plain(&text[from..]);
    }
    fn plain(&mut self, text: &str) {
        // Empty lines beside a line that is drawn only make the gap larger.
        let text = text.trim_matches(['\r', '\n']);
        if !text.trim().is_empty() {
            let text = render_text(text, Target::Markup);
            self.done.push(Part::Text { html: format!("<p style=\"white-space:pre-wrap\">{text}</p>") });
        }
    }

    fn line(&mut self, count: u8, text: &str) {
        let text = text.trim();
        self.drawn |= line_of(text).is_some();
        self.done.push(Part::Line { count, text: text.to_owned() });
    }

    /// Takes the pieces of a message, each with the text that it comes from.
    fn read<'t>(&mut self, events: impl Iterator<Item = (Event<'a>, &'t str)>) {
        let mut events = events.peekable();
        let mut depth = 0;
        while let Some((event, source)) = events.next() {
            match event {
                Event::Start(ref tag) => {
                    if depth == 0 && matches!(tag, Tag::CodeBlock(_) | Tag::Table(_)) {
                        self.end_text();
                    }
                    depth += 1;
                    self.events.push(event);
                }
                Event::End(tag) => {
                    depth -= 1;
                    self.events.push(event);
                    match tag {
                        TagEnd::CodeBlock if depth == 0 => {
                            let html = self.take();
                            self.done.push(Part::Code { html });
                        }
                        TagEnd::Table if depth == 0 => {
                            let html = self.take();
                            self.done.push(Part::Table { html });
                        }
                        _ => {}
                    }
                }
                Event::Rule if depth == 0 => {
                    self.end_text();
                    self.line(1, source);
                }
                Event::Text(ref text) if depth == 1 => {
                    let begins = match self.events.last() {
                        Some(Event::Start(Tag::Paragraph)) => Some(true),
                        Some(Event::SoftBreak | Event::HardBreak) => Some(false),
                        _ => None,
                    };
                    let ends = match events.peek() {
                        Some((Event::End(TagEnd::Paragraph), _)) => Some(true),
                        Some((Event::SoftBreak | Event::HardBreak, _)) => Some(false),
                        _ => None,
                    };
                    // Only lines are worth looking back for. Long messages have thousands of pieces.
                    let count = line_of(text).filter(|_| self.in_paragraph());
                    let (Some(count), Some(begins), Some(ends)) = (count, begins, ends) else {
                        self.events.push(event);
                        continue;
                    };
                    // The paragraph ends before the line, and another one begins after it.
                    self.events.pop();
                    if !begins {
                        self.events.push(Event::End(TagEnd::Paragraph));
                    }
                    self.end_text();
                    self.line(count, text);
                    events.next();
                    if ends {
                        depth = 0;
                    } else {
                        self.events.push(Event::Start(Tag::Paragraph));
                    }
                }
                _ => self.events.push(event),
            }
        }
        self.end_text();
    }

    /// At the outermost level, paragraphs are all that breaks lines.
    fn in_paragraph(&self) -> bool {
        let start = self.events.iter().rev().find_map(|event| match event {
            Event::Start(tag @ (Tag::Paragraph | Tag::Heading { .. } | Tag::CodeBlock(_) | Tag::HtmlBlock)) => {
                Some(tag)
            }
            _ => None,
        });
        matches!(start, Some(Tag::Paragraph))
    }

    fn end_text(&mut self) {
        if !self.events.is_empty() {
            // Text has no place of its own to scroll, so code inside a list or a quote wraps.
            let html = self.take().replace("<pre>", "<pre style=\"white-space:pre-wrap\">");
            if !html.trim().is_empty() {
                self.done.push(Part::Text { html });
            }
        }
    }

    /// Only the HTML made here may pass as HTML. Whatever a message contains becomes text.
    fn take(&mut self) -> String {
        let mut links: Vec<bool> = Vec::new();
        let events = self.events.drain(..).filter_map(|event| {
            let html = |s: &'static str| Some(Event::InlineHtml(CowStr::Borrowed(s)));
            match event {
                Event::Html(t) | Event::InlineHtml(t) => Some(Event::Text(t)),
                Event::SoftBreak => Some(Event::HardBreak),
                Event::TaskListMarker(done) => Some(Event::Text(CowStr::Borrowed(if done { "☑ " } else { "☐ " }))),
                Event::Start(Tag::CodeBlock(_)) => Some(Event::Start(Tag::CodeBlock(CodeBlockKind::Indented))),
                Event::Start(Tag::Strikethrough) => html("<s>"),
                Event::End(TagEnd::Strikethrough) => html("</s>"),
                // Loading an image would tell its host that the message was read, so it is a link.
                Event::Start(Tag::Link { ref dest_url, .. } | Tag::Image { ref dest_url, .. }) => {
                    let safe = is_safe_link(dest_url);
                    links.push(safe);
                    safe.then(|| Event::InlineHtml(format!("<a href=\"{}\">", escape(dest_url)).into()))
                }
                Event::End(TagEnd::Link | TagEnd::Image) => {
                    if links.pop() == Some(true) {
                        html("</a>")
                    } else {
                        None
                    }
                }
                other => Some(other),
            }
        });
        let mut out = String::new();
        pulldown_cmark::html::push_html(&mut out, events);
        out.replace("<pre><code>", "<pre>").replace("\n</code></pre>", "</pre>").replace("</code></pre>", "</pre>")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn html(text: &str) -> String {
        let page = Page::new(text, true);
        assert_eq!((page.parts.len(), &page.raw), (1, &None), "{page:?}");
        match page.parts.into_iter().next() {
            Some(Part::Text { html } | Part::Code { html } | Part::Table { html }) => html,
            other => panic!("{other:?}"),
        }
    }
    /// The parts in short.
    fn parts(text: &str, markdown: bool) -> Vec<String> {
        let page = Page::new(text, markdown);
        let strip = |html: String| {
            let mut out = String::new();
            let mut inside = false;
            for c in html.chars() {
                match c {
                    '<' => inside = true,
                    '>' => inside = false,
                    c if !inside => out.push(c),
                    _ => {}
                }
            }
            out.trim().to_owned()
        };
        let parts = page.parts.into_iter().map(|part| match part {
            Part::Text { html } => strip(html),
            Part::Code { html } => format!("code {}", strip(html)),
            Part::Table { .. } => "table".into(),
            Part::Line { count, .. } => format!("line {count}"),
        });
        let raw = page.raw.map(|raw| {
            assert_eq!(raw, text);
            "raw".into()
        });
        parts.chain(raw).collect()
    }

    #[test]
    fn is_rich_but_safe() {
        assert_eq!(html("~~a~~ `b`\nc"), "<p><s>a</s> <code>b</code><br />\nc</p>\n");
        assert_eq!(html("<img src=x>"), "&lt;img src=x&gt;");
        assert_eq!(html("**a** <b>c</b>"), "<p><strong>a</strong> &lt;b&gt;c&lt;/b&gt;</p>\n");
        assert_eq!(
            html("[x](file:///a) ![pic](https://e.f/g.png)"),
            "<p>x <a href=\"https://e.f/g.png\">pic</a></p>\n"
        );
        let plain = Page::new("a  <b>\n", false).parts;
        assert_eq!(plain, [Part::Text { html: "<p style=\"white-space:pre-wrap\">a  &lt;b&gt;</p>".into() }]);
        assert_eq!(Page::new("", true), Page::default());
        assert_eq!(Page::new("", false), Page::default());
    }

    #[test]
    fn keeps_wide_things_apart() {
        assert_eq!(parts("a\n\n```sh\nb\n```\nc\n\n|d|\n|-|\n|e|\n\nf", true), ["a", "code b", "c", "table", "f"]);
        assert_eq!(html("```\na <b>\n```"), "<pre>a &lt;b&gt;</pre>\n");
        assert_eq!(
            html("- a\n\n  ```\n  b\n  ```"),
            "<ul>\n<li>\n<p>a</p>\n<pre style=\"white-space:pre-wrap\">b</pre>\n</li>\n</ul>\n"
        );
    }

    #[test]
    fn draws_lines() {
        let (single, double, triple) = ("-".repeat(40), "=".repeat(40), "#".repeat(40));
        for markdown in [true, false] {
            let all = format!("a\n\n{double}\nb\n{triple}\nc\n\n{single}\n\nd");
            assert_eq!(parts(&all, markdown), ["a", "line 2", "b", "line 3", "c", "line 1", "d", "raw"]);
            // Too short, or with something else beside it.
            let none = "a\n\n=====\n\n=========== b\n\n### c ##############";
            assert_eq!(parts(none, markdown).len(), 1);
            assert_eq!(parts(&double, markdown), ["line 2", "raw"]);
        }
        // Markdown has lines and headings of its own.
        assert_eq!(parts("a\n\n---\n\nb", true), ["a", "line 1", "b"]);
        assert_eq!(html(&format!("a\n{double}")), "<h1>a</h1>\n");
        assert_eq!(parts(&format!("a\n{double}"), false), ["a", "line 2", "raw"]);
        // Not in a box.
        assert_eq!(parts(&format!("```\n{double}\n```"), true), [format!("code {double}")]);
        assert_eq!(parts(&format!("    {double}"), true), [format!("code {double}")]);
        // Right below a list.
        assert_eq!(parts(&format!("- a\n- b\n{double}\nc"), true), ["a\nb", "line 2", "c", "raw"]);
        assert_eq!(parts(&format!("> a\n{triple}"), true), ["a", "line 3", "raw"]);
        // Inside bold text, it stays.
        assert_eq!(parts(&format!("**a\n{triple}\nb**"), true).len(), 1);
    }

    #[test]
    fn shows_html() {
        let mail = "<html>\n  <head>\n    <meta charset=\"UTF-8\" />\n    <title>t</title>\n  </head>\n    <body>\n    <pre>app (8.1) stable\n\n  * `x`\n\n -- Jo &lt;<a href=\"mailto:jo@e.org\">jo@e.org</a>&gt;  Wed\n</pre></body></html>";
        let page = Page::new(mail, true);
        let html =
            "<pre>app (8.1) stable\n\n  * `x`\n\n -- Jo &lt;<a href=\"mailto:jo@e.org\">jo@e.org</a>&gt;  Wed</pre>\n";
        assert_eq!(page.parts, [Part::Code { html: html.into() }]);
        assert_eq!(page.raw.as_deref(), Some(mail));
        assert_eq!(Page::new(mail, false), page);

        let text = |text: &str, markdown| match Page::new(text, markdown).parts.remove(0) {
            Part::Text { html } => html.trim().to_owned(),
            other => panic!("{other:?}"),
        };
        assert_eq!(text("Backup <b>done</b>\n3 GB", false), "<p>Backup <strong>done</strong><br />\n3 GB</p>");
        assert_eq!(text("a &eacute; <i>b</i><br>\nc", true), "<p>a é <em>b</em><br />\nc</p>");
        assert_eq!(
            text("<p><a href='javascript:x'>a</a> <a href=\"file:///b\">b</a> <a href=https://e.f>c</a></p>", true),
            "<p>a b <a href=\"https://e.f\">c</a></p>"
        );
        assert_eq!(
            text(
                "<!DOCTYPE html><body onload=x()><img src=https://e.f/g.png alt=pic><script>1<2</script><b>&lt;b&gt;</b>",
                true
            ),
            "<p>pic<strong>&lt;b&gt;</strong></p>"
        );
        assert_eq!(
            text("<table><tr><th>a</th><th>b</th></tr> <tr><td>1</td> <td>2</td></tr></table>", false),
            "<p><strong>a</strong><strong> | b</strong><br />\n1 | 2</p>"
        );
        assert_eq!(text("<b>a<i>b</b>c</i> d", true), "<p>&lt;b&gt;a&lt;i&gt;b&lt;/b&gt;c&lt;/i&gt; d</p>");
    }

    #[test]
    fn leaves_mentions_of_tags_alone() {
        for text in [
            "The <body> is missing",
            "Use <b> for bold",
            "a < b and c > d",
            "Replace <br> with a new line",
            "if x<y then z>1",
            "`<b>x</b>`",
            "- <b>x</b>",
            "```html\n<html><body>x</body></html>\n```",
            "Vec<String> </String>",
            "<html> has no end",
            "é <",
        ] {
            assert_eq!(Page::new(text, true).raw, None, "{text}");
        }
    }
}
