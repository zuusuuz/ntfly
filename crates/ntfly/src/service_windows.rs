//! Talks to the background service on Windows, on a thread of its own so that the window never waits.

use std::{
    collections::HashMap,
    env,
    path::PathBuf,
    process::Stdio,
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};

use anyhow::{Context, Result, anyhow, bail};
use ntfly_core::{
    keyring,
    pipe::{self, Call, Tell as Said},
};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines, ReadHalf, WriteHalf, split},
    net::windows::named_pipe::{ClientOptions, NamedPipeClient, NamedPipeServer},
    process::Command,
    runtime::Runtime,
    sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
};
use windows::{
    Win32::{
        System::Registry::{
            HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, REG_NOTIFY_CHANGE_LAST_SET, RRF_RT_REG_DWORD, RegGetValueW,
            RegNotifyChangeKeyValue, RegOpenKeyExW,
        },
        UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow},
    },
    core::w,
};

pub use crate::talk::{Answer, Ask, News};

type Tell = Arc<dyn Fn(News) + Send + Sync>;

/// What [`first_window`] prepares and [`start`] takes over.
struct Prepared {
    runtime: Runtime,
    /// Where other windows say what this one should show.
    door: NamedPipeServer,
    asks: UnboundedReceiver<Ask>,
    call: Option<Call>,
}

static PREPARED: Mutex<Option<Prepared>> = Mutex::new(None);
static ASKS: OnceLock<UnboundedSender<Ask>> = OnceLock::new();

/// Makes this the only window. If there is one already, it is brought to the front instead.
pub fn first_window(server: &str, topic: &str, file: &str, search: &str) -> Result<bool> {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    let call = Call { server: server.into(), topic: topic.into(), file: file.into(), search: search.into() };
    let door = runtime.block_on(async {
        let name = pipe::window_name()?;
        if let Ok(mut other) = ClientOptions::new().open(&name) {
            // The user has just started this program, so it may come to the front. This passes that on.
            // SAFETY: it takes a number.
            let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
            let line = serde_json::to_string(&call)? + "\n";
            let say = async {
                other.write_all(line.as_bytes()).await?;
                // It closes the pipe once it has read this.
                tokio::io::AsyncReadExt::read(&mut other, &mut [0]).await
            };
            let _ =
                tokio::time::timeout(Duration::from_secs(5), say).await.context("the open window does not answer")?;
            return Ok(None);
        }
        Ok::<_, anyhow::Error>(Some(pipe::serve(&name, true).context("cannot open a window")?))
    })?;
    let Some(door) = door else { return Ok(false) };
    let (asked, asks) = unbounded_channel();
    let _ = ASKS.set(asked);
    let call = (!topic.is_empty() || !file.is_empty()).then_some(call);
    *PREPARED.lock().unwrap() = Some(Prepared { runtime, door, asks, call });
    Ok(true)
}

pub fn ask(ask: Ask) {
    if let Some(asks) = ASKS.get() {
        let _ = asks.send(ask);
    }
}

/// Waits until everything that was asked for has been answered, but not for long.
pub fn finish() {
    let (done, wait) = std::sync::mpsc::channel();
    ask(Ask::Finish(done));
    let _ = wait.recv_timeout(Duration::from_secs(3));
}

/// Whether the window has loaded far enough to call [`start`].
pub fn is_started() -> bool {
    PREPARED.lock().unwrap().is_none()
}

pub fn start(tell: impl Fn(News) + Send + Sync + 'static) {
    let Some(prepared) = PREPARED.lock().unwrap().take() else { return };
    let tell: Tell = Arc::new(tell);
    let news = tell.clone();
    std::thread::spawn(move || follow_mode(&news));
    std::thread::spawn(move || {
        let Prepared { runtime, door, asks, call } = prepared;
        runtime.block_on(async {
            tokio::spawn(answer_door(door, tell.clone()));
            if let Some(call) = call {
                tell(called(call));
            }
            run(asks, tell).await;
        });
    });
}

