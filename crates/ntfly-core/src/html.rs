//! Understands simple HTML, such as what mail programs send. It becomes the same pieces that markdown is made
//! of, and only those: nothing of the HTML itself is ever passed on, and nothing is loaded from elsewhere.

use pulldown_cmark::{CodeBlockKind, CowStr, Event, HeadingLevel, LinkType, Options, Parser, Tag, TagEnd};

type Events = Vec<Event<'static>>;

/// What belongs to these is not text.
const HIDDEN: &[&str] = &[
    "button", "iframe", "noscript", "object", "option", "script", "select", "style", "svg", "template", "textarea",
    "title",
];
/// Each begins and ends a paragraph.
const BLOCKS: &[&str] = &[
    "address", "article", "aside", "body", "center", "dd", "div", "dl", "dt", "figure", "footer", "form", "head",
    "header", "html", "main", "nav", "p", "section", "table",
];
/// Together with the tags above, all that a message without `<html>` may have to count as HTML.
const SIMPLE: &[&str] = &[
    "a",
    "b",
    "blockquote",
    "br",
    "code",
    "del",
    "div",
    "em",
    "font",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "hr",
    "i",
    "li",
    "ol",
    "p",
    "pre",
    "s",
    "small",
    "span",
    "strike",
    "strong",
    "sub",
    "sup",
    "table",
    "tbody",
    "td",
    "th",
    "thead",
    "tr",
    "tt",
    "u",
    "ul",
];
/// These have no end.
const EMPTY: &[&str] = &["br", "hr"];

enum Token<'a> {
    Text(&'a str),
    Open { name: String, rest: &'a str },
    Close(String),
}

/// Takes the first piece off the text.
fn next<'a>(text: &mut &'a str) -> Option<Token<'a>> {
    loop {
        let all = *text;
        if all.is_empty() {
            return None;
        }
        if let Some(rest) = all.strip_prefix("<!--") {
            *text = rest.find("-->").map_or("", |end| &rest[end + 3..]);
            continue;
        }
        let (closes, inner) = match all.strip_prefix("</") {
            Some(inner) => (true, inner),
            None => (false, all.strip_prefix('<').unwrap_or("")),
        };
        if inner.starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '!' | '?'))
            && let Some(end) = end_of_tag(inner)
        {
            *text = &inner[end + 1..];
            let long = inner.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(0);
            let name = inner[..long].to_ascii_lowercase();
            if name.is_empty() {
                // Such as the document type.
                continue;
            }
            return Some(if closes { Token::Close(name) } else { Token::Open { name, rest: &inner[long..end] } });
        }
        // A `<` that begins no tag is text.
        let from = usize::from(all.starts_with('<'));
        let end = all[from..].find('<').map_or(all.len(), |at| at + from);
        *text = &all[end..];
        return Some(Token::Text(&all[..end]));
    }
}

/// Where its `>` is, which may also be in the quotes of an attribute.
fn end_of_tag(text: &str) -> Option<usize> {
    let mut quote = None;
    let mut last = ' ';
    for (at, c) in text.char_indices() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '>' => return Some(at),
            None if c == '<' => return None,
            None if last == '=' && matches!(c, '"' | '\'') => quote = Some(c),
            None => {}
        }
        if !c.is_whitespace() {
            last = c;
        }
    }
    None
}

fn attribute(rest: &str, wanted: &str) -> Option<String> {
    let mut rest = rest;
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        let end = rest.find(|c: char| c.is_whitespace() || c == '=').unwrap_or(rest.len());
        let (name, after) = rest.split_at(end);
        if name.is_empty() && !after.starts_with('=') {
            return None;
        }
        rest = after.trim_start();
        let Some(value) = rest.strip_prefix('=') else {
            continue;
        };
        let value = value.trim_start();
        let (value, after) = match value.chars().next() {
            Some(quote @ ('"' | '\'')) => value[1..].split_once(quote).unwrap_or((&value[1..], "")),
            _ => value.split_at(value.find(char::is_whitespace).unwrap_or(value.len())),
        };
        if name.eq_ignore_ascii_case(wanted) {
            return Some(decode(value));
        }
        rest = after;
    }
}

