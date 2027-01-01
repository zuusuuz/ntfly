//! Finds login codes in messages, such as "123 456 is your verification code".

use crate::render::words;

/// Words that name a code by themselves.
const CERTAIN: &[&str] = &[
    "otp",
    "totp",
    "2fa",
    "mfa",
    "passcode",
    "einmalcode",
    "sicherheitscode",
    "bestätigungscode",
    "verifizierungscode",
];
const CODE: &[&str] = &["code", "pin", "código", "codice"];
/// With one of these anywhere, a code is for logging in.
const LOGIN: &[&str] = &[
    "2",
    "authenticate",
    "authentication",
    "authenticator",
    "confirm",
    "confirmation",
    "login",
    "onetime",
    "security",
    "sign",
    "signin",
    "log",
    "verification",
    "verify",
    "verifying",
];
/// Kinds of codes that are something else, by the word before.
const OTHER: &[&str] = &[
    "area", "bar", "color", "colour", "country", "coupon", "dial", "discount", "error", "event", "exit", "gift",
    "http", "post", "postal", "product", "promo", "qr", "reason", "response", "result", "return", "source", "status",
    "tracking", "voucher", "with", "zip",
];
/// How far apart a code and the word for it may be, in bytes.
const NEAR: usize = 80;

/// Messages with codes are short. Looking through long ones would take ever longer.
const MOST: usize = 5000;

struct Word<'a> {
    text: &'a str,
    start: usize,
    end: usize,
}

/// The code in a message that somebody has to type to log in, without spaces or dashes between its digits.
pub fn find(title: &str, message: &str) -> Option<String> {
    let text = format!("{title}\n{}", words(message));
    let text: String = text.chars().filter(|c| !"*_`~".contains(*c)).take(MOST).collect();
    let mut words: Vec<Word> = Vec::new();
    for (start, c) in text.char_indices().filter(|(_, c)| c.is_alphanumeric()) {
        let end = start + c.len_utf8();
        match words.last_mut().filter(|word| word.end == start) {
            Some(word) => {
                word.end = end;
                word.text = &text[word.start..end];
            }
            None => words.push(Word { text: &text[start..end], start, end }),
        }
    }
    let lower: Vec<String> = words.iter().map(|word| word.text.to_lowercase()).collect();
    let is = |list: &[&str], i: usize| lower.get(i).is_some_and(|word| list.contains(&word.as_str()));
    let for_login = (0..words.len()).any(|i| is(LOGIN, i));
    let names: Vec<usize> = (0..words.len())
        .filter(|&i| {
            let follows = |list: &[&str]| i > 0 && is(list, i - 1);
            // "Your code", "code is" and "code:" are enough, "the code works" is not.
            let points = follows(&["your"]) || is(&["is"], i + 1) || text[words[i].end..].starts_with(':');
            is(CERTAIN, i) || is(CODE, i) && !follows(OTHER) && (for_login || points)
        })
        .collect();

    let mut best: Option<(usize, String)> = None;
    for i in 0..words.len() {
        for &name in &names {
            let Some(code) = code_at(&text, &words, i) else { continue };
            let (after, gap) = if i > name {
                (true, words[i].start - words[name].end)
            } else {
                (false, words[name].start.saturating_sub(words[i].end))
            };
            // Letters and years are codes only right where one is expected.
            let odd =
                code.contains(|c: char| c.is_alphabetic()) || code.len() == 4 && ["19", "20"].contains(&&code[..2]);
            if i == name || gap > NEAR || odd && (!after || gap > 20) {
                continue;
            }
            // Right after its name is the usual place.
            let far = if after { gap } else { gap + 10 };
            if best.as_ref().is_none_or(|(least, _)| far < *least) {
                best = Some((far, code));
            }
        }
    }
    best.map(|(_, code)| code)
}

/// The code that starts with this word, if it looks like one.
fn code_at(text: &str, words: &[Word], i: usize) -> Option<String> {
    let digits = |word: &Word| word.text.bytes().all(|b| b.is_ascii_digit());
    let between = |a: usize, b: usize| Some(&text[words.get(a)?.end..words.get(b)?.start]);
    let word = &words[i];
    let joined = |i: usize| {
        i > 0 && digits(&words[i - 1]) && matches!(between(i - 1, i), Some("." | "," | ":" | "/" | "-" | " "))
    };
    let goes_on = |i: usize| {
        words.get(i + 1).is_some_and(digits) && matches!(between(i, i + 1), Some("." | "," | ":" | "/" | "-" | " "))
    };
    if digits(word) {
        // Amounts, phone numbers and the numbers of orders.
        if joined(i) || text[..word.start].ends_with(['$', '€', '£', '#', '+']) {
            return None;
        }
        let pair = words.get(i + 1).filter(|next| {
            digits(next)
                && next.text.len() == word.text.len()
                && matches!(between(i, i + 1), Some(" " | "-"))
                && !goes_on(i + 1)
        });
        if let Some(next) = pair.filter(|_| (3..=4).contains(&word.text.len())) {
            return Some(format!("{}{}", word.text, next.text));
        }
        let end = &text[word.end..];
        let is_amount = end.starts_with(['%', '€', '°']) || goes_on(i);
        return ((4..=8).contains(&word.text.len()) && !is_amount).then(|| word.text.to_owned());
    }
    let mixed = word.text.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_uppercase())
        && word.text.bytes().filter(u8::is_ascii_digit).count() >= 1;
    (mixed && (5..=10).contains(&word.text.len())).then(|| word.text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_codes() {
        for (code, text) in [
            ("123456", "Your verification code is 123456"),
            ("123456", "Your code: **123 456**. It expires in 10 minutes."),
            ("123456", "G-123456 is your Google verification code."),
            ("482913", "482913 is your login code. Never share it, not even with us. Call +61 7 5550 1234 for help."),
            ("7788", "PIN: 7788"),
            ("55512345", "Use OTP 5551-2345 to pay $1,200.00 to ACME"),
            ("2031", "Your security code is 2031, sent 2026-12-29 at 14:20:31"),
            ("7XK2PQ", "Enter this code to sign in: 7XK2PQ"),
            ("904113", "Dein Einmalcode lautet 904113"),
            ("345678", "2FA\n345678"),
        ] {
            assert_eq!(find("", text).as_deref(), Some(code), "{text}");
        }
        assert_eq!(find("Login code", "`998877`").as_deref(), Some("998877"));
    }

    #[test]
    fn leaves_other_numbers_alone() {
        for text in [
            "Backup finished: 482913 files, 48200 MB",
            "Process ended with error code 4004",
            "The build finished with code 1370, see log 123456",
            "Parcel 12345678 is on its way, post code 4000",
            "Your order #123456 has shipped. Discount code SAVE10",
            "The code review is on 2026-12-29",
            "Verification of backup 20261229 is complete",
            "It is 1234 days since the last login",
            "Your code will arrive soon",
            "Door opened at 12:3456",
        ] {
            assert_eq!(find("", text), None, "{text}");
        }
    }
}
