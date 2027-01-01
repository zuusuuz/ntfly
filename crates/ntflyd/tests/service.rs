//! Runs the real service against a real ntfy server and a stand-in for the
//! desktop's notification service.
//!
//! Needs a D-Bus session of its own and the ntfy server program:
//! NTFY_BIN=/path/to/ntfy dbus-run-session -- cargo test -p ntflyd -- --ignored

#![cfg(unix)]

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use serde_json::json;
use zbus::{OwnedVariant, interface, object_server::SignalEmitter};

/// There is only one service on a bus.
static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Clone, Debug)]
struct Popup {
    id: u32,
    replaces: u32,
    summary: String,
    body: String,
    actions: Vec<String>,
    urgency: u8,
    image: Option<String>,
    files: Vec<String>,
    timeout: i32,
}

#[derive(Default)]
struct Log {
    popups: Vec<Popup>,
    closed: Vec<u32>,
    /// Shows large previews of files, as KDE does.
    previews: bool,
}

struct Desktop(Arc<Mutex<Log>>);

#[interface(name = "org.freedesktop.Notifications")]
impl Desktop {
    fn get_capabilities(&self) -> Vec<String> {
        let previews = self.0.lock().unwrap().previews.then_some("x-kde-urls");
        ["body", "body-markup", "body-hyperlinks", "actions"].into_iter().chain(previews).map(String::from).collect()
    }

    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        _app: String,
        replaces: u32,
        _icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        hints: HashMap<String, OwnedVariant>,
        timeout: i32,
    ) -> u32 {
        let mut log = self.0.lock().unwrap();
        let id = if replaces > 0 { replaces } else { log.popups.len() as u32 + 1 };
        let urgency = u8::try_from(hints["urgency"].try_clone().unwrap()).unwrap();
        let image = hints.get("image-path").map(|path| path.try_clone().unwrap().try_into().unwrap());
        let files = hints.get("x-kde-urls").map(|files| files.try_clone().unwrap().try_into().unwrap());
        log.popups.push(Popup {
            id,
            replaces,
            summary,
            body,
            actions,
            urgency,
            image,
            files: files.unwrap_or_default(),
            timeout,
        });
        id
    }

    fn close_notification(&self, id: u32) {
        self.0.lock().unwrap().closed.push(id);
    }

    #[zbus(signal)]
    async fn action_invoked(emitter: &SignalEmitter<'_>, id: u32, action_key: &str) -> zbus::Result<()>;
}

/// Stops a program when the test ends, whatever the result.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Setup {
    dir: PathBuf,
    url: String,
    http: reqwest::Client,
    log: Arc<Mutex<Log>>,
}

impl Setup {
    fn new() -> Self {
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        Self {
            dir: std::env::temp_dir().join(format!("ntfly-test-{port}")),
            url: format!("http://127.0.0.1:{port}"),
            http: reqwest::Client::new(),
            log: Arc::default(),
        }
    }

    /// Stands in for the desktop's notification service.
    async fn desktop(&self) -> zbus::Connection {
        zbus::connection::Builder::session()
            .name("org.freedesktop.Notifications")
            .serve_at("/org/freedesktop/Notifications", Desktop(self.log.clone()))
            .build()
            .await
            .unwrap()
    }

    async fn popup_named(&self, summary: &str) -> Popup {
        let find = async || self.log.lock().unwrap().popups.iter().find(|p| p.summary == summary).cloned();
        wait_for(summary, find).await
    }

    async fn start_ntfy(&self, more: &[&str]) -> Running {
        let program = std::env::var("NTFY_BIN").expect("NTFY_BIN must name the ntfy server program");
        let child = Command::new(program)
            .args(["serve", "--listen-http", self.url.strip_prefix("http://").unwrap(), "--base-url", &self.url])
            // By default, 60 requests are the most in a short time.
            .args(["--visitor-request-limit-burst", "1000"])
            .arg("--cache-file")
            .arg(self.dir.join("cache.db"))
            .arg("--attachment-cache-dir")
            .arg(self.dir.join("attachments"))
            .args(more)
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let running = Running(child);
        let health = format!("{}/v1/health", self.url);
        wait_for("ntfy to start", async || self.http.get(&health).send().await.ok()).await;
        running
    }

    fn service(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ntflyd"));
        command.env("XDG_CONFIG_HOME", &self.dir).env("XDG_DATA_HOME", &self.dir);
        // Files "from elsewhere" come from this computer here, which is out of bounds otherwise.
        command.env("NTFLY_TEST_HOME", "1");
        command
    }

    async fn publish(&self, message: serde_json::Value) -> String {
        let response = self.http.post(&self.url).body(message.to_string()).send().await.unwrap();
        assert!(response.status().is_success());
        let reply: serde_json::Value = serde_json::from_slice(&response.bytes().await.unwrap()).unwrap();
        reply["id"].as_str().unwrap().to_owned()
    }

    async fn popup(&self, number: usize) -> Popup {
        wait_for("a popup", async || self.log.lock().unwrap().popups.get(number).cloned()).await
    }

    fn popup_count(&self) -> usize {
        self.log.lock().unwrap().popups.len()
    }

    async fn wait_closed(&self, id: u32) {
        wait_for("a popup to close", async || self.log.lock().unwrap().closed.contains(&id).then_some(())).await;
    }
}

