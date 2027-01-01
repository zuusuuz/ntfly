//! One connection to one ntfy server, kept open for as long as the service runs.

use std::{cell::Cell, fs, path::Path, rc::Rc, time::Duration};

use anyhow::{Context, Result, anyhow, bail};
use futures_util::StreamExt;
use ntfly_core::{
    api::{Account, AccountTopic, Limits, Publish},
    config::{Auth, Server},
    keyring, log,
    message::{EMPTY, Event, Message, is_safe_link},
};
use reqwest::{
    Certificate, Client, Identity, Method, RequestBuilder, Response, StatusCode, Upgraded, header, redirect,
};
use tokio_tungstenite::{
    WebSocketStream,
    tungstenite::{
        Message as Frame,
        handshake::{client::generate_key, derive_accept_key},
        protocol::{Role, WebSocketConfig},
    },
};

use crate::app::{App, Status, now};

/// Servers send a keepalive every 45 seconds by default. Silence for longer
/// than two of them means that the connection is gone.
const SILENCE: Duration = Duration::from_secs(100);
const GREETING: Duration = Duration::from_secs(30);
const FIRST_RETRY: Duration = Duration::from_secs(1);
const LAST_RETRY: Duration = Duration::from_secs(120);
/// How often to ask again for topics that the server has refused.
const ASK_AGAIN: Duration = Duration::from_secs(15 * 60);
/// Far above any real message, and low enough to protect our memory.
const MAX_LINE: usize = 1024 * 1024;
/// Accounts with many topics have the longest answers.
const MAX_ANSWER: usize = 4 * 1024 * 1024;
/// So much of what was missed is held in memory at once.
const MAX_MISSED: usize = 8 * 1024 * 1024;
/// What access tokens made by this app are called in the list on the server.
const TOKEN_LABEL: &str = "Ntfly";

pub async fn run(app: Rc<App>, server: Rc<Server>) {
    let mut wait = FIRST_RETRY;
    loop {
        let mut connected = false;
        let result = tokio::select! {
            result = connect(&app, &server, &mut connected) => result,
            () = app.resumed.notified() => Err(anyhow!("reconnecting after sleep")),
            // Not a problem, so nobody has to hear of it.
            () = regained(&app, &server) => continue,
        };
        app.save_contact(&server.url);
        let error = match result {
            Ok(()) => "the server closed the connection".to_owned(),
            Err(e) => format!("{e:#}"),
        };
        eprintln!("ntflyd: {}: {error}", server.url);
        log::problem(&format!("{} is not connected", log::place(&server.url, "")), &error);
        app.set_status(&server.url, Status::Offline(error)).await;
        if connected {
            wait = FIRST_RETRY;
        }
        // Spread retries out, so that a restarted server is not hit by everyone at once.
        tokio::select! {
            () = tokio::time::sleep(wait.mul_f32(0.75 + fastrand::f32() / 2.0)) => wait = (wait * 2).min(LAST_RETRY),
            () = app.resumed.notified() => wait = FIRST_RETRY,
        }
    }
}

/// Waits until the server lets the user read one of the topics that it refused.
async fn regained(app: &App, server: &Server) {
    loop {
        tokio::time::sleep(ASK_AGAIN).await;
        let refused = app.refused(&server.url);
        if refused.is_empty() {
            continue;
        }
        // All of this is over before the next try, and needs no memory meanwhile.
        let Ok(session) = Session::new(server).await else { continue };
        for topic in &refused {
            if session.may_read(topic).await.is_ok_and(|may| may) {
                return;
            }
        }
    }
}

