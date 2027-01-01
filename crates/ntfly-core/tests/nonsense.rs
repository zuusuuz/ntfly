//! Messages come from anyone who knows a topic. Whatever is in one, reading it must neither crash nor take long:
//! the service would meet it again after each start.
//! NONSENSE=<number of texts> tries more than usual.

use std::time::{Duration, Instant};

use ntfly_core::{
    codes,
    message::shown_link,
    page::Page,
    render::{self, Target},
};

const PIECES: &[&str] = &[
    "<",
    ">",
    "&",
    "\"",
    "'",
    "/",
    "</",
    "/>",
    "=",
    "<!--",
    "-->",
    "<!",
    "<![CDATA[",
    "]]>",
    "<?",
    "&amp",
    "&#0;",
    "&#x110000;",
    "&#xd800;",
    "&lt;",
    "&nbsp;",
    "<b>",
    "</b>",
    "<p>",
    "</p>",
    "<div>",
    "</div>",
    "<br>",
    "<pre>",
    "</pre>",
    "<code>",
    "</code>",
    "<ul>",
    "</ul>",
    "<ol start=\"-9999999999999\">",
    "<li>",
    "</li>",
    "<table>",
    "<tr>",
    "<td colspan=99999>",
    "</td>",
    "</table>",
    "<h1>",
    "</h6>",
    "<blockquote>",
    "</blockquote>",
    "<a href=\"",
    "<a href='https://a.example/'>",
    "</a>",
    "<img src=x alt=",
    "<style>",
    "</style>",
    "<script>",
    "</script>",
    "<title>",
    "<html>",
    "<body>",
    "</html>",
    "<hr>",
    "*",
    "**",
    "_",
    "~~",
    "`",
    "```",
    "```\n",
    "\n",
    "\n\n",
    "\r\n",
    "\t",
    " ",
    "    ",
    "> ",
    "- ",
    "1. ",
    "# ",
    "---\n",
    "===\n",
    "|",
    "|-|-|\n",
    "[",
    "](",
    ")",
    "![",
    "[a]: ",
    "https://a.example",
    "\\",
    "\0",
    "\u{202e}",
    "🍝",
    "e\u{301}",
    "code 123456",
];

/// The same numbers each time, so that what fails once fails again.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % sides as u64) as usize
    }
}

fn read(text: &str) {
    for markdown in [false, true] {
        for target in [Target::Plain, Target::Markup] {
            render::body(text, markdown, target);
        }
        Page::new(text, markdown);
    }
    render::words(text);
    codes::find(text, text);
    shown_link(text);
}

#[test]
fn survives_nonsense() {
    let count = std::env::var("NONSENSE").map_or(3000, |n| n.parse().unwrap());
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    for _ in 0..count {
        let text: String = (0..=dice.roll(40)).map(|_| PIECES[dice.roll(PIECES.len())]).collect();
        let result = std::panic::catch_unwind(|| read(&text));
        assert!(result.is_ok(), "{text:?}");
    }
}

/// As long as messages get where the owner of the server allows ten times the usual.
#[test]
fn is_not_held_up() {
    for (i, piece) in PIECES.iter().enumerate() {
        for other in [piece, PIECES[(i * 7 + 3) % PIECES.len()], "a"] {
            let text = [piece, other].concat().repeat(40_000 / (piece.len() + other.len()));
            let start = Instant::now();
            read(&text);
            let took = start.elapsed();
            assert!(took < Duration::from_secs(3), "{piece:?} {other:?}: {took:?}");
        }
    }
}