fn called(Call { server, topic, file, search }: Call) -> News {
    News::Called { server, topic, file, search, token: String::new() }
}

/// Hears of other windows that were started.
async fn answer_door(mut door: NamedPipeServer, tell: Tell) {
    let Ok(name) = pipe::window_name() else { return };
    loop {
        let came = door.connect().await;
        let Ok(next) = pipe::serve(&name, false) else { return };
        let visitor = std::mem::replace(&mut door, next);
        if came.is_err() {
            continue;
        }
        let mut line = String::new();
        let read = async { BufReader::new(visitor).read_line(&mut line).await };
        if tokio::time::timeout(Duration::from_secs(5), read).await.is_ok()
            && let Ok(call) = serde_json::from_str(&line)
        {
            tell(called(call));
        }
    }
}

/// A connection to the service.
struct Line {
    input: Lines<BufReader<ReadHalf<NamedPipeClient>>>,
    output: WriteHalf<NamedPipeClient>,
}

impl Line {
    fn open() -> Result<Self> {
        let (input, output) = split(ClientOptions::new().open(pipe::name()?)?);
        Ok(Self { input: BufReader::new(input).lines(), output })
    }

    /// Starts the service if there is none.
    async fn open_or_start() -> Result<Self> {
        if let Ok(line) = Self::open() {
            return Ok(line);
        }
        let mut service = start_service()?;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
        loop {
            tokio::time::sleep(Duration::from_millis(50)).await;
            if let Ok(line) = Self::open() {
                return Ok(line);
            }
            if service.try_wait()?.is_some_and(|status| !status.success()) {
                bail!("{}", why_not().await);
            }
            if tokio::time::Instant::now() > deadline {
                bail!("the service does not start");
            }
        }
    }

    async fn say(&mut self, what: &Value) -> Result<()> {
        Ok(self.output.write_all(format!("{what}\n").as_bytes()).await?)
    }

    /// Safe to give up while it waits.
    async fn hear(&mut self) -> Result<Said> {
        let line = self.input.next_line().await?.context("the service ended")?;
        Ok(serde_json::from_str(&line)?)
    }
}