async fn connect(app: &Rc<App>, server: &Server, connected: &mut bool) -> Result<()> {
    let mut session = Some(Session::new(server).await?);
    let mut names: Vec<&str> = server.topics.iter().map(|t| t.name.as_str()).collect();
    let alive = app.contact(&server.url);
    let opening = async {
        let session = session.as_ref().expect("still there");
        let mut live = match session.listen(&names.join(",")).await {
            // One topic is enough for the server to refuse all of them, so go on with the others.
            Err(e) if e.is::<Refused>() && names.len() > 1 => {
                let all = names.len();
                let mut allowed = Vec::new();
                for &topic in &names {
                    if session.may_read(topic).await? {
                        allowed.push(topic);
                    }
                }
                if allowed.is_empty() || allowed.len() == all {
                    return Err(e);
                }
                names = allowed;
                session.listen(&names.join(",")).await?
            }
            live => live?,
        };
        let first = live.next(&alive).await?.context("the server closed the connection")?;
        anyhow::Ok((live, first))
    };
    // ntfy greets every listener at once. When that does not get through, a proxy
    // is collecting the stream instead of passing it on.
    let (mut live, first) = tokio::time::timeout(GREETING, opening)
        .await
        .map_err(|_| anyhow!("no answer; if a proxy is in front of ntfy, turn on its WebSocket support"))??;

    let mut next = Some(first);
    while let Some(message) = next {
        if message.event == Event::Open {
            // Fetch what was missed only once the live stream is open: nothing can
            // fall in between, and anything seen twice is ignored by its id.
            // It is not needed after that, and holds all certificate authorities of the system.
            if let Some(session) = session.take() {
                let refused = server.topics.iter().map(|t| &t.name).filter(|name| !names.contains(&name.as_str()));
                app.set_refused(&server.url, refused.cloned().collect()).await;
                for topic in &names {
                    catch_up(app, server, &session, topic).await?;
                }
            }
            *connected = true;
            log::note(format!("{} is connected, topics: {}", log::place(&server.url, ""), names.len()));
            app.set_status(&server.url, Status::Online).await;
            app.clone().look_for_gap(server);
        } else {
            app.receive(&server.url, &message).await?;
        }
        next = live.next(&alive).await?;
    }
    Ok(())
}

async fn catch_up(app: &Rc<App>, server: &Server, session: &Session<'_>, topic: &str) -> Result<()> {
    let cursor = app.cursor(&server.url, topic)?;
    let since = cursor.filter(|&t| t > 0).map_or("all".to_owned(), |t| t.to_string());
    let mut lines = Lines::new(session.get(&format!("{topic}/json?poll=1&since={since}")).await?);
    let mut missed = Vec::new();
    let mut size = 0;
    while let Some(message) = lines.next().await? {
        missed.push(message);
        if lines.read - size > MAX_MISSED {
            size = lines.read;
            app.receive_missed(&server.url, topic, &std::mem::take(&mut missed), cursor.is_none()).await?;
        }
    }
    app.receive_missed(&server.url, topic, &missed, cursor.is_none()).await
}

/// Whether the server gives messages to nobody, or not to this user.
#[derive(Debug)]
struct Refused;

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("not allowed to read these topics; the server may need a login")
    }
}

impl std::error::Error for Refused {}

/// Sends a message. Returns it the way the server accepted it.
pub async fn publish(server: &Server, p: &Publish) -> Result<Message> {
    let session = Session::new(server).await?;
    let response = match &p.file {
        None => {
            let mut body = serde_json::json!({
                "topic": p.topic, "title": p.title, "message": p.message, "tags": p.tags, "markdown": true,
            });
            if p.priority > 0 {
                body["priority"] = p.priority.into();
            }
            if !p.delay.is_empty() {
                body["delay"] = p.delay.as_str().into();
            }
            if let Some(link) = &p.attach {
                if !is_safe_link(&link.url) {
                    bail!("this kind of link is not allowed");
                }
                body["attach"] = link.url.as_str().into();
                body["filename"] = link.name.as_str().into();
                match p.message.trim() {
                    // ntfy writes "triggered" into a message without a text. With a space, it names the file instead.
                    "" => body["message"] = " ".into(),
                    // Tells a word that the user wrote from the one by ntfy, see Message::text.
                    EMPTY => body["markdown"] = false.into(),
                    _ => {}
                }
            }
            session.request(Method::POST, "").body(body.to_string()).send().await
        }
        Some(path) => {
            // The file is the body, so everything else goes into the address.
            let file = tokio::fs::File::open(path).await.with_context(|| format!("cannot read {}", path.display()))?;
            let size = file.metadata().await?.len();
            let tags = p.tags.join(",");
            let priority = if p.priority > 0 { p.priority.to_string() } else { String::new() };
            let mut query = vec![("filename", file_name(path)), ("markdown", "yes")];
            query.extend(
                [
                    ("title", p.title.as_str()),
                    ("message", &p.message),
                    ("tags", &tags),
                    ("priority", &priority),
                    ("delay", &p.delay),
                ]
                .into_iter()
                .filter(|(_, value)| !value.is_empty()),
            );
            let request = session.request(Method::PUT, &p.topic).query(&query);
            request.header(header::CONTENT_LENGTH, size).body(file).send().await
        }
    }
    .map_err(reqwest::Error::without_url)?;

    let status = response.status();
    let answer = read(response).await?;
    if !status.is_success() {
        // ntfy explains its refusals, for example a file that is too large.
        let reason = serde_json::from_slice::<serde_json::Value>(&answer).ok();
        if let Some(reason) = reason.as_ref().and_then(|r| r["error"].as_str()) {
            bail!("the server refused it: {reason}");
        }
        check(status, StatusCode::OK)?;
    }
    parse(&answer)
}

