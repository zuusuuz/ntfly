//! Runs the real service on Windows and talks to it the way the window does.
//!
//! Needs an ntfy server, whose address is in NTFY_URL. Popups are not looked at, because Wine and
//! servers have none:
//! NTFY_URL=http://127.0.0.1:2586 cargo test -p ntflyd --test pipe -- --ignored
#![cfg(windows)]

use std::{
    env, fs,
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

use ntfly_core::{
    keyring,
    pipe::{self, Tell},
};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, ReadHalf, WriteHalf, split},
    net::windows::named_pipe::{ClientOptions, NamedPipeClient},
};

/// Stops the service when the test ends, whatever the result.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Window {
    lines: BufReader<ReadHalf<NamedPipeClient>>,
    output: WriteHalf<NamedPipeClient>,
    calls: u64,
    changes: usize,
}

impl Window {
    async fn open() -> Self {
        let name = pipe::name().unwrap();
        let start = Instant::now();
        let pipe = loop {
            match ClientOptions::new().open(&name) {
                Ok(pipe) => break pipe,
                Err(e) => assert!(start.elapsed() < Duration::from_secs(30), "no service: {e}"),
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        };
        let (input, output) = split(pipe);
        Self { lines: BufReader::new(input), output, calls: 0, changes: 0 }
    }

    async fn say(&mut self, what: Value) {
        self.output.write_all(format!("{what}\n").as_bytes()).await.unwrap();
    }

    async fn hear(&mut self) -> Tell {
        let mut line = String::new();
        let read = self.lines.read_line(&mut line);
        tokio::time::timeout(Duration::from_secs(20), read).await.expect("an answer").unwrap();
        serde_json::from_str(&line).unwrap()
    }

    async fn ask(&mut self, request: Value) -> Result<Value, String> {
        self.calls += 1;
        self.say(json!({"say": "call", "id": self.calls, "request": request})).await;
        loop {
            match self.hear().await {
                Tell::Answer { id, json } if id == self.calls => return Ok(serde_json::from_str(&json).unwrap()),
                Tell::Refusal { id, why } if id == self.calls => return Err(why),
                Tell::Changed => self.changes += 1,
                other => panic!("unexpected: {other:?}"),
            }
        }
    }

    async fn wait_for(&mut self, what: &str, request: Value, check: impl Fn(&Value) -> bool) -> Value {
        let start = Instant::now();
        loop {
            let answer = self.ask(request.clone()).await.unwrap();
            if check(&answer) {
                return answer;
            }
            assert!(start.elapsed() < Duration::from_secs(30), "timed out waiting for {what}: {answer}");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
}

#[tokio::test]
#[ignore = "needs NTFY_URL"]
async fn serves_the_window() {
    let url = env::var("NTFY_URL").expect("NTFY_URL must be the address of an ntfy server");
    let http = reqwest::Client::new();
    let mark = std::process::id();
    let topic = format!("home{mark}");
    let dir = env::temp_dir().join(format!("ntfly-test-{mark}"));
    fs::create_dir_all(dir.join("ntfly")).unwrap();
    let config = format!("[[server]]\nurl = \"{url}\"\n[[server.topic]]\nname = \"{topic}\"\n");
    fs::write(dir.join("ntfly/config.toml"), config).unwrap();
    let service = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ntflyd"));
        command.env("APPDATA", &dir).env("LOCALAPPDATA", &dir);
        command
    };

    let mut running = Running(service().spawn().unwrap());
    let mut window = Window::open().await;
    window.say(json!({"say": "window"})).await;
    let state = json!({"do": "state"});
    window.wait_for("the connection", state.clone(), |s| s["servers"][0]["problem"].is_null()).await;

    // A second copy refuses to start.
    let second = service().stderr(Stdio::piped()).output().unwrap();
    assert!(String::from_utf8_lossy(&second.stderr).contains("already running"));

    // Messages arrive, are told of, and can be sent.
    let seen = window.changes;
    let body = json!({"topic": topic, "title": "Größe", "message": "a **b** <c>", "markdown": true, "priority": 5});
    assert!(http.post(&url).body(body.to_string()).send().await.unwrap().status().is_success());
    let list = json!({"do": "messages", "server": url, "topic": topic, "limit": 9});
    let messages = window.wait_for("the message", list.clone(), |m| !m[0].is_null()).await;
    assert_eq!((&messages[0]["title"], &messages[0]["unread"]), (&json!("Größe"), &json!(true)));
    assert!(messages[0]["parts"][0]["html"].as_str().unwrap().contains("<strong>b</strong> &lt;c&gt;"));
    // It is told right after, and heard with the next answers.
    for _ in 0..50 {
        if window.changes > seen {
            break;
        }
        window.ask(state.clone()).await.unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(window.changes > seen);
    window.ask(json!({"do": "publish", "server": url, "topic": topic, "message": "from here"})).await.unwrap();
    let messages = window.wait_for("the own message", list.clone(), |m| !m[1].is_null()).await;
    assert_eq!((&messages[0]["sent"], &messages[0]["unread"]), (&json!(true), &json!(false)));

    // A picture is kept under its own name.
    let picture = b"\x89PNG\r\n\x1a\n and the rest";
    let upload = http.put(format!("{url}/{topic}")).header("Filename", "my cat.png").body(&picture[..]);
    assert!(upload.send().await.unwrap().status().is_success());
    let messages = window.wait_for("the file", list, |m| m[0]["file"]["name"] == "my cat.png").await;
    let file = json!({"do": "file", "server": url, "topic": topic, "sequence": messages[0]["sequence"]});
    let copy = PathBuf::from(window.ask(file).await.unwrap()["path"].as_str().unwrap());
    assert_eq!((fs::read(&copy).unwrap(), copy.file_name().unwrap().to_str()), (picture.to_vec(), Some("my cat.png")));

    // What is saved with Windows.
    for on in [true, false] {
        for (what, field) in [("start_at_login", "starts_at_login"), ("send_from_files", "send_from_files")] {
            window.ask(json!({"do": what, "on": on})).await.unwrap();
            assert_eq!(window.ask(state.clone()).await.unwrap()[field], on, "{what}");
        }
    }
    // Settings that were exported on Linux.
    let config =
        json!({"popups": {"sound": "file:bell.wav"}, "server": [{"url": url, "topic": [{"name": "imported"}]}]});
    let export =
        json!({"ntfly_settings": 1, "made": 1, "system": "linux", "config": config, "files": {"bell.wav": "UklGRg=="}});
    let from = dir.join("settings.json");
    fs::write(&from, export.to_string()).unwrap();
    let plan = window.ask(json!({"do": "preview_import", "from": from})).await.unwrap();
    assert_eq!(plan["topics"][0]["change"], "new");
    window.ask(json!({"do": "import", "from": from, "topics": true, "settings": true})).await.unwrap();
    let now = window.ask(state.clone()).await.unwrap();
    assert_eq!(now["servers"][0]["topics"][1]["name"], "imported");
    assert_eq!(fs::read(now["popups"]["sound"].as_str().unwrap()).unwrap(), b"RIFF");
    window.ask(json!({"do": "export", "to": from, "window": {}})).await.unwrap();
    let text = fs::read_to_string(&from).unwrap();
    assert!(text.contains("file:bell.wav") && !text.contains(r":\\"));
    window.ask(json!({"do": "export", "to": from, "window": {}, "messages": true, "attachments": true})).await.unwrap();
    let size = window.ask(json!({"do": "measure_export", "window": {}})).await.unwrap();
    let plan = window.ask(json!({"do": "preview_import", "from": from})).await.unwrap();
    assert!(
        plan["messages"] == true && plan["topics"][0]["messages"]["new"] == 0 && size["messages"].as_u64() > Some(0)
    );
    let import = json!({"do": "import", "from": from, "topics": true, "settings": true, "messages": true});
    assert_eq!(window.ask(import).await.unwrap(), Value::Null);

    let refusal = window.ask(json!({"do": "save_topic", "server": url, "topic": {"name": "a/b"}})).await;
    assert!(refusal.unwrap_err().contains("not a valid"));

    // Quitting closes the window first.
    window.say(json!({"say": "call", "id": 0, "request": {"do": "quit"}})).await;
    while !matches!(window.hear().await, Tell::Quit) {}
    drop(window);
    assert!(running.0.wait().unwrap().success());
    fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn keeps_logins() {
    let server = format!("https://test-{}.example", std::process::id());
    keyring::store(&server, "first").await.unwrap();
    keyring::store(&server, "pässword").await.unwrap();
    assert_eq!(keyring::load(&server).await.unwrap(), "pässword");
    keyring::remove(&server).await.unwrap();
    assert!(keyring::load(&server).await.is_err());
    keyring::remove(&server).await.unwrap();
}
