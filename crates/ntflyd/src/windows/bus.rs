//! How the window reaches the service, and the service the window: through a named pipe. What they say
//! is in `ntfly_core::pipe`.

use std::{
    env,
    path::PathBuf,
    process::Stdio,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use anyhow::{Context, Result, bail};
use ntfly_core::{
    api::Request,
    pipe::{self, Ask, Tell},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions},
    sync::{
        mpsc::{UnboundedSender, unbounded_channel},
        oneshot,
    },
};
use windows::{
    Win32::{
        Foundation::{ERROR_ACCESS_DENIED, HLOCAL, LocalFree},
        Security::{
            Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1},
            PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES,
        },
        UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow},
    },
    core::HSTRING,
};

use crate::ui;

pub type Answer = oneshot::Sender<Result<String>>;

/// An open window.
struct Window {
    tell: UnboundedSender<Tell>,
    /// It was told of a change and has not read that yet, so there is no need to say it again.
    knows: Arc<AtomicBool>,
}

/// Everything that is connected.
#[derive(Clone, Default)]
pub struct Bus(Arc<Mutex<Vec<Window>>>);

/// Makes this the one service that programs reach, and passes on what they ask.
pub async fn start(requests: UnboundedSender<(Request, Answer)>) -> Result<Bus> {
    let name = pipe::name()?;
    // Wine lets a second copy make the pipe as well, so see if anyone answers there.
    if ClientOptions::new().open(&name).is_ok() {
        bail!("Ntfly is already running");
    }
    let first = match create(&name, true) {
        Err(e) if e.raw_os_error() == Some(ERROR_ACCESS_DENIED.0 as i32) => bail!("Ntfly is already running"),
        first => first.context("cannot open the way to the window")?,
    };
    ui::start().await.context("cannot reach the desktop")?;
    let bus = Bus::default();
    tokio::spawn(accept(bus.clone(), name, first, requests));
    Ok(bus)
}

/// One end of the pipe, for one program. Only programs of the same user can open the other one, and the
/// first call fails if there is a service already.
fn create(name: &str, first: bool) -> std::io::Result<NamedPipeServer> {
    let user = pipe::user().map_err(std::io::Error::other)?;
    let mut rights = PSECURITY_DESCRIPTOR::default();
    // SAFETY: Windows makes the description, which is freed once the pipe was created with it.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &HSTRING::from(format!("D:P(A;;GA;;;{user})")),
            SDDL_REVISION_1,
            &mut rights,
            None,
        )?;
        let mut attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: rights.0,
            bInheritHandle: false.into(),
        };
        // Other computers are refused by default.
        let pipe = ServerOptions::new()
            .first_pipe_instance(first)
            .in_buffer_size(4096)
            .out_buffer_size(4096)
            .create_with_security_attributes_raw(name, (&raw mut attributes).cast());
        LocalFree(Some(HLOCAL(rights.0)));
        pipe
    }
}

async fn accept(bus: Bus, name: String, mut waiting: NamedPipeServer, requests: UnboundedSender<(Request, Answer)>) {
    loop {
        let connected = waiting.connect().await;
        // The next one must be there before this one is used, or programs would find no service.
        let next = loop {
            match create(&name, false) {
                Ok(next) => break next,
                Err(e) => eprintln!("ntflyd: cannot wait for the window: {e}"),
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        };
        let pipe = std::mem::replace(&mut waiting, next);
        if connected.is_ok() {
            let (bus, requests) = (bus.clone(), requests.clone());
            tokio::spawn(async move {
                // Any mistake ends this connection and nothing else.
                let _ = serve(bus, pipe, requests).await;
            });
        }
    }
}

async fn serve(bus: Bus, pipe: NamedPipeServer, requests: UnboundedSender<(Request, Answer)>) -> Result<()> {
    let (input, mut output) = tokio::io::split(pipe);
    let mut lines = BufReader::with_capacity(4096, input).lines();
    let (tell, mut told) = unbounded_channel::<Tell>();
    let knows = Arc::new(AtomicBool::new(false));
    let read = async {
        while let Some(line) = lines.next_line().await? {
            match serde_json::from_str(&line)? {
                Ask::Window => {
                    bus.0.lock().unwrap().push(Window { tell: tell.clone(), knows: knows.clone() });
                }
                Ask::Call { id, request } => {
                    let (answer, result) = oneshot::channel();
                    requests.send((request, answer)).ok().context("the service is stopping")?;
                    let tell = tell.clone();
                    tokio::spawn(async move {
                        let result = result.await.unwrap_or_else(|_| bail!("the service is stopping"));
                        let _ = tell.send(match result {
                            Ok(json) => Tell::Answer { id, json },
                            Err(e) => Tell::Refusal { id, why: format!("{e:#}") },
                        });
                    });
                }
            }
        }
        anyhow::Ok(())
    };
    let write = async {
        while let Some(tell) = told.recv().await {
            if matches!(tell, Tell::Changed) {
                knows.store(false, Ordering::Relaxed);
            }
            let mut line = serde_json::to_vec(&tell)?;
            line.push(b'\n');
            output.write_all(&line).await?;
        }
        anyhow::Ok(())
    };
    let result = tokio::select! {
        result = read => result,
        result = write => result,
    };
    bus.0.lock().unwrap().retain(|window| !window.tell.same_channel(&tell));
    result
}

/// Tells the window that something it shows may have changed.
pub async fn emit_changed(bus: &Bus) {
    for window in bus.0.lock().unwrap().iter() {
        if !window.knows.swap(true, Ordering::Relaxed) {
            let _ = window.tell.send(Tell::Changed);
        }
    }
}

pub async fn window_is_open(bus: &Bus) -> bool {
    !bus.0.lock().unwrap().is_empty()
}

pub async fn close_window(bus: &Bus) {
    for window in bus.0.lock().unwrap().iter() {
        let _ = window.tell.send(Tell::Quit);
    }
    // It must be told before this program ends.
    while window_is_open(bus).await {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Opens the window, or brings it to the front, at a topic if one is given, with something to search there.
pub async fn open_window(bus: &Bus, at: Option<(&str, &str)>, search: &str, _token: Option<&str>) -> Result<()> {
    let (server, topic) = at.unwrap_or_default();
    // The user has just clicked something of ours, so we may come to the front. This passes that on.
    // SAFETY: it takes a number.
    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    if let Some(window) = bus.0.lock().unwrap().first() {
        let (server, topic, search) = (server.into(), topic.into(), search.into());
        let _ = window.tell.send(Tell::Show { server, topic, search });
        return Ok(());
    }
    // Next to this program.
    let beside = env::current_exe().ok().map(|exe| exe.with_file_name("ntfly.exe")).filter(|p| p.exists());
    let mut command = std::process::Command::new(beside.unwrap_or_else(|| PathBuf::from("ntfly.exe")));
    command.args([server, topic, search]).stdin(Stdio::null());
    command.spawn().context("cannot start the window")?;
    Ok(())
}