/// Tries a login. Returns the server and the secret to keep, which is an access token wherever
/// the server gives one out: unlike a password, it opens nothing else and can be taken back alone.
pub async fn sign_in(mut server: Server, secret: String) -> Result<(Server, String, Account)> {
    let session = Session::with_secret(&server, Some(secret.clone()))?;
    let account = session.account().await?;
    if server.auth == Auth::Token {
        return Ok((server, secret, account));
    }
    let request = session.request(Method::POST, "v1/account/token");
    let made = request.body(serde_json::json!({ "label": TOKEN_LABEL, "expires": 0 }).to_string()).send().await;
    let token = match made {
        Ok(answer) if answer.status().is_success() => {
            let answer: serde_json::Value = serde_json::from_slice(&read(answer).await?)?;
            answer["token"].as_str().map(str::to_owned)
        }
        _ => None,
    };
    let Some(token) = token else { return Ok((server, secret, account)) };
    server.auth = Auth::Token;
    Ok((server, token, account))
}

/// Takes back the access token that [`sign_in`] made. One that the user made stays.
pub async fn sign_out(server: &Server) -> Result<()> {
    if server.auth != Auth::Token {
        return Ok(());
    }
    let session = Session::new(server).await?;
    let account = session.account_json().await?;
    let ours = account["tokens"].as_array().is_some_and(|tokens| {
        tokens.iter().any(|t| t["token"].as_str() == session.secret.as_deref() && t["label"] == TOKEN_LABEL)
    });
    if ours {
        let response = session.request(Method::DELETE, "v1/account/token").send().await;
        check(response.map_err(reqwest::Error::without_url)?.status(), StatusCode::OK)?;
    }
    Ok(())
}

/// What the server knows about the user who is signed in.
pub async fn account(server: &Server) -> Result<Account> {
    Session::new(server).await?.account().await
}

/// What the server allows. It answers without a login as well.
pub async fn limits(server: &Server) -> Result<Limits> {
    let answer = Session::new(server).await?.account_json().await?;
    if !answer["limits"].is_object() {
        bail!("the server does not tell them");
    }
    let (limit, used) = (|name: &str| answer["limits"][name].as_u64(), |name: &str| answer["stats"][name].as_u64());
    Ok(Limits {
        file_size: limit("attachment_file_size"),
        file_expiry: limit("attachment_expiry_duration"),
        message_expiry: limit("messages_expiry_duration"),
        files: used("attachment_total_size"),
        files_total: limit("attachment_total_size"),
        bandwidth: limit("attachment_bandwidth"),
        messages: used("messages"),
        // Without a limit, it is 0.
        messages_total: limit("messages").filter(|total| *total > 0),
        resets_at: used("reset_at").filter(|time| *time > 0),
    })
}

/// Asks for a file that the server keeps.
pub async fn download(server: &Server, path: &str) -> Result<Response> {
    let session = Session::new(server).await?;
    let response = session.request(Method::GET, path).send().await.map_err(reqwest::Error::without_url)?;
    if response.status() == StatusCode::NOT_FOUND {
        bail!("the server no longer has it");
    }
    check(response.status(), StatusCode::OK)?;
    Ok(response)
}

/// The whole answer, if it has a reasonable size.
async fn read(mut response: Response) -> Result<Vec<u8>> {
    let mut answer = Vec::new();
    while let Some(part) = response.chunk().await.map_err(reqwest::Error::without_url)? {
        answer.extend_from_slice(&part);
        if answer.len() > MAX_ANSWER {
            bail!("the server sent too much");
        }
    }
    Ok(answer)
}

pub fn file_name(path: &Path) -> &str {
    path.file_name().and_then(|name| name.to_str()).unwrap_or("file")
}

struct Session<'a> {
    client: Client,
    server: &'a Server,
    secret: Option<String>,
}

