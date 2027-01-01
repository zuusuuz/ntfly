//! Shows a file of this computer in the web browser or in the program for its kind. The desktop's usual way opens the
//! program for such files instead, and may judge by the content what kind of file it is.

use std::{
    env, fs,
    path::PathBuf,
    process::{Command, Stdio},
};

/// Shows the file at `address`, or else the page at `link`, on a thread of its own.
pub fn show(address: String, link: String) {
    std::thread::spawn(move || {
        let command = browser().and_then(|entry| arguments(&value(&entry, "Exec")?, &address, &address));
        run(command.unwrap_or_else(|| vec!["xdg-open".into(), link]));
    });
}

/// Opens the file at `path`, whose `address` is the same, in the program for the first of these kinds that has one,
/// on a thread of its own.
pub fn open(path: String, address: String, kinds: String) {
    std::thread::spawn(move || {
        let command = |kind: &str| {
            let entry = answer("xdg-mime", &["query", "default", kind]).and_then(|name| entry(&name))?;
            // Those that need a terminal are left to the desktop, which knows one.
            let needs_terminal = value(&entry, "Terminal").is_some_and(|needs| needs == "true");
            if needs_terminal { None } else { arguments(&value(&entry, "Exec")?, &address, &path) }
        };
        if !kinds.split(' ').filter_map(command).any(run) {
            run(vec!["xdg-open".into(), path]);
        }
    });
}

/// Runs a program until it ends. Returns whether it could be started.
fn run(command: Vec<String>) -> bool {
    let mut command = command.into_iter();
    let mut program = Command::new(command.next().unwrap_or_default());
    program.args(command).env_remove("XDG_ACTIVATION_TOKEN");
    program.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    std::os::unix::process::CommandExt::process_group(&mut program, 0);
    // A first window stays for long, and all programs must be waited for.
    program.spawn().map(|mut program| program.wait()).is_ok()
}

/// The menu entry that a program of the desktop answers with.
fn answer(program: &str, arguments: &[&str]) -> Option<String> {
    let output = Command::new(program).args(arguments).stderr(Stdio::null()).output().ok()?;
    let name = String::from_utf8(output.stdout).ok()?.trim().to_owned();
    name.ends_with(".desktop").then_some(name)
}

/// The menu entry of the browser that the user chose for this desktop.
fn browser() -> Option<String> {
    let name = answer("xdg-settings", &["get", "default-web-browser"])
        .or_else(|| answer("xdg-mime", &["query", "default", "x-scheme-handler/https"]))?;
    entry(&name)
}

/// What the menu entry with this name says about its program.
fn entry(name: &str) -> Option<String> {
    let home = env::var_os("HOME").map(PathBuf::from);
    let own = env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| Some(home?.join(".local/share")));
    let shared = env::var("XDG_DATA_DIRS").ok().filter(|dirs| !dirs.is_empty());
    let shared = shared.unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let folders = own.into_iter().chain(env::split_paths(&shared).collect::<Vec<_>>());
    let text = folders.map(|folder| folder.join("applications").join(name)).find_map(|e| fs::read_to_string(e).ok())?;
    let own = text.split_once("[Desktop Entry]")?.1;
    Some(own.lines().skip(1).take_while(|line| !line.starts_with('[')).collect::<Vec<_>>().join("\n"))
}

fn value(entry: &str, key: &str) -> Option<String> {
    let mut lines = entry.lines().filter_map(|line| line.split_once('='));
    lines.find(|(name, _)| name.trim() == key).map(|(_, value)| value.trim().into())
}

/// The program and its arguments, or nothing if it takes no file. Some take addresses, others only paths.
fn arguments(exec: &str, address: &str, path: &str) -> Option<Vec<String>> {
    let mut parts = Vec::new();
    let (mut part, mut quoted, mut any) = (String::new(), false, false);
    // A backslash is written twice in such files, and matters only between quotes.
    let exec = exec.replace("\\\\", "\\");
    let mut letters = exec.chars();
    while let Some(c) = letters.next() {
        match c {
            '"' => (quoted, any) = (!quoted, true),
            '\\' if quoted => part.extend(letters.next()),
            ' ' if !quoted => {
                if any || !part.is_empty() {
                    parts.push(std::mem::take(&mut part));
                }
                any = false;
            }
            c => part.push(c),
        }
    }
    if any || !part.is_empty() {
        parts.push(part);
    }
    let mut takes = false;
    let is_code = |part: &str| part.len() == 2 && part.starts_with('%') && part != "%%";
    let filled = parts.into_iter().filter_map(|part| match part.as_str() {
        "%u" | "%U" | "%f" | "%F" => {
            takes = true;
            Some(if part.eq_ignore_ascii_case("%u") { address } else { path }.to_owned())
        }
        code if is_code(code) => None,
        _ => Some(part.replace("%%", "%")),
    });
    let filled: Vec<_> = filled.collect();
    takes.then_some(filled)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_in_the_address() {
        let of = |exec| arguments(exec, "file:///a%20b.gif", "/a b.gif");
        assert_eq!(of("/usr/lib/firefox/firefox %u").unwrap(), ["/usr/lib/firefox/firefox", "file:///a%20b.gif"]);
        let flatpak = "/usr/bin/flatpak run --file-forwarding org.x.Y @@u %U @@";
        assert_eq!(of(flatpak).unwrap()[4..], ["@@u", "file:///a%20b.gif", "@@"]);
        let quoted = r#""/opt/My Browser/run" --name "a \\"b\\"" %i %U"#;
        assert_eq!(of(quoted).unwrap(), ["/opt/My Browser/run", "--name", "a \"b\"", "file:///a%20b.gif"]);
        assert_eq!(of("gvim -f %F").unwrap(), ["gvim", "-f", "/a b.gif"]);
        assert_eq!(of("something --without"), None);
    }

    #[test]
    fn reads_menu_entries() {
        let entry = "Name=Kate\nExec = kate -b %U\nTerminal=false";
        assert_eq!(value(entry, "Exec").as_deref(), Some("kate -b %U"));
        assert_eq!(value(entry, "TryExec"), None);
    }
}
