//! The one thread that Windows talks to. The tray icon, popups and the clipboard need a window that
//! handles messages, so there is one that is never shown. Everything else stays on the main thread.

use std::{
    cell::RefCell,
    collections::VecDeque,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicIsize, Ordering},
    },
};

use anyhow::{Context, Result};
use tokio::sync::{Notify, mpsc::UnboundedSender, oneshot};
use windows::{
    Win32::{
        Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM},
        System::{
            Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
            LibraryLoader::GetModuleHandleW,
            Power::RegisterSuspendResumeNotification,
        },
        UI::WindowsAndMessaging::*,
    },
    core::w,
};

use crate::{notifier::Toasts, tray::TrayIcon};

/// Something to do on the window's thread.
type Job = Box<dyn FnOnce(&mut Ui) + Send>;

/// Says that there is one in [`JOBS`]. Any program can send it, so it has nothing in it that is relied on.
const JOB: u32 = WM_APP;
/// What the tray icon sends.
pub const TRAY: u32 = WM_APP + 1;
/// Until the taskbar takes the icon, which it may not do while the user is being signed in.
pub const RETRY: usize = 1;

/// What is still to be done.
static JOBS: Mutex<VecDeque<Job>> = Mutex::new(VecDeque::new());
/// The window, or 0 while there is none.
static WINDOW: AtomicIsize = AtomicIsize::new(0);
/// Fires when the computer has woken up.
pub static WOKEN: Notify = Notify::const_new();
/// Fires when Windows, or an installer, wants this program to end.
pub static END: Notify = Notify::const_new();
/// Who hears of pressed popups.
pub static CLICKS: Mutex<Option<UnboundedSender<String>>> = Mutex::new(None);

pub struct Ui {
    pub window: HWND,
    pub tray: Option<TrayIcon>,
    pub toasts: Toasts,
}

thread_local! {
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
}

/// Starts the thread. There must be only one.
pub async fn start() -> Result<()> {
    let (ready, started) = oneshot::channel();
    // It needs little room. Windows only counts what is used of it.
    std::thread::Builder::new().name("ui".into()).stack_size(512 * 1024).spawn(move || {
        // SAFETY: called once, on a thread of its own that stays until the program ends.
        let window = unsafe { create() };
        let failed = window.is_err();
        let _ = ready.send(window.map(drop));
        if failed {
            return;
        }
        let mut message = MSG::default();
        // SAFETY: the message is written before it is read.
        unsafe {
            while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    })?;
    started.await.context("the window's thread ended")?
}

/// # Safety
/// Must be called once at most.
unsafe fn create() -> Result<HWND> {
    // SAFETY: the class and its procedure stay valid for as long as the program runs.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let instance = GetModuleHandleW(None)?.into();
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: w!("NtflyService"),
            ..Default::default()
        };
        RegisterClassW(&class);
        // Not a "message-only" window, because those are not told when the computer wakes up.
        let style = (WS_EX_TOOLWINDOW, WS_POPUP);
        let window = CreateWindowExW(
            style.0,
            class.lpszClassName,
            w!("Ntfly"),
            style.1,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )?;
        // Computers with "modern standby" tell only those who ask.
        let _ = RegisterSuspendResumeNotification(HANDLE(window.0), DEVICE_NOTIFY_WINDOW_HANDLE);
        UI.set(Some(Ui { window, tray: None, toasts: Toasts::default() }));
        WINDOW.store(window.0 as isize, Ordering::Release);
        Ok(window)
    }
}

/// Runs something on the window's thread and waits for what it returns.
pub async fn run<T: Send + 'static>(job: impl FnOnce(&mut Ui) -> T + Send + 'static) -> Result<T> {
    let (done, result) = oneshot::channel();
    post(Box::new(move |ui| drop(done.send(job(ui)))))?;
    result.await.context("the window's thread did not answer")
}

fn post(job: Job) -> Result<()> {
    jobs(|jobs| jobs.push_back(job));
    call().inspect_err(|_| drop(jobs(VecDeque::pop_back)))
}

fn jobs<T>(act: impl FnOnce(&mut VecDeque<Job>) -> T) -> T {
    act(&mut JOBS.lock().unwrap_or_else(PoisonError::into_inner))
}

fn call() -> Result<()> {
    let window = HWND(WINDOW.load(Ordering::Acquire) as _);
    // SAFETY: the message has no pointers in it.
    Ok(unsafe { PostMessageW(Some(window), JOB, WPARAM(0), LPARAM(0)) }?)
}

/// Does something with the state of this thread, unless that is in use further up the stack. Windows
/// may call the procedure from within calls that the procedure makes.
pub fn with<T>(act: impl FnOnce(&mut Ui) -> T) -> Option<T> {
    UI.with(|ui| ui.try_borrow_mut().ok()?.as_mut().map(act))
}

unsafe extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        JOB => {
            let mut job = jobs(VecDeque::pop_front);
            with(|ui| job.take().map(|job| job(ui)));
            // Later, if the state was in use.
            if let Some(job) = job {
                jobs(|jobs| jobs.push_front(job));
                let _ = call();
            }
        }
        TRAY => TrayIcon::pressed(window, l.0 as u32 & 0xffff),
        WM_TIMER if w.0 == RETRY => drop(with(TrayIcon::add)),
        WM_POWERBROADCAST if w.0 as u32 == PBT_APMRESUMEAUTOMATIC => WOKEN.notify_waiters(),
        WM_CLOSE => END.notify_one(),
        WM_ENDSESSION if w.0 != 0 => END.notify_one(),
        _ => {
            // The taskbar is new, for example because Explorer has crashed.
            if message == TrayIcon::taskbar_message() {
                with(TrayIcon::add);
            }
            // SAFETY: these are the arguments as they came.
            return unsafe { DefWindowProcW(window, message, w, l) };
        }
    }
    // For WM_POWERBROADCAST, anything but 0 says that all is well.
    LRESULT((message == WM_POWERBROADCAST) as isize)
}
