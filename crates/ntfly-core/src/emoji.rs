//! The tag names ntfy shows as icons, taken from the ntfy web app's list.

/// `name<TAB>icon<TAB>group` lines, in the order a picker shows them. Kept as text so that it costs no heap memory.
const TABLE: &str = include_str!("../data/emoji.tsv");

/// Every tag name with its icon and group.
pub fn all() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    TABLE.lines().filter_map(|line| {
        let mut parts = line.split('\t');
        Some((parts.next()?, parts.next()?, parts.next()?))
    })
}

/// The icon for a tag, if ntfy has one.
pub fn lookup(tag: &str) -> Option<&'static str> {
    all().find(|(name, ..)| *name == tag).map(|(_, icon, _)| icon)
}

/// Splits tags into icons and the remaining plain tags, the way ntfy displays them.
pub fn split(tags: &[String]) -> (Vec<&'static str>, Vec<&str>) {
    let (mut icons, mut plain) = (Vec::new(), Vec::new());
    for tag in tags {
        match lookup(tag) {
            Some(icon) => icons.push(icon),
            None => plain.push(tag.as_str()),
        }
    }
    (icons, plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_icons_by_any_alias() {
        assert_eq!(lookup("tada"), Some("🎉"));
        assert_eq!(lookup("+1"), Some("👍"));
        assert_eq!(lookup("thumbsup"), Some("👍"));
        assert_eq!(lookup("backup"), None);
        assert_eq!(all().count(), 1855);
    }

    #[test]
    fn keeps_plain_tags() {
        let tags = ["warning".to_owned(), "home".to_owned()];
        assert_eq!(split(&tags), (vec!["⚠️"], vec!["home"]));
    }
}
