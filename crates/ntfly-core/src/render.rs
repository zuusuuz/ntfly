//! Turns message text into what a desktop popup can show.
//!
//! KDE Plasma keeps only `b i u a img br table tr td` and collapses blank lines,
//! and other desktops keep fewer, so the output uses `b`, `i` and `a` and plain
//! line breaks. Everything else becomes the closest plain text.

use pulldown_cmark::{CowStr, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::message::is_safe_link;

/// Popups show a few lines. Longer text only wastes memory in the desktop.
const MAX_CHARS: usize = 1500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// The notification server understands simple markup.
    Markup,
    /// The notification server shows text as it is.
    Plain,
}

pub fn body(text: &str, markdown: bool, target: Target) -> String {
    let short = truncate(text);
    if markdown { render_markdown(&short, target) } else { render_text(&short, target) }
}

fn truncate(text: &str) -> String {
    match text.char_indices().nth(MAX_CHARS) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' | '\t' => out.push(c),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// Plain messages keep their text, with web addresses made clickable.
fn render_text(text: &str, target: Target) -> String {
    if target == Target::Plain {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = ["https://", "http://"].iter().filter_map(|p| rest.find(p)).min() {
        out.push_str(&escape(&rest[..start]));
        let tail = &rest[start..];
        let end = tail.find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"')).unwrap_or(tail.len());
        let url = tail[..end].trim_end_matches(['.', ',', ';', ':', '!', '?', ')', '\'']);
        let shown = escape(url);
        if url.ends_with("//") {
            out.push_str(&shown);
        } else {
            out.push_str(&format!("<a href=\"{shown}\">{shown}</a>"));
        }
        rest = &tail[url.len()..];
    }
    out.push_str(&escape(rest));
    out
}

/// The full message as HTML for the window, which can show much more than a popup.
pub fn page(text: &str, markdown: bool) -> String {
    if !markdown {
        return format!("<p style=\"white-space:pre-wrap\">{}</p>", render_text(text, Target::Markup));
    }
    let options = Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS | Options::ENABLE_STRIKETHROUGH;
    let mut links: Vec<bool> = Vec::new();
    // Only the HTML made here may pass as HTML. Whatever a message contains becomes text.
    let events = Parser::new_ext(text, options).filter_map(|event| {
        let html = |s: &'static str| Some(Event::InlineHtml(CowStr::Borrowed(s)));
        match event {
            Event::Html(t) | Event::InlineHtml(t) => Some(Event::Text(t)),
            Event::SoftBreak => Some(Event::HardBreak),
            Event::TaskListMarker(done) => Some(Event::Text(CowStr::Borrowed(if done { "☑ " } else { "☐ " }))),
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
    let mut out = String::with_capacity(text.len() * 2);
    pulldown_cmark::html::push_html(&mut out, events);
    out
}

struct Writer {
    out: String,
    markup: bool,
    /// No text yet on the current line. Tags do not count.
    fresh: bool,
}

impl Writer {
    fn text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if self.markup {
            self.out.push_str(&escape(text))
        } else {
            self.out.push_str(text)
        }
        self.fresh = text.ends_with('\n');
    }
    fn tag(&mut self, tag: &str) {
        if self.markup {
            self.out.push_str(tag);
        }
    }
    /// Starts a new line, unless already on one.
    fn line(&mut self) {
        if !self.fresh {
            self.out.push('\n');
            self.fresh = true;
        }
    }
}

fn render_markdown(text: &str, target: Target) -> String {
    let mut w = Writer { out: String::with_capacity(text.len()), markup: target == Target::Markup, fresh: true };
    // For each open list, the next number, or None for bullets.
    let mut lists: Vec<Option<u64>> = Vec::new();
    // For each open link, whether it was allowed.
    let mut links: Vec<bool> = Vec::new();
    // Set right after a list marker, so that the item's text stays on its line.
    let mut after_marker = false;

    for event in Parser::new_ext(text, Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS) {
        match event {
            Event::Start(tag) => match tag {
                Tag::Paragraph => {
                    if !after_marker {
                        w.line();
                    }
                }
                Tag::Heading { level, .. } => {
                    w.line();
                    // The lowest level is small print.
                    w.tag(if level == HeadingLevel::H6 { "<i>" } else { "<b>" });
                }
                Tag::BlockQuote(_) | Tag::CodeBlock(_) => {
                    w.line();
                    w.tag("<i>");
                }
                Tag::List(first) => lists.push(first),
                Tag::Item => {
                    w.line();
                    let depth = lists.len();
                    match lists.last_mut() {
                        Some(Some(n)) => {
                            w.text(&format!("{n}. "));
                            *n += 1;
                        }
                        _ => w.text(if depth > 1 { "◦ " } else { "• " }),
                    }
                    after_marker = true;
                    continue;
                }
                Tag::Emphasis => w.tag("<i>"),
                Tag::Strong => w.tag("<b>"),
                Tag::Link { dest_url, .. } => {
                    let safe = is_safe_link(&dest_url);
                    if safe {
                        w.tag(&format!("<a href=\"{}\">", escape(&dest_url)));
                    }
                    links.push(safe);
                }
                Tag::TableHead => {
                    w.line();
                    w.tag("<b>");
                }
                Tag::TableRow => w.line(),
                Tag::TableCell if !w.fresh => {
                    w.text(" | ");
                }
                _ => {}
            },
            Event::End(tag) => match tag {
                TagEnd::Paragraph | TagEnd::Item => w.line(),
                TagEnd::Heading(level) => {
                    w.tag(if level == HeadingLevel::H6 { "</i>" } else { "</b>" });
                    w.line();
                }
                TagEnd::BlockQuote(_) | TagEnd::CodeBlock => {
                    while w.out.ends_with('\n') {
                        w.out.pop();
                        w.fresh = false;
                    }
                    w.tag("</i>");
                    w.line();
                }
                TagEnd::List(_) => {
                    lists.pop();
                }
                TagEnd::Emphasis => w.tag("</i>"),
                TagEnd::Strong => w.tag("</b>"),
                TagEnd::Link => {
                    if links.pop() == Some(true) {
                        w.tag("</a>");
                    }
                }
                TagEnd::TableHead => {
                    w.tag("</b>");
                    w.line();
                }
                TagEnd::TableRow => w.line(),
                _ => {}
            },
            // Raw HTML from a message is shown as text, never passed through.
            Event::Text(t) | Event::Html(t) | Event::InlineHtml(t) => w.text(&t),
            Event::Code(t) => {
                w.tag("<i>");
                w.text(&t);
                w.tag("</i>");
            }
            Event::SoftBreak | Event::HardBreak => w.line(),
            Event::Rule => {
                w.line();
                w.text("———\n");
            }
            Event::TaskListMarker(done) => w.text(if done { "☑ " } else { "☐ " }),
            _ => {}
        }
        after_marker = false;
    }
    w.out.trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn md(text: &str) -> String {
        body(text, true, Target::Markup)
    }

    #[test]
    fn keeps_small_print_quiet() {
        assert_eq!(body("# Loud\ntext\n###### small", true, Target::Markup), "<b>Loud</b>\ntext\n<i>small</i>");
    }

    #[test]
    fn formats_common_markdown() {
        assert_eq!(
            md(
                "## Disk full\nOnly **6%** on `/mnt`.\n\n- one\n- *two*\n  - deep\n\n1. a\n2. b\n\nSee [guide](https://e.com/?a=1&b=2)"
            ),
            "<b>Disk full</b>\nOnly <b>6%</b> on <i>/mnt</i>.\n• one\n• <i>two</i>\n◦ deep\n1. a\n2. b\nSee <a href=\"https://e.com/?a=1&amp;b=2\">guide</a>"
        );
    }

    #[test]
    fn formats_blocks() {
        assert_eq!(md("> quoted\n\nafter"), "<i>quoted</i>\nafter");
        assert_eq!(md("```sh\nls <x>\n```\nafter"), "<i>ls &lt;x&gt;</i>\nafter");
        assert_eq!(md("- [x] done\n- [ ] todo"), "• ☑ done\n• ☐ todo");
        assert_eq!(md("|a|b|\n|-|-|\n|1|2|"), "<b>a | b</b>\n1 | 2");
    }

    #[test]
    fn never_passes_html_or_bad_links_through() {
        assert_eq!(md("<img src=x> <b>hi</b>"), "&lt;img src=x&gt; &lt;b&gt;hi&lt;/b&gt;");
        assert_eq!(md("[x](file:///etc/passwd)"), "x");
        assert_eq!(md("[x](javascript:alert)"), "x");
        assert_eq!(md("[x](https://a/\"onclick=y)"), "<a href=\"https://a/&quot;onclick=y\">x</a>");
        assert_eq!(body("<a href=\"x\">", false, Target::Markup), "&lt;a href=&quot;x&quot;&gt;");
    }

    #[test]
    fn page_is_rich_but_safe() {
        assert_eq!(page("~~a~~ `b`\nc", true), "<p><s>a</s> <code>b</code><br />\nc</p>\n");
        assert_eq!(page("<img src=x>", true), "&lt;img src=x&gt;");
        assert_eq!(page("a <b>c</b>", true), "<p>a &lt;b&gt;c&lt;/b&gt;</p>\n");
        assert_eq!(
            page("[x](file:///a) ![pic](https://e.f/g.png)", true),
            "<p>x <a href=\"https://e.f/g.png\">pic</a></p>\n"
        );
        assert_eq!(page("a  <b>\n", false), "<p style=\"white-space:pre-wrap\">a  &lt;b&gt;\n</p>");
    }

    #[test]
    fn links_plain_addresses() {
        assert_eq!(
            body("see https://e.com/a. **not bold**", false, Target::Markup),
            "see <a href=\"https://e.com/a\">https://e.com/a</a>. **not bold**"
        );
        assert_eq!(body("http://", false, Target::Markup), "http://");
    }

    #[test]
    fn plain_target_has_no_tags() {
        assert_eq!(body("**a** <b> [l](https://x.y)", true, Target::Plain), "a <b> l");
    }

    #[test]
    fn output_is_always_balanced_markup() {
        // Awkward input, cut at every length, must never produce broken markup.
        let nasty = "# a **b *c* [d](https://e.f/`g`) > h\n- i ~~j~~\n  1. **k\n\n> l\n> - m <n o=\"p\">\n\n|q|**r**|\n|-|-|\n|`s`|t|\n";
        for end in 0..=nasty.len() {
            let out = md(&nasty[..end]);
            let mut open = Vec::new();
            let mut rest = out.as_str();
            while let Some(at) = rest.find('<') {
                let close = at + rest[at..].find('>').expect("unclosed tag");
                let tag = &rest[at + 1..close];
                match tag.strip_prefix('/') {
                    Some(name) => assert_eq!(open.pop(), Some(name), "{out}"),
                    None => open.push(tag.split(' ').next().unwrap()),
                }
                rest = &rest[close + 1..];
            }
            assert!(open.is_empty(), "{out}");
        }
    }

    #[test]
    fn shortens_long_text_safely() {
        let out = body(&"é".repeat(5000), false, Target::Markup);
        assert_eq!(out.chars().count(), MAX_CHARS + 1);
    }
}