async fn run(mut asks: UnboundedReceiver<Ask>, tell: Tell) {
    let mut wait = false;
    loop {
        if std::mem::replace(&mut wait, true) {
            // Not at once, so that a service that keeps failing does not keep us busy.
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
        let problem = match Line::open_or_start().await {
            Ok(line) => match talk(line, &mut asks, &tell).await {
                Ok(()) => return,
                Err(_) => "It stopped, and is starting again.".to_owned(),
            },
            Err(e) => format!("{e:#}"),
        };
        tell(News::Connected(false, problem));
    }
}

/// Passes on what is said for as long as the service runs.
async fn talk(mut line: Line, asks: &mut UnboundedReceiver<Ask>, tell: &Tell) -> Result<()> {
    line.say(&json!({ "say": "window" })).await?;
    tell(News::Connected(true, String::new()));
    let mut waiting: HashMap<u64, i32> = HashMap::new();
    let mut calls = 0;
    let mut done = None;
    let result = async {
        loop {
            if waiting.is_empty() && done.take().is_some_and(|done: std::sync::mpsc::Sender<()>| done.send(()).is_ok())
            {
                return Ok(());
            }
            tokio::select! {
                said = line.hear() => match said? {
                    Said::Answer { id, json } => {
                        if let Some(id) = waiting.remove(&id) {
                            tell(News::Reply(id, Ok(json)));
                        }
                    }
                    Said::Refusal { id, why } => {
                        if let Some(id) = waiting.remove(&id) {
                            tell(News::Reply(id, Err(why)));
                        }
                    }
                    Said::Changed => tell(News::Changed),
                    Said::Show { server, topic, search } => {
                        tell(called(Call { server, topic, search, ..Call::default() }));
                    }
                    Said::Quit => tell(News::Quit),
                },
                Some(ask) = asks.recv() => match ask {
                    Ask::Request(id, request) => {
                        calls += 1;
                        waiting.insert(calls, id);
                        let request: Value = serde_json::from_str(&request)?;
                        line.say(&json!({ "say": "call", "id": calls, "request": request })).await?;
                    }
                    Ask::StoreLogin(id, server, secret) => {
                        let stored = match secret.as_str() {
                            "" => keyring::remove(&server).await,
                            secret => keyring::store(&server, secret).await,
                        };
                        tell(News::Reply(id, stored.map(|()| "null".into()).map_err(|e| format!("{e:#}"))));
                    }
                    Ask::LoadLogin(id, server) => {
                        let secret = keyring::load(&server).await.map(|secret| json!(secret).to_string());
                        tell(News::Reply(id, secret.map_err(|e| format!("{e:#}"))));
                    }
                    // Qt shows the dialogs of Windows itself, once it hears that nobody else does.
                    Ask::PickFile(id, ..) | Ask::PickPlace(id, ..) => {
                        tell(News::Reply(id, Err("Qt has the dialog".into())));
                    }
                    Ask::Finish(sender) => done = Some(sender),
                },
            }
        }
    }
    .await;
    // Nobody will answer these anymore.
    for id in waiting.into_values() {
        tell(News::Reply(id, Err("the service stopped".into())));
    }
    result
}

/// Talks to the service without a window, starting it if needed.
pub fn ask_once<T>(talk: impl AsyncFnOnce(&dyn Fn(Value) -> Answer) -> Result<T>) -> Result<T> {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    runtime.block_on(async {
        let line = Arc::new(tokio::sync::Mutex::new(Line::open_or_start().await?));
        talk(&move |request| {
            let line = line.clone();
            Box::pin(async move {
                let mut line = line.lock().await;
                line.say(&json!({ "say": "call", "id": 1, "request": request })).await?;
                match line.hear().await? {
                    Said::Answer { json, .. } => Ok(json),
                    Said::Refusal { why, .. } => Err(anyhow!("{why}")),
                    _ => bail!("the service gave a wrong answer"),
                }
            })
        })
        .await
    })
}

fn program() -> PathBuf {
    let beside = env::current_exe().ok().map(|exe| exe.with_file_name("ntflyd.exe")).filter(|p| p.exists());
    beside.unwrap_or_else(|| PathBuf::from("ntflyd.exe"))
}

/// Starts the background service, which stays when the window closes.
fn start_service() -> Result<tokio::process::Child> {
    let mut command = Command::new(program());
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    command.spawn().with_context(|| format!("{} could not start", program().display()))
}

/// Why the service ended at once: most likely a mistake in the configuration file, which this explains.
async fn why_not() -> String {
    let check = Command::new(program()).arg("check").output().await;
    check.map(|o| String::from_utf8_lossy(&o.stderr).trim().to_owned()).unwrap_or_default()
}

/// Tells whether Windows is set to light or dark apps, now and whenever that changes.
fn follow_mode(tell: &Tell) {
    let place = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let mut key = HKEY::default();
    // SAFETY: the key is only written to, and stays open for as long as the program runs.
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, place, None, KEY_NOTIFY, &mut key) }.is_err() {
        return;
    }
    loop {
        let mut light = 1u32;
        let mut size = size_of::<u32>() as u32;
        // SAFETY: the number has the size that is stated.
        let read = unsafe {
            let value = Some((&raw mut light).cast());
            RegGetValueW(
                HKEY_CURRENT_USER,
                place,
                w!("AppsUseLightTheme"),
                RRF_RT_REG_DWORD,
                None,
                value,
                Some(&mut size),
            )
        };
        tell(News::Mode(if read.is_ok() && light == 0 { "dark" } else { "light" }));
        // SAFETY: the key is open. This waits until something in it changes.
        if unsafe { RegNotifyChangeKeyValue(key, false, REG_NOTIFY_CHANGE_LAST_SET, None, false) }.is_err() {
            return;
        }
    }
}