async fn wait_for<T>(what: &str, mut check: impl AsyncFnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(value) = check().await {
            return value;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "timed out waiting for {what}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn write_config(dir: &Path, url: &str) {
    fs::create_dir_all(dir.join("ntfly")).unwrap();
    let config = format!(
        "[[server]]\nurl = \"{url}\"\n\
         [[server.topic]]\nname = \"home\"\n\
         [[server.topic]]\nname = \"quiet\"\nmuted = true\n\
         [[server.topic]]\nname = \"picky\"\nmin_priority = 4\n"
    );
    fs::write(dir.join("ntfly/config.toml"), config).unwrap();
}

#[tokio::test]
#[ignore = "needs NTFY_BIN and a D-Bus session"]
async fn shows_updates_and_survives_a_restart() {
    let _alone = ONE_AT_A_TIME.lock().await;
    let setup = Setup::new();
    write_config(&setup.dir, &setup.url);
    let bus = setup.desktop().await;

    let ntfy = setup.start_ntfy(&[]).await;
    setup.publish(json!({"topic": "home", "message": "from before"})).await;
    let service = Running(setup.service().spawn().unwrap());

    // Live messages arrive only after the service has connected, so repeat until one does.
    wait_for("the connection", async || {
        setup.publish(json!({"topic": "home", "message": "ready?", "sequence_id": "probe"})).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        (setup.popup_count() > 0).then_some(())
    })
    .await;
    let old = setup.log.lock().unwrap().popups.iter().any(|p| p.body.contains("from before"));
    assert!(!old, "messages from before the first start must not pop up");

    // A second copy refuses to start.
    let second = setup.service().output().unwrap();
    assert!(String::from_utf8_lossy(&second.stderr).contains("already running"));

    // Markdown, tags, priority and buttons.
    let base = setup.popup_count();
    let clicked = format!("{}/clicked", setup.url);
    let first = setup
        .publish(json!({
            "topic": "home", "title": "Disk", "message": "Only **6%** free <now>", "markdown": true,
            "tags": ["warning", "nas"], "priority": 5, "click": "file:///etc/passwd",
            "actions": [
                {"action": "http", "label": "Clean", "url": clicked, "body": "cleaned", "clear": true},
                {"action": "view", "label": "Bad", "url": "file:///etc/passwd"}
            ]
        }))
        .await;
    let popup = setup.popup(base).await;
    assert_eq!(popup.summary, "⚠️ Disk");
    assert_eq!(popup.body, "Only <b>6%</b> free &lt;now&gt;\nTags: nas");
    assert_eq!((popup.urgency, popup.replaces), (2, 0));
    assert_eq!(
        popup.actions,
        ["default", "Open", "0", "Clean", "snooze", "Snooze"],
        "unsafe links must not become buttons"
    );

    // An update replaces the popup.
    setup
        .publish(json!({
            "topic": "home", "message": "Fixed", "sequence_id": first,
            "actions": [{"action": "http", "label": "Ack", "url": clicked, "body": "cleaned", "clear": true}]
        }))
        .await;
    let updated = setup.popup(base + 1).await;
    assert_eq!((updated.replaces, updated.body.as_str()), (popup.id, "Fixed"));

    // Pressing the button sends the request, then dismisses the popup.
    let emitter = SignalEmitter::new(&bus, "/org/freedesktop/Notifications").unwrap();
    Desktop::action_invoked(&emitter, popup.id, "0").await.unwrap();
    setup.wait_closed(popup.id).await;
    let reply = setup.http.get(format!("{clicked}/json?poll=1")).send().await.unwrap();
    assert!(String::from_utf8_lossy(&reply.bytes().await.unwrap()).contains("cleaned"));

    // Deleting on the server closes the popup.
    let base = setup.popup_count();
    let gone = setup.publish(json!({"topic": "home", "message": "short-lived"})).await;
    let popup = setup.popup(base).await;
    setup.http.delete(format!("{}/home/{gone}", setup.url)).send().await.unwrap();
    setup.wait_closed(popup.id).await;

    // Muted and low-priority messages stay quiet. The last one proves that the others were handled.
    let base = setup.popup_count();
    setup.publish(json!({"topic": "quiet", "message": "no", "priority": 5})).await;
    setup.publish(json!({"topic": "picky", "message": "no"})).await;
    setup.publish(json!({"topic": "picky", "message": "yes", "priority": 4})).await;
    assert_eq!(setup.popup(base).await.body, "yes");

    // What the window asks for. An own message comes back once, already read and without a popup.
    let base = setup.popup_count();
    let ask = async |request: serde_json::Value| -> zbus::Result<serde_json::Value> {
        let (name, path) = ("io.github.zuusuuz.Ntfly", "/io/github/zuusuuz/Ntfly");
        let request = request.to_string();
        let reply = bus.call_method(Some(name), path, Some("io.github.zuusuuz.Ntfly1"), "Call", &request).await?;
        Ok(serde_json::from_str(&reply.body().deserialize::<String>()?).unwrap())
    };
    let updates = async || ask(json!({"do": "state"})).await.unwrap()["updates"].clone();
    assert_eq!(updates().await, json!({"check": true, "latest": "", "checked": 0}));
    ask(json!({"do": "save_updates", "check": false})).await.unwrap();
    assert_eq!(updates().await["check"], false);
    let log = json!({"do": "state"});
    assert_eq!(ask(log.clone()).await.unwrap()["log"], json!({"on": false, "file": null}));
    ask(json!({"do": "save_log", "on": true})).await.unwrap();
    let list = async |topic: &str, search: &str| {
        ask(json!({"do": "messages", "server": setup.url, "topic": topic, "search": search, "limit": 50}))
            .await
            .unwrap()
    };
    let unread = async || ask(json!({"do": "state"})).await.unwrap()["servers"][0]["topics"][0]["unread"].clone();
    ask(json!({"do": "mark_read", "server": setup.url, "topic": "home"})).await.unwrap();
    let message = json!({"do": "publish", "server": setup.url, "topic": "home", "title": "Grüße",
        "message": "from *here*", "tags": ["tada", "own"], "priority": 4});
    ask(message).await.unwrap();
    let sent = wait_for("the own message", async || list("home", "HERE").await.get(0).cloned()).await;
    assert_eq!((&sent["icons"], &sent["title"]), (&json!("🎉"), &json!("Grüße")));
    assert_eq!(sent["parts"][0]["html"], "<p>from <em>here</em></p>\n");
    assert_eq!((&sent["sent"], &sent["unread"], &sent["tags"]), (&json!(true), &json!(false), &json!(["own"])));
    assert_eq!(unread().await, 0);

    // A refusal by the server is explained.
    let bad = json!({"do": "publish", "server": setup.url, "topic": "home", "message": "x", "delay": "gibberish"});
    let refusal = ask(bad).await.unwrap_err().to_string();
    assert!(refusal.contains("the server refused it"), "{refusal}");

    // Subscribing to a topic brings its messages. Leaving it removes them.
    setup.publish(json!({"topic": "later", "message": "already there"})).await;
    ask(json!({"do": "save_topic", "server": setup.url, "topic": {"name": "later", "display_name": "Later on"}}))
        .await
        .unwrap();
    wait_for("the new topic", async || list("later", "").await.get(0).cloned()).await;
    assert!(ask(json!({"do": "save_topic", "server": setup.url, "topic": {"name": "a/b"}})).await.is_err());
    let config = fs::read_to_string(setup.dir.join("ntfly/config.toml")).unwrap();
    assert!(config.contains("later") && !config.contains("a/b"));
    let names = async || {
        let state = ask(json!({"do": "state"})).await.unwrap();
        state["servers"][0]["topics"].as_array().unwrap().iter().map(|t| t["name"].clone()).collect::<Vec<_>>()
    };
    let last = names().await.len() - 1;
    assert_eq!(names().await[last], "later");
    ask(json!({"do": "order_topics", "server": setup.url, "topics": ["later"]})).await.unwrap();
    assert_eq!(names().await[0], "later");
    ask(json!({"do": "remove_topic", "server": setup.url, "topic": "later"})).await.unwrap();
    assert_eq!(list("later", "").await, json!([]));
    wait_for("the reconnection", async || {
        ask(json!({"do": "state"})).await.unwrap()["servers"][0]["problem"].is_null().then_some(())
    })
    .await;
    assert_eq!(setup.popup_count(), base);

    // A picture is kept here, and only if it really is one. A picture elsewhere waits for the user.
    let image = async |sequence: &serde_json::Value| {
        ask(json!({"do": "file", "server": setup.url, "topic": "quiet", "sequence": sequence})).await
    };
    let newest = async |name: &str| {
        wait_for("the file", async || list("quiet", "").await.get(0).filter(|m| m["file"]["name"] == name).cloned())
            .await
    };
    let upload = async |name: &str, body: &'static [u8]| {
        let request = setup.http.put(format!("{}/quiet", setup.url)).header("Filename", name);
        assert!(request.body(body).send().await.unwrap().status().is_success());
        newest(name).await
    };
    const PICTURE: &[u8] = b"\x89PNG\r\n\x1a\n and the rest";
    let picture = upload("cat.png", PICTURE).await;
    assert_eq!((&picture["parts"], &picture["file"]["media"]), (&json!([]), &json!("image")));
    let copy = image(&picture["sequence"]).await.unwrap();
    assert_eq!(copy["moves"], false);
    let copy = PathBuf::from(copy["path"].as_str().unwrap());
    assert_eq!(fs::read(&copy).unwrap(), PICTURE);
    let fake = upload("fake.png", b"<svg onload='bad()'></svg>").await;
    assert_eq!(fake["file"]["on_server"], true);
    // ntfy looks at the content as well, so this may not even be offered as a picture.
    assert!(image(&fake["sequence"]).await.is_err());
    setup
        .publish(json!({"topic": "quiet", "message": "x", "attach": "http://127.0.0.1:9/a.gif", "filename": "a.gif"}))
        .await;
    let elsewhere = newest("a.gif").await;
    assert_eq!((&elsewhere["file"]["on_server"], &elsewhere["file"]["media"]), (&json!(false), &json!("image")));
    let refusal = image(&elsewhere["sequence"]).await.unwrap_err().to_string();
    assert!(refusal.contains("another server"), "{refusal}");

    // All topics together, and deleting.
    let all = async || ask(json!({"do": "messages", "limit": 100})).await.unwrap().as_array().unwrap().clone();
    let topics: Vec<_> = all().await.iter().map(|m| m["topic"].as_str().unwrap().to_owned()).collect();
    assert!(topics.contains(&"home".into()) && topics.contains(&"quiet".into()));
    let delete = json!({"do": "delete", "server": setup.url, "topic": "quiet", "sequence": picture["sequence"]});
    ask(delete).await.unwrap();
    assert!(copy.exists() && all().await.len() == topics.len() - 1);
    let before = list("quiet", "").await.as_array().unwrap().len();
    let deletion = ask(json!({"do": "delete", "server": setup.url, "topic": "quiet"})).await.unwrap();
    assert_eq!(list("quiet", "").await, json!([]));
    ask(json!({"do": "restore", "server": setup.url, "topic": "quiet", "deletion": deletion})).await.unwrap();
    assert_eq!(list("quiet", "").await.as_array().unwrap().len(), before);
    let deleted = ask(json!({"do": "messages", "limit": 9, "deleted": true})).await.unwrap();
    assert_eq!((deleted.as_array().unwrap().len(), &deleted[0]["file"]["name"]), (1, &json!("cat.png")));
    ask(json!({"do": "purge"})).await.unwrap();
    assert!(!copy.exists() && ask(json!({"do": "state"})).await.unwrap()["deleted"] == 0);

    // A test pops up although it comes from here and its topic is muted.
    let base = setup.popup_count();
    let topic = json!({"name": "quiet", "muted": true});
    ask(json!({"do": "publish", "server": setup.url, "topic": "quiet", "message": "test", "test": true}))
        .await
        .unwrap();
    assert_eq!(setup.popup(base).await.body, "test");
    // A new name keeps the messages.
    let count = list("quiet", "").await.as_array().unwrap().len();
    let rename =
        json!({"do": "save_topic", "server": setup.url, "was": "quiet", "topic": {"name": "calm", "muted": true}});
    ask(rename).await.unwrap();
    assert_eq!(list("calm", "").await.as_array().unwrap().len(), count);
    let taken = json!({"do": "save_topic", "server": setup.url, "was": "home", "topic": {"name": "calm"}});
    assert!(ask(taken).await.unwrap_err().to_string().contains("already have"));
    ask(json!({"do": "save_topic", "server": setup.url, "was": "calm", "topic": topic})).await.unwrap();
    wait_for("the reconnection", async || {
        ask(json!({"do": "state"})).await.unwrap()["servers"][0]["problem"].is_null().then_some(())
    })
    .await;
    ask(json!({"do": "mark_read"})).await.unwrap();
    let state = ask(json!({"do": "state"})).await.unwrap();
    assert!(state["servers"][0]["topics"].as_array().unwrap().iter().all(|t| t["unread"] == 0));
    assert_eq!(state["version"], ntfly_core::VERSION);

    // The server tells its limits to anyone. These are the defaults of ntfy.
    let limits = ask(json!({"do": "limits", "url": setup.url})).await.unwrap();
    assert_eq!((&limits["file_size"], &limits["file_expiry"]), (&json!(15 * 1024 * 1024), &json!(3 * 60 * 60)));
    assert!(limits["messages"].as_u64().unwrap() > 0, "{limits}");
    assert!(limits["messages_total"].as_u64() > limits["messages"].as_u64(), "{limits}");
    // Sending counts, and nothing that arrives does.
    ask(json!({"do": "publish", "server": setup.url, "topic": "home", "message": "Count me"})).await.unwrap();
    let after = ask(json!({"do": "limits", "url": setup.url})).await.unwrap();
    assert_eq!(after["messages"].as_u64().unwrap(), limits["messages"].as_u64().unwrap() + 1);

    // Rules decide by words, and quiet hours by the clock. The last popup proves that the others were handled.
    let base = setup.popup_count();
    let rules = json!([{"words": "boring", "do": "mute"}, {"words": "fire, smoke", "do": "always"},
        {"words": "dull", "do": "highlight", "color": "#123456"}]);
    ask(json!({"do": "save_rules", "rules": rules})).await.unwrap();
    setup.publish(json!({"topic": "home", "message": "Boring, dull"})).await;
    setup.publish(json!({"topic": "quiet", "message": "Smoke!"})).await;
    assert_eq!(setup.popup(base).await.body, "Smoke!");
    assert_eq!(unread().await, 0);
    assert_eq!(list("home", "").await[0]["highlight"], "#123456");
    let quiet = |on| json!({"do": "save_quiet", "quiet": {"on": on, "from": "00:00", "to": "23:59", "priority": 5}});
    ask(quiet(true)).await.unwrap();
    setup.publish(json!({"topic": "home", "message": "sleep well"})).await;
    setup.publish(json!({"topic": "home", "message": "wake up", "priority": 5})).await;
    let popup = setup.popup(base + 1).await;
    assert_eq!((popup.body.as_str(), popup.image), ("wake up", None));
    // A week without hours holds back the same, and one that is always on nothing.
    let week = |on| {
        let day = json!({"on": on, "from": "00:00", "to": "00:00"});
        json!({"do": "save_quiet", "quiet": {"on": true, "priority": 5, "weekly": true, "week": vec![day; 7]}})
    };
    ask(week(false)).await.unwrap();
    setup.publish(json!({"topic": "home", "message": "not today"})).await;
    setup.publish(json!({"topic": "home", "message": "still urgent", "priority": 5})).await;
    assert_eq!(setup.popup(base + 2).await.body, "still urgent");
    ask(week(true)).await.unwrap();
    setup.publish(json!({"topic": "home", "message": "at work"})).await;
    assert_eq!(setup.popup(base + 3).await.body, "at work");
    ask(quiet(false)).await.unwrap();
    // A highlighted message has the rule's colour in its popup too.
    setup.publish(json!({"topic": "home", "message": "A dull day"})).await;
    let image = setup.popup(base + 4).await.image.unwrap();
    assert!(image.ends_with("/highlights/123456.png"), "{image}");
    let picture = fs::read(image).unwrap();
    assert!(picture.starts_with(b"\x89PNG") && picture.windows(3).any(|color| color == [0x12, 0x34, 0x56]));
    // One rule can do all of it, for a message that would show no popup in a muted topic.
    let rule = json!({"words": "power", "do": "highlight", "color": "#123456", "popup": true, "sticky": true});
    let more: Vec<_> = rules.as_array().unwrap().iter().cloned().chain([rule]).collect();
    ask(json!({"do": "save_rules", "rules": more})).await.unwrap();
    setup.publish(json!({"topic": "quiet", "message": "Line power fail"})).await;
    let popup = setup.popup(base + 5).await;
    assert_eq!((popup.body.as_str(), popup.timeout), ("Line power fail", 0));
    assert!(popup.image.unwrap().ends_with("/highlights/123456.png"));
    assert_eq!(list("quiet", "").await[0]["highlight"], "#123456");
    ask(json!({"do": "save_rules", "rules": rules})).await.unwrap();
    ask(json!({"do": "mark_read"})).await.unwrap();

    // A picture is in the popup, large where the desktop can do that.
    let base = setup.popup_count();
    let send = async |name: &str| {
        let request = setup.http.put(format!("{}/home?message=Look", setup.url)).header("Filename", name);
        assert!(request.body(PICTURE).send().await.unwrap().status().is_success());
    };
    send("my cat.png").await;
    let popup = setup.popup(base).await;
    let image = popup.image.unwrap();
    assert_eq!((popup.body.as_str(), fs::read(&image).unwrap().as_slice()), ("Look", PICTURE));
    assert!(image.ends_with("/my cat.png") && popup.files.is_empty(), "{image}");
    setup.log.lock().unwrap().previews = true;
    send("my dog.png").await;
    let popup = setup.popup(base + 1).await;
    assert_eq!(popup.image, None);
    assert!(popup.files.len() == 1 && popup.files[0].starts_with("file:///"), "{:?}", popup.files);
    assert!(popup.files[0].ends_with("/my%20dog.png"), "{:?}", popup.files);

    // Without a text, the picture speaks for itself. A clip is not fetched, and its name says little.
    let send_plain = async |name: &str, content: &'static [u8], priority: &str| {
        let request = setup.http.put(format!("{}/home", setup.url)).header("Filename", name);
        let request = request.header("Priority", priority).body(content);
        assert!(request.send().await.unwrap().status().is_success());
    };
    let base = base + 2;
    for (i, (name, content, priority, body, timeout)) in [
        ("a-very-long-name.png", PICTURE, "4", "", -1),
        ("another-long-name.png", PICTURE, "5", "", 0),
        ("clip-20261231.mp4", b"\0\0\0\x20ftypisom\0\0\0\0", "3", "Video", -1),
        ("report.pdf", b"%PDF-1.7", "3", "Attachment: report.pdf", -1),
    ]
    .into_iter()
    .enumerate()
    {
        send_plain(name, content, priority).await;
        let popup = setup.popup(base + i).await;
        assert_eq!((popup.body.as_str(), popup.timeout), (body, timeout), "{name}");
    }
    let base = base + 2;

    // A GIF without a text says nothing of its own, neither here nor in other apps. One from before that,
    // which ntfy gave a word, does not show it, and the same word by the user stays.
    let gif = json!({"url": "https://media1.giphy.com/media/a/giphy.gif", "name": "Happy “Café” GIF by A & B "});
    let old = json!({"topic": "home", "attach": gif["url"], "filename": gif["name"], "markdown": true});
    let base = base + 2;
    for (i, (text, body, shown)) in [
        (Some(""), "GIF", 0),
        (None, "GIF", 0),
        (Some("triggered"), "triggered\nGIF", 1),
        (Some("**Hi**"), "<b>Hi</b>\nGIF", 1),
    ]
    .into_iter()
    .enumerate()
    {
        match text {
            Some(text) => {
                let request = json!({"do": "publish", "server": setup.url, "topic": "home", "message": text, "attach": gif, "test": true});
                ask(request).await.unwrap();
            }
            None => drop(setup.publish(old.clone()).await),
        }
        assert_eq!(setup.popup(base + i).await.body, body, "{text:?}");
        let newest = list("home", "").await[0].clone();
        assert_eq!(newest["parts"].as_array().unwrap().len(), shown, "{newest}");
        assert!(text.is_some() || newest["brief"] == "A file", "{newest}");
        let sent = setup.http.get(format!("{}/home/json?poll=1&since=latest", setup.url)).send().await.unwrap();
        let sent: serde_json::Value = serde_json::from_slice(&sent.bytes().await.unwrap()).unwrap();
        let name = sent["attachment"]["name"].as_str().unwrap();
        let for_others = match text {
            Some("") => format!("You received a file: {name}"),
            text => text.unwrap_or("triggered").to_owned(),
        };
        assert_eq!(sent["message"], for_others);
    }
    let base = base + 2;

    // One from another server only if the user wants that, and a popup does not wait long for it.
    let slow = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/a.gif", slow.local_addr().unwrap());
    let link = |message: &str| json!({"topic": "home", "message": message, "attach": address, "filename": "a.gif"});
    let start = Instant::now();
    setup.publish(link("not wanted")).await;
    assert_eq!(setup.popup(base + 2).await.body, "not wanted\nAttachment: a.gif");
    assert!(start.elapsed() < Duration::from_secs(2));
    // A topic can allow it for itself.
    let allow = |on| json!({"do": "save_topic", "server": setup.url, "topic": {"name": "home", "always_pictures": on}});
    ask(allow(true)).await.unwrap();
    let poster = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let at = poster.local_addr().unwrap();
    std::thread::spawn(move || {
        use std::io::{Read, Write};
        for visitor in poster.incoming() {
            let mut visitor = visitor.unwrap();
            let _ = visitor.read(&mut [0; 2000]).unwrap();
            let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", PICTURE.len());
            visitor.write_all(&[head.as_bytes(), PICTURE].concat()).unwrap();
        }
    });
    let poster = format!("http://{at}/poster.png");
    setup.publish(json!({"topic": "home", "message": "a film", "attach": poster})).await;
    let popup = setup.popup(base + 3).await;
    assert_eq!(popup.body, "a film");
    assert!(popup.image.is_some() || !popup.files.is_empty(), "{popup:?}");
    ask(allow(false)).await.unwrap();
    let base = base + 1;
    ask(json!({"do": "save_popups", "popups": {"elsewhere": true}})).await.unwrap();
    let gone = setup.publish(link("gone")).await;
    setup.http.delete(format!("{}/home/{gone}", setup.url)).send().await.unwrap();
    let start = Instant::now();
    setup.publish(link("too slow")).await;
    setup.publish(json!({"topic": "home", "message": "in the meantime"})).await;
    assert_eq!(setup.popup(base + 3).await.body, "in the meantime");
    assert_eq!(setup.popup(base + 4).await.body, "too slow\nAttachment: a.gif");
    assert!((3..8).contains(&start.elapsed().as_secs()), "{:?}", start.elapsed());
    // Documents are fetched to be opened, if they are what they say. Scripts get a name that cannot run.
    for (i, (name, content, opens)) in [
        ("notes.txt", &b"Milk\nBread"[..], Some("notes.txt")),
        ("program.txt", b"MZ\x90\0\x03\0\0\0\x04\0\0\0", None),
        ("list.bat", b"del everything", Some("list.bat.txt")),
        ("setup.exe", b"MZ\x90\0\x03\0\0\0\x04\0\0\0", None),
    ]
    .into_iter()
    .enumerate()
    {
        send_plain(name, content, "3").await;
        setup.popup(base + 5 + i).await;
        let m = list("home", "").await[0].clone();
        assert_eq!((&m["file"]["name"], &m["file"]["opens"]), (&json!(name), &json!(name != "setup.exe")));
        let place = json!({"server": setup.url, "topic": "home", "sequence": m["sequence"], "anywhere": true});
        let request = |what: &str, more: serde_json::Value| {
            let mut request = place.clone();
            request["do"] = json!(what);
            request.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            request
        };
        let copy = ask(request("file", json!({}))).await;
        assert_eq!(copy.is_ok(), opens.is_some(), "{name}: {copy:?}");
        if let Ok(copy) = copy {
            let copy = Path::new(copy["path"].as_str().unwrap());
            assert_eq!(
                (copy.file_name().unwrap(), fs::read(copy).unwrap()),
                (opens.unwrap().as_ref(), content.to_vec())
            );
        }
        // The user may write to what they saved, unlike to our copy.
        let to = setup.dir.join(name);
        ask(request("save_file", json!({"to": to}))).await.unwrap();
        assert!(fs::read(&to).unwrap() == content && !fs::metadata(&to).unwrap().permissions().readonly());
    }
    ask(json!({"do": "save_popups", "popups": {}})).await.unwrap();
    ask(json!({"do": "mark_read"})).await.unwrap();
    let base = setup.popup_count();

    // A locked topic tells nothing without the PIN, wherever one asks.
    let lock = |locked| json!({"do": "save_topic", "server": setup.url, "topic": {"name": "home", "locked": locked}});
    assert!(ask(lock(true)).await.unwrap_err().to_string().contains("PIN"));
    let (salt, pin, wrong) = ("5".repeat(32), "a".repeat(64), "b".repeat(64));
    ask(json!({"do": "set_pin", "salt": salt, "proof": pin})).await.unwrap();
    ask(lock(true)).await.unwrap();
    setup
        .publish(json!({"topic": "home", "title": "Secret", "message": "a dull code 123456", "click": clicked,
        "actions": [{"action": "view", "label": "Secret too", "url": clicked}]}))
        .await;
    let popup = setup.popup(base).await;
    assert_eq!((popup.summary.as_str(), popup.body.as_str()), ("home", "Notification received. Unlock to view."));
    assert_eq!(popup.actions, ["default", "Open", "pin", "Enter PIN", "snooze", "Snooze"]);
    assert_eq!(popup.image, None, "the colour of a rule must not tell that its words are in the message");
    send("secret.png").await;
    let popup = setup.popup(base + 1).await;
    assert_eq!((popup.body.as_str(), popup.image), ("Notification received. Unlock to view.", None));
    assert!(popup.files.is_empty());
    assert_eq!(list("home", "Secret").await[0]["title"], "Secret");
    let secret = list("home", "Secret").await[0]["sequence"].clone();
    ask(json!({"do": "lock"})).await.unwrap();
    let state = ask(json!({"do": "state"})).await.unwrap();
    assert_eq!(state["servers"][0]["topics"][0]["closed"], true);
    assert_eq!((&state["lock"]["pin"], &state["lock"]["open"]), (&json!(true), &json!(false)));
    assert!(!state.to_string().contains(&pin));
    for request in [
        json!({"do": "messages", "topic": "home", "limit": 9}),
        json!({"do": "messages", "topic": "home", "limit": 9, "deleted": true}),
        json!({"do": "messages", "topic": "home", "limit": 9, "pinned": true}),
        json!({"do": "file", "topic": "home", "sequence": secret}),
        json!({"do": "save_file", "topic": "home", "sequence": secret, "to": "/tmp/no"}),
        json!({"do": "act", "topic": "home", "sequence": secret, "index": 0}),
        json!({"do": "delete", "topic": "home"}),
        json!({"do": "remove_topic", "topic": "home"}),
        json!({"do": "save_topic", "topic": {"name": "home"}}),
        json!({"do": "save_topic", "was": "home", "topic": {"name": "elsewhere"}}),
        json!({"do": "remove_server", "url": setup.url}),
        json!({"do": "save_lock", "lock": {"after": 0}}),
        json!({"do": "set_pin", "salt": salt, "proof": wrong}),
    ] {
        let mut request = request;
        request["server"] = json!(setup.url);
        assert!(ask(request.clone()).await.is_err(), "{request}");
    }
    assert!(all().await.iter().all(|m| m["topic"] != "home"));
    assert_eq!(ask(json!({"do": "find", "search": "Secret", "limit": 9})).await.unwrap(), json!([]));
    assert!(ask(json!({"do": "unlock", "proof": wrong})).await.unwrap_err().to_string().contains("wrong"));
    ask(json!({"do": "stay_unlocked"})).await.unwrap();
    assert!(ask(json!({"do": "messages", "server": setup.url, "topic": "home", "limit": 9})).await.is_err());
    // A topic that is on screen gets no popups, but not while it is locked.
    let base = setup.popup_count();
    ask(json!({"do": "viewing", "at": [setup.url, "home"]})).await.unwrap();
    setup.publish(json!({"topic": "home", "message": "hidden"})).await;
    assert_eq!(setup.popup(base).await.body, "Notification received. Unlock to view.");
    ask(json!({"do": "unlock", "proof": pin})).await.unwrap();
    assert_eq!(list("home", "").await[0]["brief"], "hidden");
    ask(json!({"do": "delete", "server": setup.url, "topic": "quiet"})).await.unwrap();
    // A forgotten PIN costs the messages of locked topics, but no others.
    let others = all().await.iter().filter(|m| m["topic"] != "home").count();
    ask(json!({"do": "lock"})).await.unwrap();
    ask(json!({"do": "reset_pin"})).await.unwrap();
    let state = ask(json!({"do": "state"})).await.unwrap();
    assert_eq!((&state["lock"]["pin"], &state["servers"][0]["topics"][0]["closed"]), (&json!(false), &json!(false)));
    assert_eq!((list("home", "").await, all().await.len()), (json!([]), others));
    ask(json!({"do": "mark_read"})).await.unwrap();

    // Settings and topics go to a file and come back, but nothing changes before the user says so.
    let file = setup.dir.join("export.json");
    let state = async || ask(json!({"do": "state"})).await.unwrap();
    let before = state().await;
    let left_out = ask(json!({"do": "export", "to": file, "window": {"theme": "darkly"}})).await.unwrap();
    assert_eq!(left_out, json!([]));
    let messages = all().await.len();
    ask(json!({"do": "remove_topic", "server": setup.url, "topic": "picky"})).await.unwrap();
    ask(json!({"do": "save_rules", "rules": []})).await.unwrap();
    let changed = state().await;
    let plan = ask(json!({"do": "preview_import", "from": file})).await.unwrap();
    let new: Vec<_> = plan["topics"].as_array().unwrap().iter().filter(|t| t["change"] == "new").collect();
    assert_eq!((new.len(), &new[0]["name"]), (1, &json!("picky")), "{plan}");
    assert_eq!((&plan["rules"], &plan["window"]["theme"]), (&json!(3), &json!("darkly")));
    assert_eq!(state().await["rules"], changed["rules"]);
    ask(json!({"do": "import", "from": file, "topics": true, "settings": true})).await.unwrap();
    let after = state().await;
    let names = |state: &serde_json::Value| {
        let topics = state["servers"][0]["topics"].as_array().unwrap().iter();
        let mut names: Vec<_> = topics.map(|t| (t["name"].to_string(), t["min_priority"].to_string())).collect();
        names.sort();
        names
    };
    assert_eq!((names(&after), &after["rules"]), (names(&before), &before["rules"]));
    // The messages of the new topic come from the server again.
    wait_for("the topic's messages", async || (all().await.len() == messages).then_some(())).await;
    assert!(
        ask(json!({"do": "import", "from": setup.dir.join("ntfly/config.toml"), "topics": true, "settings": true}))
            .await
            .is_err()
    );

    // The messages go along if the user wants that, with their pictures, but never those of locked topics.
    send("my bird.png").await;
    let bird = wait_for("the picture", async || {
        list("home", "").await.get(0).filter(|m| m["file"]["name"] == "my bird.png").cloned()
    })
    .await;
    let bird_file = json!({"do": "file", "server": setup.url, "topic": "home", "sequence": bird["sequence"]});
    let copy = PathBuf::from(ask(bird_file.clone()).await.unwrap()["path"].as_str().unwrap());
    let pin_it = json!({"do": "pin", "server": setup.url, "topic": "home", "sequence": bird["sequence"], "on": true});
    ask(pin_it).await.unwrap();
    setup.publish(json!({"topic": "picky", "message": "for my eyes only"})).await;
    wait_for("the message", async || list("picky", "my eyes").await.get(0).cloned()).await;
    ask(json!({"do": "set_pin", "salt": salt, "proof": pin})).await.unwrap();
    ask(json!({"do": "save_topic", "server": setup.url, "topic": {"name": "picky", "locked": true}})).await.unwrap();
    ask(json!({"do": "mark_read"})).await.unwrap();
    let (full, text) = (setup.dir.join("full.json"), setup.dir.join("text.json"));
    for (to, attachments) in [(&full, true), (&text, false)] {
        ask(json!({"do": "export", "to": to, "window": {}, "messages": true, "attachments": attachments}))
            .await
            .unwrap();
    }
    let size = ask(json!({"do": "measure_export", "window": {}})).await.unwrap();
    let sum = |names: &[&str]| names.iter().map(|name| size[name].as_u64().unwrap()).sum::<u64>();
    let length = |path: &Path| fs::metadata(path).unwrap().len();
    assert!(length(&text).abs_diff(sum(&["settings", "messages_size"])) < 200, "{size}");
    assert!(length(&full).abs_diff(sum(&["settings", "messages_size", "files_size"])) < 2000, "{size}");
    assert!(size["files"].as_u64() > Some(0) && length(&full) > length(&text));
    let written = fs::read_to_string(&full).unwrap();
    assert!(written.contains("my bird.png") && !written.contains("for my eyes only"));
    assert!(!fs::read_to_string(&file).unwrap().contains("Boring, dull"));

    let home = async || {
        let messages = list("home", "").await;
        let plain = |m: &serde_json::Value| (m["sequence"].clone(), m["html"].clone(), m["pinned"].clone());
        messages.as_array().unwrap().iter().map(plain).collect::<Vec<_>>()
    };
    let before = home().await;
    for sequence in [&json!(null), &bird["sequence"]] {
        let at = json!({"do": "delete", "server": setup.url, "topic": "home", "sequence": sequence});
        ask(at).await.unwrap();
    }
    ask(json!({"do": "purge"})).await.unwrap();
    assert!(home().await.is_empty() && !copy.exists());
    let plan = ask(json!({"do": "preview_import", "from": full})).await.unwrap();
    let count =
        |name: &str| plan["topics"].as_array().unwrap().iter().find(|t| t["name"] == name).unwrap()["messages"].clone();
    assert_eq!((&count("home")["new"], &count("home")["old"]), (&json!(before.len()), &json!(0)), "{plan}");
    assert!(plan["messages"] == true && count("home")["files"].as_u64() > Some(0) && count("quiet")["new"] == 0);
    assert!(home().await.is_empty(), "a preview changed something");
    let popups = setup.popup_count();
    let import = json!({"do": "import", "from": full, "topics": false, "settings": false, "messages": true});
    for _ in 0..2 {
        assert_eq!(ask(import.clone()).await.unwrap(), json!(null));
        assert_eq!(home().await, before);
    }
    let copy = ask(bird_file).await.unwrap();
    assert_eq!(fs::read(copy["path"].as_str().unwrap()).unwrap(), PICTURE);
    assert_eq!((unread().await, setup.popup_count()), (json!(0), popups));
    let plan = ask(json!({"do": "preview_import", "from": full})).await.unwrap();
    assert!(
        plan["topics"].as_array().unwrap().iter().all(|t| t["messages"]["new"] == 0 && t["messages"]["files"] == 0)
    );
    // A damaged file changes nothing.
    fs::write(&full, &written[..written.len() - 50]).unwrap();
    assert!(ask(import).await.unwrap_err().to_string().contains("damaged"));
    ask(json!({"do": "remove_pin", "proof": pin})).await.unwrap();

    // An import can change locked topics, so it needs the PIN.
    ask(json!({"do": "set_pin", "salt": salt, "proof": pin})).await.unwrap();
    ask(json!({"do": "lock"})).await.unwrap();
    let import = json!({"do": "import", "from": file, "topics": true, "settings": true});
    assert!(ask(import).await.unwrap_err().to_string().contains("PIN"));
    ask(json!({"do": "remove_pin", "proof": pin})).await.unwrap();
    ask(json!({"do": "save_rules", "rules": []})).await.unwrap();
    wait_for("the reconnection", async || state().await["servers"][0]["problem"].is_null().then_some(())).await;
    ask(json!({"do": "mark_read"})).await.unwrap();
    let base = setup.popup_count();

    // The server restarts. A message sent meanwhile is shown once, and nothing is shown twice.
    tokio::time::sleep(Duration::from_millis(1500)).await; // ntfy writes its cache in batches
    drop(ntfy);
    let _ntfy = setup.start_ntfy(&[]).await;
    setup.publish(json!({"topic": "home", "message": "while away"})).await;
    assert_eq!(setup.popup(base).await.body, "while away");
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(setup.popup_count(), base + 1);

    // The log tells what happened, but nothing that is private.
    let log = ask(log).await.unwrap()["log"].clone();
    assert_eq!(log["on"], true);
    let log = PathBuf::from(log["file"].as_str().unwrap());
    let text = fs::read_to_string(&log).unwrap();
    let parts = [
        "log turned on",
        "message in server 1 topic 1, priority 3, showing a popup",
        "was sent from here",
        "server 1 is not connected",
        "server 1 is connected",
        "the window asked for Publish: the server refused it",
    ];
    for part in parts {
        assert!(text.contains(part), "{part}\n{text}");
    }
    let host = setup.url.split_once("://").unwrap().1;
    for part in [host, "home", "picky", "later", "Later on", "while away", "Grüße", "gibberish", &pin] {
        assert!(!text.contains(part), "{part}\n{text}");
    }
    ask(json!({"do": "save_log", "on": false})).await.unwrap();
    ask(json!({"do": "delete_log"})).await.unwrap();
    assert!(!log.exists());

    drop(service);
    fs::remove_dir_all(&setup.dir).unwrap();
}

