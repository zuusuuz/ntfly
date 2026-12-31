//! Shows a file of this computer in the web browser. The desktop's usual way opens the program for such files instead.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// Shows the file at `address`, or else the page at `link`, on a thread of its own.
pub fn show(address: String, link: String) {
    std::thread::spawn(move || {
        let command = command().and_then(|exec| arguments(&exec, &address));
        let mut command = command.unwrap_or_else(|| vec!["xdg-open".into(), link]).into_iter();
        let mut browser = Command::new(command.next().unwrap_or_default());
        browser.args(command).env_remove("XDG_ACTIVATION_TOKEN");
        browser.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        std::os::unix::process::CommandExt::process_group(&mut browser, 0);
        // A first window stays for long, and all programs must be waited for.
        if let Ok(mut browser) = browser.spawn() {
            let _ = browser.wait();
        }
    });
}

/// How the browser that the user chose for this desktop is started, as its menu entry says.
fn command() -> Option<String> {
    let answer = |program: &str, arguments: &[&str]| {
        let output = Command::new(program).args(arguments).stderr(Stdio::null()).output().ok()?;
        let name = String::from_utf8(output.stdout).ok()?.trim().to_owned();
        name.ends_with(".desktop").then_some(name)
    };
    let name = answer("xdg-settings", &["get", "default-web-browser"])
        .or_else(|| answer("xdg-mime", &["query", "default", "x-scheme-handler/https"]))?;
    let home = env::var_os("HOME").map(PathBuf::from);
    let own = env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| Some(home?.join(".local/share")));
    let shared = env::var("XDG_DATA_DIRS").ok().filter(|dirs| !dirs.is_empty());
    let shared = shared.unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let folders = own.into_iter().chain(env::split_paths(&shared).collect::<Vec<_>>());
    folders.map(|folder| folder.join("applications").join(&name)).find_map(|entry| exec(&entry))
}

fn exec(entry: &Path) -> Option<String> {
    let text = fs::read_to_string(entry).ok()?;
    let own = text.split_once("[Desktop Entry]")?.1;
    let lines = own.lines().skip(1).take_while(|line| !line.starts_with('['));
    lines.filter_map(|line| line.split_once('=')).find(|(key, _)| key.trim() == "Exec").map(|(_, v)| v.trim().into())
}

/// The program and its arguments, or nothing if it takes no address.
fn arguments(exec: &str, address: &str) -> Option<Vec<String>> {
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
            Some(address.to_owned())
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
        let of = |exec| arguments(exec, "file:///a%20b.gif");
        assert_eq!(of("/usr/lib/firefox/firefox %u").unwrap(), ["/usr/lib/firefox/firefox", "file:///a%20b.gif"]);
        let flatpak = "/usr/bin/flatpak run --file-forwarding org.x.Y @@u %U @@";
        assert_eq!(of(flatpak).unwrap()[4..], ["@@u", "file:///a%20b.gif", "@@"]);
        let quoted = r#""/opt/My Browser/run" --name "a \\"b\\"" %i %U"#;
        assert_eq!(of(quoted).unwrap(), ["/opt/My Browser/run", "--name", "a \"b\"", "file:///a%20b.gif"]);
        assert_eq!(of("something --without"), None);
    }
}
