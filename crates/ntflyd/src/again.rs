//! Starts the service again when it crashes, because nobody would notice that alerts no longer come.
//! It costs no memory: the program replaces itself, and no second one has to watch it.

use std::{env, time::Duration};

/// How often it has crashed in a row, for the program that takes over.
const CRASHES: &str = "NTFLY_CRASHES";
/// After this time, a crash is no longer the same one again.
pub const CALM: Duration = Duration::from_secs(10 * 60);
const LONGEST: u64 = 300;

/// Takes care of crashes from now on. Returns how many there were right before.
///
/// Must be called while there is only one thread.
pub fn prepare() -> u32 {
    let crashes = env::var(CRASHES).ok().and_then(|n| n.parse().ok()).unwrap_or(0);
    // SAFETY: there is no other thread. Programs that we start must not see it.
    unsafe { env::remove_var(CRASHES) };
    if crashes > 0 {
        std::thread::sleep(pause(crashes));
    }
    system::watch(crashes + 1);
    crashes
}

/// Longer each time, so that a service that keeps failing does not keep the computer busy.
fn pause(crashes: u32) -> Duration {
    Duration::from_secs(1u64.checked_shl(crashes - 1).unwrap_or(LONGEST).min(LONGEST))
}

/// Forgets earlier crashes, once all went well for [`CALM`].
pub fn forget() {
    system::watch(1);
}

pub use system::start;

#[cfg(unix)]
mod system {
    use std::{
        env,
        ffi::{CString, c_char, c_int},
        os::unix::ffi::{OsStrExt, OsStringExt},
        ptr,
        sync::atomic::{AtomicPtr, Ordering},
    };

    use super::CRASHES;

    /// Everything that is needed to start again. After a crash, no memory can be asked for.
    struct Next {
        program: CString,
        arguments: [*const c_char; 2],
        variables: Vec<*const c_char>,
    }

    static NEXT: AtomicPtr<Next> = AtomicPtr::new(ptr::null_mut());
    const CRASH: [c_int; 5] = [libc::SIGSEGV, libc::SIGBUS, libc::SIGILL, libc::SIGFPE, libc::SIGABRT];

    pub fn watch(crashes: u32) {
        // By its path, which leads to the new version after an update.
        let Ok(program) = env::current_exe().map(|path| CString::new(path.as_os_str().as_bytes())) else { return };
        let Ok(program) = program else { return };
        let variables = env::vars_os().filter_map(|(name, value)| {
            let text = [name.into_vec(), value.into_vec()].join(&b'=');
            CString::new(text).ok()
        });
        let ours = CString::new(format!("{CRASHES}={crashes}")).expect("no zero in it");
        // They are needed until the end. This runs twice at most.
        let mut variables: Vec<_> = variables.chain([ours]).map(|text| text.into_raw().cast_const()).collect();
        variables.push(ptr::null());
        let arguments = [program.as_ptr(), ptr::null()];
        let next = Box::into_raw(Box::new(Next { program, arguments, variables }));
        if !NEXT.swap(next, Ordering::AcqRel).is_null() {
            return;
        }
        for signal in CRASH {
            // SAFETY: the function only does what is allowed there. All of the structure is set.
            unsafe {
                let mut action: libc::sigaction = std::mem::zeroed();
                action.sa_sigaction = crashed as extern "C" fn(c_int) as usize;
                // On the stack that Rust keeps for this, because the usual one may be full.
                action.sa_flags = libc::SA_ONSTACK | libc::SA_RESETHAND;
                libc::sigemptyset(&mut action.sa_mask);
                libc::sigaction(signal, &action, ptr::null_mut());
            }
        }
    }

    extern "C" fn crashed(_: c_int) {
        const TEXT: &[u8] = b"ntflyd: crashed, and starts again\n";
        // SAFETY: the text is as long as it says.
        unsafe { libc::write(2, TEXT.as_ptr().cast(), TEXT.len()) };
        start();
    }

    /// Replaces this program with a new start of it. Returns only if that is not possible.
    pub fn start() {
        // SAFETY: what it points to is never freed, and the calls are among those allowed after a crash.
        unsafe {
            let Some(next) = NEXT.load(Ordering::Acquire).as_ref() else { return };
            // The signal is held back while it is dealt with, and the new program would inherit that.
            let mut none: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut none);
            libc::sigprocmask(libc::SIG_SETMASK, &none, ptr::null_mut());
            libc::execve(next.program.as_ptr(), next.arguments.as_ptr(), next.variables.as_ptr());
        }
    }
}

#[cfg(windows)]
mod system {
    use std::{
        env,
        process::{Command, Stdio},
        sync::{
            Once,
            atomic::{AtomicBool, AtomicU32, Ordering},
        },
    };

    use windows::Win32::System::Diagnostics::Debug::{EXCEPTION_POINTERS, SetUnhandledExceptionFilter};

    use super::CRASHES;

    static NEXT: AtomicU32 = AtomicU32::new(0);
    static ONCE: Once = Once::new();

    pub fn watch(crashes: u32) {
        NEXT.store(crashes, Ordering::Relaxed);
        ONCE.call_once(|| {
            let usual = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |about| {
                usual(about);
                start();
            }));
            // SAFETY: the function stays for as long as the program runs.
            unsafe { SetUnhandledExceptionFilter(Some(crashed)) };
        });
    }

    unsafe extern "system" fn crashed(_: *const EXCEPTION_POINTERS) -> i32 {
        start();
        // Windows goes on with what it does after a crash.
        0
    }

    /// Starts another copy, which waits a moment until this one has ended.
    pub fn start() {
        static STARTED: AtomicBool = AtomicBool::new(false);
        if STARTED.swap(true, Ordering::Relaxed) {
            return;
        }
        let Ok(program) = env::current_exe() else { return };
        let mut command = Command::new(program);
        command.env(CRASHES, NEXT.load(Ordering::Relaxed).to_string());
        let _ = command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn waits_longer_each_time() {
        assert_eq!([1, 2, 5, 9, 200].map(|n| super::pause(n).as_secs()), [1, 2, 16, 256, 300]);
    }
}