impl<'a> Session<'a> {
    async fn new(server: &'a Server) -> Result<Self> {
        let secret = match server.auth {
            Auth::None => None,
            _ => Some(keyring::load(&server.url).await?),
        };
        Self::with_secret(server, secret)
    }

    fn with_secret(server: &'a Server, secret: Option<String>) -> Result<Self> {
        let mut builder = Client::builder()
            .user_agent(concat!("ntfly/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(20))
            .read_timeout(SILENCE)
            .pool_max_idle_per_host(1)
            // WebSockets start as an HTTP/1.1 request.
            .http1_only()
            // A redirect could carry a login to another place. The address should be the real one.
            .redirect(redirect::Policy::none());
        if let Some(path) = &server.ca_file {
            let pem = fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
            builder = builder.tls_certs_merge(Certificate::from_pem_bundle(&pem)?);
        }
        if let Some(path) = &server.client_cert {
            let pem = fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
            builder = builder.identity(Identity::from_pem(&pem)?);
        }
        Ok(Self { client: builder.build()?, server, secret })
    }

    fn request(&self, method: Method, path: &str) -> RequestBuilder {
        let request = self.client.request(method, format!("{}/{path}", self.server.url));
        match (&self.secret, self.server.auth) {
            (Some(token), Auth::Token) => request.bearer_auth(token),
            (Some(password), _) => {
                request.basic_auth(self.server.username.as_deref().unwrap_or_default(), Some(password))
            }
            (None, _) => request,
        }
    }

    async fn account_json(&self) -> Result<serde_json::Value> {
        let response = self.request(Method::GET, "v1/account").timeout(GREETING).send().await;
        let response = response.map_err(reqwest::Error::without_url)?;
        if response.status() == StatusCode::UNAUTHORIZED {
            bail!("the server does not know this login");
        }
        check(response.status(), StatusCode::OK)?;
        let answer = read(response).await?;
        serde_json::from_slice(&answer).context("this does not look like an ntfy server")
    }

    async fn account(&self) -> Result<Account> {
        let answer = self.account_json().await?;
        // Servers without users let everyone in, whatever the login.
        let username = answer["username"].as_str().filter(|name| *name != "*");
        let username = username.context("this server has no user accounts, so it needs no login")?.to_owned();
        let number = |group: &str, name: &str| answer[group][name].as_u64().unwrap_or(0);
        let topics = answer["subscriptions"].as_array().map(Vec::as_slice).unwrap_or_default().iter();
        Ok(Account {
            username,
            tier: answer["tier"]["name"].as_str().map(str::to_owned),
            messages: number("stats", "messages"),
            messages_limit: number("limits", "messages"),
            files: number("stats", "attachment_total_size"),
            files_limit: number("limits", "attachment_total_size"),
            topics: topics
                .filter(|t| t["base_url"].as_str().map(|url| url.trim_end_matches('/')) == Some(&self.server.url))
                .filter_map(|t| {
                    Some(AccountTopic {
                        name: t["topic"].as_str()?.to_owned(),
                        display_name: t["display_name"].as_str().unwrap_or_default().to_owned(),
                    })
                })
                .collect(),
        })
    }

    /// Whether the user may read a topic.
    async fn may_read(&self, topic: &str) -> Result<bool> {
        let response = self.request(Method::GET, &format!("{topic}/auth")).send().await;
        match response.map_err(reqwest::Error::without_url)?.status() {
            StatusCode::FORBIDDEN => Ok(false),
            status => check(status, StatusCode::OK).map(|()| true),
        }
    }

    async fn get(&self, path: &str) -> Result<Response> {
        let response = self.request(Method::GET, path).send().await.map_err(reqwest::Error::without_url)?;
        check(response.status(), StatusCode::OK)?;
        Ok(response)
    }

    /// Opens the live stream of messages.
    ///
    /// WebSockets come first, like in ntfy's web app: nginx and others hold a plain
    /// stream back by default. The plain stream is for proxies without WebSocket support.
    async fn listen(&self, topics: &str) -> Result<Live> {
        let key = generate_key();
        let response = self
            .request(Method::GET, &format!("{topics}/ws"))
            .header(header::CONNECTION, "Upgrade")
            .header(header::UPGRADE, "websocket")
            .header(header::SEC_WEBSOCKET_VERSION, "13")
            .header(header::SEC_WEBSOCKET_KEY, &key)
            .send()
            .await
            .map_err(reqwest::Error::without_url)?;
        if matches!(
            response.status(),
            StatusCode::OK | StatusCode::BAD_REQUEST | StatusCode::NOT_FOUND | StatusCode::UPGRADE_REQUIRED
        ) {
            return Ok(Live::Stream(Lines::new(self.get(&format!("{topics}/json")).await?)));
        }
        check(response.status(), StatusCode::SWITCHING_PROTOCOLS)?;
        let accepted = response.headers().get(header::SEC_WEBSOCKET_ACCEPT).map(|v| v.as_bytes());
        if accepted != Some(derive_accept_key(key.as_bytes()).as_bytes()) {
            bail!("the server gave a wrong WebSocket answer");
        }
        let limits = WebSocketConfig::default()
            .read_buffer_size(8 * 1024)
            .max_message_size(Some(MAX_LINE))
            .max_frame_size(Some(MAX_LINE));
        let stream = response.upgrade().await.map_err(reqwest::Error::without_url)?;
        Ok(Live::Socket(Box::new(WebSocketStream::from_raw_socket(stream, Role::Client, Some(limits)).await)))
    }
}

fn check(status: StatusCode, wanted: StatusCode) -> Result<()> {
    match status {
        s if s == wanted => Ok(()),
        StatusCode::UNAUTHORIZED => bail!("the server did not accept the login"),
        StatusCode::FORBIDDEN => Err(Refused.into()),
        StatusCode::TOO_MANY_REQUESTS => bail!("the server says there were too many requests"),
        s if s.is_redirection() => bail!("the server redirects elsewhere; use its final address in the configuration"),
        s => bail!("the server answered {s}"),
    }
}

/// A live stream of messages, over either kind of connection.
enum Live {
    Socket(Box<WebSocketStream<Upgraded>>),
    Stream(Lines),
}

impl Live {
    /// The next message, or None once the server has ended the stream.
    /// Notes in `alive` whenever there was a sign of life.
    async fn next(&mut self, alive: &Cell<i64>) -> Result<Option<Message>> {
        let socket = match self {
            Self::Socket(socket) => socket,
            Self::Stream(lines) => {
                return lines.next().await.inspect(|line| {
                    if line.is_some() {
                        alive.set(now());
                    }
                });
            }
        };
        loop {
            // Pings count as a sign of life. The library answers them.
            let frame = tokio::time::timeout(SILENCE, socket.next())
                .await
                .map_err(|_| anyhow!("the connection went silent"))?;
            if matches!(frame, Some(Ok(_))) {
                alive.set(now());
            }
            match frame {
                Some(Ok(Frame::Text(text))) => return parse(text.as_bytes()).map(Some),
                Some(Ok(Frame::Close(_))) | None => return Ok(None),
                Some(Ok(_)) => {}
                Some(Err(e)) => return Err(e.into()),
            }
        }
    }
}

fn parse(json: &[u8]) -> Result<Message> {
    serde_json::from_slice(json).context("this does not look like an ntfy server")
}

/// Reads one JSON message per line from a response.
struct Lines {
    body: std::pin::Pin<Box<dyn futures_util::Stream<Item = reqwest::Result<bytes::Bytes>>>>,
    buffer: Vec<u8>,
    /// How many bytes came so far.
    read: usize,
}

impl Lines {
    fn new(response: Response) -> Self {
        Self { body: Box::pin(response.bytes_stream()), buffer: Vec::new(), read: 0 }
    }

    /// The next message, or None once the response has ended.
    async fn next(&mut self) -> Result<Option<Message>> {
        let mut searched = 0;
        loop {
            if let Some(at) = self.buffer[searched..].iter().position(|&b| b == b'\n') {
                let line: Vec<u8> = self.buffer.drain(..=searched + at).collect();
                searched = 0;
                if line.trim_ascii().is_empty() {
                    continue;
                }
                return parse(&line).map(Some);
            }
            searched = self.buffer.len();
            if searched > MAX_LINE {
                bail!("the server sent an oversized message");
            }
            match self.body.next().await {
                Some(chunk) => {
                    let chunk = chunk.map_err(reqwest::Error::without_url)?;
                    self.read += chunk.len();
                    self.buffer.extend_from_slice(&chunk);
                }
                None => return Ok(None),
            }
        }
    }
}