#[tokio::test]
#[ignore = "needs NTFY_BIN and a D-Bus session"]
async fn goes_on_and_says_so_when_something_is_wrong() {
    let _alone = ONE_AT_A_TIME.lock().await;
    let setup = Setup::new();
    let _bus = setup.desktop().await;
    let files = setup.dir.join("ntfly");
    fs::create_dir_all(&files).unwrap();
    // A setting of a later version, and a history that no longer is one.
    let config = format!(
        "future = 1\n[[server]]\nurl = \"{}\"\n[[server.topic]]\nname = \"home\"\n[[server.topic]]\nname = \"secret\"\n",
        setup.url
    );
    fs::write(files.join("config.toml"), &config).unwrap();
    fs::write(files.join("history.db"), "not a database".repeat(100)).unwrap();
    let users = setup.dir.join("users.db");
    let users = users.to_str().unwrap();
    let _ntfy = setup.start_ntfy(&["--auth-file", users, "--cache-duration", "1h"]).await;
    let server_config = setup.dir.join("server.yml");
    fs::write(&server_config, format!("auth-file: {users}\n")).unwrap();
    let denied = Command::new(std::env::var("NTFY_BIN").unwrap())
        .args(["access", "--config", server_config.to_str().unwrap(), "everyone", "secret", "deny"])
        .output()
        .unwrap();
    assert!(denied.status.success(), "{denied:?}");

    let mut service = Running(setup.service().spawn().unwrap());
    setup.popup_named("Ntfly had a problem with its settings").await;
    setup.popup_named("Ntfly had a problem with its history").await;
    let kept = |start: &str| {
        let names = fs::read_dir(&files).unwrap().map(|file| file.unwrap().file_name().into_string().unwrap());
        names.filter(|name| name.starts_with(start)).count()
    };
    assert_eq!((kept("config.damaged-"), kept("history.damaged-")), (1, 1));

    // A topic that may not be read does not keep the others from working.
    setup.popup_named("No access to secret").await;
    let arrives = async |text: &str| {
        wait_for(text, async || {
            setup.publish(json!({"topic": "home", "message": text, "sequence_id": text.replace(' ', "-")})).await;
            tokio::time::sleep(Duration::from_millis(300)).await;
            setup.log.lock().unwrap().popups.iter().any(|p| p.body == text).then_some(())
        })
        .await;
    };
    arrives("still works").await;

    // After a crash it starts again, as the same process, and brings what came in between.
    let pid = service.0.id().to_string();
    assert!(Command::new("kill").args(["-SEGV", &pid]).status().unwrap().success());
    setup.publish(json!({"topic": "home", "message": "during the crash"})).await;
    wait_for("the message from during the crash", async || {
        setup.log.lock().unwrap().popups.iter().any(|p| p.body == "during the crash").then_some(())
    })
    .await;
    arrives("works again").await;
    assert!(service.0.try_wait().unwrap().is_none());

    // It was away for longer than the server keeps messages.
    assert!(Command::new("kill").arg(&pid).status().unwrap().success());
    assert!(service.0.wait().unwrap().success());
    assert!(setup.log.lock().unwrap().popups.iter().all(|p| p.summary != "Messages may be missing"));
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    let store = ntfly_core::store::Store::open(&files.join("history.db")).unwrap();
    assert!(store.contact(&setup.url).unwrap().is_some_and(|time| now - time < 30));
    store.set_contact(&setup.url, now - 3 * 60 * 60).unwrap();
    drop(store);
    let _service = Running(setup.service().spawn().unwrap());
    let warning = setup.popup_named("Messages may be missing").await;
    assert!(warning.body.contains("only keeps messages for 1 hour"), "{}", warning.body);
    let _ = fs::remove_dir_all(&setup.dir);
}