/// Replaces what is written as `&name;` or `&#8211;`.
fn decode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let inner = &rest[1..];
        let end =
            inner.find(|c: char| !c.is_ascii_alphanumeric() && c != '#').filter(|&end| inner[end..].starts_with(';'));
        // Markdown has the same names, so its parser knows them all.
        let meant = end.and_then(|end| {
            let name = &rest[..end + 2];
            // The letters around it keep a space.
            let around = format!("x{name}x");
            let parts = Parser::new(&around)
                .filter_map(|event| if let Event::Text(t) = event { Some(t.into_string()) } else { None });
            let whole: String = parts.collect();
            let t = whole.strip_prefix('x')?.strip_suffix('x')?;
            (t != name).then(|| (t.to_owned(), name.len()))
        });
        match meant {
            Some((t, length)) => {
                out.push_str(&t);
                rest = &rest[length..];
            }
            None => {
                out.push('&');
                rest = inner;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The pieces of a message that is clearly HTML, or None if it only mentions a tag.
/// Text beyond the limit, in characters, is left out.
pub fn read(text: &str, markdown: bool, limit: Option<usize>) -> Option<Events> {
    // Every message comes by here, and few have a tag.
    if !text.contains('<') {
        return None;
    }
    let start = match document(text) {
        Some(start) => start,
        None if is_simple(text) && !(markdown && has_markdown(text)) => text.len(),
        None => return None,
    };
    let mut builder = Builder { left: limit.unwrap_or(usize::MAX), ..Builder::default() };
    if start == text.len() {
        // Without a tag that says so, the lines are meant as they are.
        builder.lines = !["<br", "<p", "<div", "<li", "<tr", "<h"].iter().any(|tag| has_tag(text, tag));
        builder.read(text);
    } else {
        builder.lines = true;
        builder.read(&text[..start]);
        builder.close_all();
        builder.lines = false;
        builder.read(&text[start..]);
    }
    builder.close_all();
    (!builder.out.is_empty()).then_some(builder.out)
}

fn has_tag(text: &str, tag: &str) -> bool {
    text.as_bytes().windows(tag.len()).any(|part| part.eq_ignore_ascii_case(tag.as_bytes()))
}

fn last_tag(text: &str, tag: &str) -> Option<usize> {
    text.as_bytes().windows(tag.len()).rposition(|part| part.eq_ignore_ascii_case(tag.as_bytes()))
}

/// Where a whole HTML document begins. It may follow some text, but not inside a line or a code box.
fn document(text: &str) -> Option<usize> {
    let mut at = 0;
    // Looked for once, because there can be many lines that seem to begin a document.
    let last = ["<body", "<head", "</html"].iter().filter_map(|tag| last_tag(text, tag)).max();
    for line in text.split_inclusive('\n') {
        let inner = line.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
        let begins = |tag: &str| inner.get(..tag.len()).is_some_and(|part| part.eq_ignore_ascii_case(tag));
        if inner.starts_with("```") || inner.starts_with("~~~") {
            return None;
        }
        if begins("<!doctype html") || begins("<html") && last.is_some_and(|last| last >= at) {
            return Some(at + line.len() - inner.len());
        }
        at += line.len();
    }
    None
}

/// Whether all tags are simple ones that belong together, as in `<b>this</b>`.
fn is_simple(text: &str) -> bool {
    let (mut rest, mut open, mut pairs, mut breaks) = (text, Vec::new(), 0, 0);
    while let Some(token) = next(&mut rest) {
        match token {
            Token::Text(_) => {}
            Token::Open { name, .. } | Token::Close(name) if !SIMPLE.contains(&name.as_str()) => return false,
            Token::Open { name, .. } if EMPTY.contains(&name.as_str()) => breaks += 1,
            Token::Open { name, .. } => open.push(name),
            Token::Close(name) => {
                if open.pop() != Some(name) {
                    return false;
                }
                pairs += 1;
            }
        }
    }
    open.is_empty() && (pairs > 0 || breaks > 1)
}

/// Whether it is formatted with markdown, which would get lost.
fn has_markdown(text: &str) -> bool {
    Parser::new_ext(text, Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH).any(|event| {
        !matches!(
            event,
            Event::Start(Tag::Paragraph | Tag::HtmlBlock | Tag::CodeBlock(CodeBlockKind::Indented))
                | Event::End(TagEnd::Paragraph | TagEnd::HtmlBlock | TagEnd::CodeBlock)
                | Event::Text(_)
                | Event::Html(_)
                | Event::InlineHtml(_)
                | Event::SoftBreak
                | Event::HardBreak
        )
    })
}

/// What text is written into at the moment.
#[derive(Default, PartialEq)]
enum Place {
    /// Nothing yet, so that text begins a paragraph.
    #[default]
    None,
    Paragraph,
    /// An item of a list needs no paragraph.
    Item,
    Heading(HeadingLevel),
    Code,
}

#[derive(Default)]
struct Builder {
    out: Events,
    place: Place,
    /// Lists, their items and quotes around it.
    around: Vec<TagEnd>,
    /// Bold text, links and the like, by the name of their tag.
    styles: Vec<(String, Tag<'static>)>,
    /// A space is due before the next word.
    space: bool,
    /// Something is due before the next cell of a table.
    cell: bool,
    /// Inside `<code>`.
    code: u32,
    /// Whether the lines of the text stay.
    lines: bool,
    /// How much more text there is room for.
    left: usize,
}

impl Builder {
    fn read(&mut self, text: &str) {
        let mut rest = text;
        while self.left > 0
            && let Some(token) = next(&mut rest)
        {
            match token {
                Token::Text(text) => self.text(&decode(text)),
                Token::Open { name, .. } if HIDDEN.contains(&name.as_str()) => skip(&mut rest, &name),
                Token::Open { name, rest: attributes } => {
                    self.open(&name, attributes);
                    if name == "pre" {
                        // The line that it begins on is not part of it.
                        rest = rest.strip_prefix("\r\n").or_else(|| rest.strip_prefix('\n')).unwrap_or(rest);
                    }
                }
                Token::Close(name) => self.close(&name),
            }
        }
    }

    fn open(&mut self, name: &str, attributes: &str) {
        match name {
            // A box holds nothing but text.
            _ if self.place == Place::Code && !matches!(name, "a" | "b" | "strong" | "em" | "i" | "br") => {}
            "br" => match self.place {
                Place::Code => self.push_text("\n"),
                Place::None => {}
                _ => self.line(),
            },
            "b" | "strong" => self.style(name, Tag::Strong),
            "em" | "i" | "cite" | "var" => self.style(name, Tag::Emphasis),
            "s" | "strike" | "del" => self.style(name, Tag::Strikethrough),
            "a" => {
                self.unstyle("a");
                if let Some(url) = attribute(attributes, "href") {
                    let (title, id) = (CowStr::Borrowed(""), CowStr::Borrowed(""));
                    let dest_url = url.trim().to_owned().into();
                    self.style(name, Tag::Link { link_type: LinkType::Inline, dest_url, title, id });
                }
            }
            "code" | "kbd" | "samp" | "tt" => self.code += 1,
            // Loading it would tell its host that the message was read.
            "img" => self.text(&attribute(attributes, "alt").unwrap_or_default()),
            "hr" => {
                self.end_text();
                self.out.push(Event::Rule);
            }
            "pre" => {
                self.end_text();
                self.out.push(Event::Start(Tag::CodeBlock(CodeBlockKind::Indented)));
                self.place = Place::Code;
                self.begin_styles();
            }
            "blockquote" => {
                self.end_text();
                self.out.push(Event::Start(Tag::BlockQuote(None)));
                self.around.push(TagEnd::BlockQuote(None));
            }
            "ul" | "ol" => {
                self.end_text();
                let first = attribute(attributes, "start").and_then(|n| n.parse().ok()).unwrap_or(1);
                self.list((name == "ol").then_some(first));
            }
            "li" => {
                self.end_text();
                // The one before may have no end of its own.
                if self.around.last() == Some(&TagEnd::Item) {
                    self.leave(|end| *end == TagEnd::Item);
                }
                self.item();
            }
            "th" => {
                self.cell = self.in_line();
                self.style(name, Tag::Strong);
            }
            "td" => self.cell = self.in_line(),
            "tr" => {
                self.cell = false;
                if self.in_line() {
                    self.line();
                }
            }
            _ => {
                if let Some(level) = heading(name) {
                    self.end_text();
                    self.out.push(Event::Start(Tag::Heading {
                        level,
                        id: None,
                        classes: Vec::new(),
                        attrs: Vec::new(),
                    }));
                    self.place = Place::Heading(level);
                    self.begin_styles();
                } else if BLOCKS.contains(&name) {
                    self.end_text();
                }
            }
        }
    }

    fn close(&mut self, name: &str) {
        match name {
            "code" | "kbd" | "samp" | "tt" => self.code = self.code.saturating_sub(1),
            "pre" => self.end_text(),
            _ if self.place == Place::Code && !self.styles.iter().any(|(style, _)| style == name) => {}
            "ul" | "ol" => self.leave(|end| matches!(end, TagEnd::List(_))),
            "li" => self.leave(|end| *end == TagEnd::Item),
            "blockquote" => self.leave(|end| matches!(end, TagEnd::BlockQuote(_))),
            _ if heading(name).is_some() || BLOCKS.contains(&name) => self.end_text(),
            _ => self.unstyle(name),
        }
    }

    fn list(&mut self, first: Option<u64>) {
        self.out.push(Event::Start(Tag::List(first)));
        self.around.push(TagEnd::List(first.is_some()));
    }
    fn item(&mut self) {
        if !matches!(self.around.last(), Some(TagEnd::List(_))) {
            self.list(None);
        }
        self.out.push(Event::Start(Tag::Item));
        self.around.push(TagEnd::Item);
    }

    /// Ends the innermost list, item or quote that fits, with all that is in it.
    fn leave(&mut self, fits: impl Fn(&TagEnd) -> bool) {
        let Some(at) = self.around.iter().rposition(fits) else {
            return;
        };
        self.end_text();
        for end in self.around.drain(at..).rev() {
            self.out.push(Event::End(end));
        }
    }

    fn style(&mut self, name: &str, tag: Tag<'static>) {
        if self.place != Place::None {
            self.flush_space();
            self.out.push(Event::Start(tag.clone()));
        }
        self.styles.push((name.to_owned(), tag));
    }

    /// Ends bold text or the like. What began after it goes on.
    fn unstyle(&mut self, name: &str) {
        let Some(at) = self.styles.iter().rposition(|(style, _)| style == name) else {
            return;
        };
        if self.place != Place::None {
            self.out.extend(self.styles[at..].iter().rev().map(|(_, tag)| Event::End(tag.to_end())));
            self.out.extend(self.styles[at + 1..].iter().map(|(_, tag)| Event::Start(tag.clone())));
        }
        self.styles.remove(at);
    }
    fn begin_styles(&mut self) {
        self.out.extend(self.styles.iter().map(|(_, tag)| Event::Start(tag.clone())));
    }

    /// Makes sure that text can be written.
    fn begin_text(&mut self) {
        if self.place != Place::None {
            return;
        }
        if matches!(self.around.last(), Some(TagEnd::List(_))) {
            self.item();
        }
        if self.around.last() == Some(&TagEnd::Item) {
            // Another paragraph of the same item.
            if !matches!(
                self.out.last(),
                Some(Event::Start(Tag::Item) | Event::End(TagEnd::List(_) | TagEnd::CodeBlock | TagEnd::BlockQuote(_)))
            ) {
                self.out.push(Event::HardBreak);
            }
            self.place = Place::Item;
        } else {
            self.out.push(Event::Start(Tag::Paragraph));
            self.place = Place::Paragraph;
        }
        self.begin_styles();
    }

    fn end_text(&mut self) {
        (self.space, self.cell) = (false, false);
        if self.place == Place::None {
            return;
        }
        self.out.extend(self.styles.iter().rev().map(|(_, tag)| Event::End(tag.to_end())));
        // Line breaks at the end would only leave a gap.
        while matches!(self.out.last(), Some(Event::HardBreak)) {
            self.out.pop();
        }
        match self.place {
            Place::Paragraph => self.out.push(Event::End(TagEnd::Paragraph)),
            Place::Heading(level) => self.out.push(Event::End(TagEnd::Heading(level))),
            Place::Code => self.out.push(Event::End(TagEnd::CodeBlock)),
            Place::Item | Place::None => {}
        }
        self.place = Place::None;
    }

    fn close_all(&mut self) {
        self.end_text();
        self.styles.clear();
        self.code = 0;
        for end in self.around.drain(..).rev() {
            self.out.push(Event::End(end));
        }
    }

    fn line(&mut self) {
        self.space = false;
        self.out.push(Event::HardBreak);
    }
    fn flush_space(&mut self) {
        if std::mem::take(&mut self.space) && self.in_line() {
            self.push_text(" ");
        }
    }
    /// Whether there is text on the current line.
    fn in_line(&self) -> bool {
        self.place != Place::None && !matches!(self.out.last(), Some(Event::HardBreak))
    }

    fn text(&mut self, text: &str) {
        if self.place == Place::Code {
            return self.push_text(&text.replace('\r', ""));
        }
        for (i, line) in text.split('\n').enumerate() {
            if i > 0 {
                match self.place {
                    Place::None => {}
                    _ if self.lines => self.line(),
                    _ => self.space = true,
                }
            }
            // A space that must not break is no space here.
            let is_space = |c: char| c.is_ascii_whitespace();
            let words: Vec<&str> = line.split(is_space).filter(|word| !word.is_empty()).collect();
            if words.is_empty() {
                self.space |= !line.is_empty();
                continue;
            }
            let follows = self.in_line();
            self.begin_text();
            let before = match () {
                _ if !follows => "",
                _ if self.cell => " | ",
                _ if self.space || line.starts_with(is_space) => " ",
                _ => "",
            };
            self.push_text(&format!("{before}{}", words.join(" ")));
            self.cell = false;
            self.space = line.ends_with(is_space);
        }
    }

    fn push_text(&mut self, text: &str) {
        let mut text = text;
        let short;
        match text.char_indices().nth(self.left) {
            Some((end, _)) => {
                short = format!("{}…", &text[..end]);
                text = &short;
                self.left = 0;
            }
            None => self.left -= text.chars().count(),
        }
        let code = self.code > 0 && self.place != Place::Code;
        match self.out.last_mut() {
            Some(Event::Code(last)) if code => *last = format!("{last}{text}").into(),
            Some(Event::Text(last)) if !code => *last = format!("{last}{text}").into(),
            _ if code => self.out.push(Event::Code(text.to_owned().into())),
            _ => self.out.push(Event::Text(text.to_owned().into())),
        }
    }
}

/// Goes to the end of something that is not shown.
fn skip(rest: &mut &str, name: &str) {
    let mut from = *rest;
    while let Some(at) = from.find("</") {
        let inner = &from[at + 2..];
        if inner.get(..name.len()).is_some_and(|part| part.eq_ignore_ascii_case(name)) {
            *rest = inner.find('>').map_or("", |end| &inner[end + 1..]);
            return;
        }
        from = inner;
    }
    // The message may have been cut off.
    if matches!(name, "script" | "style") {
        *rest = "";
    }
}

fn heading(name: &str) -> Option<HeadingLevel> {
    let level = name.strip_prefix('h')?.parse::<usize>().ok()?;
    HeadingLevel::try_from(level).ok()
}
