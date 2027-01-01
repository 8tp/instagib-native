//! A crash outside our own code, as in a graphics driver. Whoever crashed, or another thread, may hold the lock
//! of the memory or of the libraries for good. So nothing here asks for either until the lines that count are
//! on the disk, and an alarm ends the program should the rest hang.

use std::ffi::c_void;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::sync::OnceLock;

use libc::{SIGABRT, SIGBUS, SIGFPE, SIGILL, SIGSEGV, c_int, sigaction, siginfo_t};

use super::line::{Bytes, Line};
use super::{Ready, file_name, libraries, now, ready};

const FATAL: [(c_int, &str); 5] =
    [(SIGSEGV, "SIGSEGV"), (SIGBUS, "SIGBUS"), (SIGILL, "SIGILL"), (SIGFPE, "SIGFPE"), (SIGABRT, "SIGABRT")];
/// Seconds after which it ends without the rest of the text.
const PATIENCE: u32 = 5;
const FRAMES: usize = 64;

struct Before([sigaction; FATAL.len()]);

// SAFETY: numbers and the address of a function, never changed.
unsafe impl Send for Before {}
// SAFETY: as above.
unsafe impl Sync for Before {}

/// Who was asked before us: Rust's own, which knows a full stack.
static BEFORE: OnceLock<Before> = OnceLock::new();

/// On macOS the system writes a text of its own as well. The folder is made when it is needed.
pub fn watch(_folder: &Path) {
    // Loads what it needs, which it could not do in the middle of a crash.
    let _ = stack();
    // SAFETY: zeroes are a valid `sigaction`, and every pointer is to one of ours.
    let before = FATAL.map(|(signal, _)| unsafe {
        let mut old: sigaction = std::mem::zeroed();
        libc::sigaction(signal, std::ptr::null(), &mut old);
        old
    });
    if BEFORE.set(Before(before)).is_err() {
        return;
    }
    for (signal, _) in FATAL {
        // SAFETY: as above; the handler has the type that SA_SIGINFO asks for.
        unsafe {
            let mut ours: sigaction = std::mem::zeroed();
            ours.sa_sigaction = on_signal as extern "C" fn(_, _, _) as usize;
            ours.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK;
            libc::sigaction(signal, &ours, std::ptr::null_mut());
        }
    }
}

/// The display server lets go of the pointer when its program ends.
pub fn free_pointer() {}

/// It ends soon, whatever hangs until then: as long as it is there the player can't start the game again.
pub fn hurry() {
    // SAFETY: both only set a number of this process.
    unsafe {
        libc::signal(libc::SIGALRM, libc::SIG_DFL);
        libc::alarm(PATIENCE);
    }
}

extern "C" fn on_signal(signal: c_int, info: *mut siginfo_t, context: *mut c_void) {
    let index = FATAL.iter().position(|(s, _)| *s == signal).unwrap_or_default();
    hurry();
    if let Some(ready) = ready() {
        write(ready, &Signal { number: signal, name: FATAL[index].1, at: counter(context) });
    }
    // SAFETY: the handler that was there, and the signal's own record.
    unsafe {
        // A fault comes again by itself when this returns; what another program sent does not, and Rust's
        // own would take a second one for a fault and wait for the third.
        if info.as_ref().is_some_and(|i| i.si_code <= 0 || i.si_code >= 0x10000) {
            libc::signal(signal, libc::SIG_DFL);
            libc::raise(signal);
        } else if let Some(Before(before)) = BEFORE.get() {
            libc::sigaction(signal, &before[index], std::ptr::null_mut());
        }
    }
}

struct Signal {
    number: c_int,
    name: &'static str,
    at: *mut c_void,
}

fn write(ready: &Ready, signal: &Signal) {
    let mut path = Bytes::<1024>::new();
    let folder = path.put(ready.folder.as_os_str().as_bytes()).all.as_ptr();
    // SAFETY: a text of ours that ends in a zero. The folder is there but for the first time.
    unsafe { libc::mkdir(folder.cast(), 0o700) };
    path.put(b"/").put(file_name(now()).get());
    // SAFETY: as above.
    let file = unsafe { libc::open(path.all.as_ptr().cast(), libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL, 0o600) };
    if file < 0 {
        return;
    }
    // SAFETY: the file is ours, and the bytes are as many as said.
    let say = |bytes: &[u8]| unsafe { libc::write(file, bytes.as_ptr().cast(), bytes.len()) };
    say(ready.head.as_bytes());
    let mut line = Line::new();
    line.put(b"signal ").number(signal.number as u64, 10, 1).put(b" ").put(signal.name.as_bytes()).put(b" in ");
    say(libraries::place(&mut line, signal.at).put(b"\n").get());

    // From here on it may hang: some systems look for each library on the way, and wait for whoever loads one.
    let (frames, deep) = stack();
    // The two on top are this one and its caller. Who gave up says more than how the system ends it.
    let mut below = frames[..deep].iter().skip(2).copied();
    if is_the_systems(signal.at)
        && let Some(at) = below.find(|at| !is_the_systems(*at))
    {
        say(libraries::place(Line::new().put(b"called by "), at).put(b"\n").get());
    }
    say(b"\n");
    for frame in &frames[..deep] {
        say(libraries::place(&mut Line::new(), *frame).put(b"\n").get());
    }
    // SAFETY: opened above.
    unsafe { libc::close(file) };
}

/// How the program came here.
pub fn stack() -> ([*mut c_void; FRAMES], usize) {
    let mut frames = [std::ptr::null_mut(); FRAMES];
    // SAFETY: the buffer is as long as said.
    let deep = unsafe { libc::backtrace(frames.as_mut_ptr(), FRAMES as c_int) };
    (frames, deep.max(0) as usize)
}

/// Where this machine was when it came.
#[allow(clippy::needless_return)]
fn counter(context: *mut c_void) -> *mut c_void {
    // SAFETY: what the system hands to a handler, in its own type.
    let Some(context) = (unsafe { context.cast::<libc::ucontext_t>().as_ref() }) else { return context };
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    return context.uc_mcontext.gregs[libc::REG_RIP as usize] as *mut c_void;
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    return context.uc_mcontext.pc as *mut c_void;
    // SAFETY: as above; it points into the same record.
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    return unsafe { context.uc_mcontext.as_ref() }.map_or(0, |m| m.__ss.__pc) as *mut c_void;
    // SAFETY: as above.
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    return unsafe { context.uc_mcontext.as_ref() }.map_or(0, |m| m.__ss.__rip) as *mut c_void;
}

fn is_the_systems(at: *mut c_void) -> bool {
    let system: [&[u8]; 5] = [b"libc.so", b"libsystem_", b"libstdc++", b"libc++", b"libpthread"];
    system.iter().any(|name| libraries::name(at).starts_with(name))
}

#[test]
fn the_systems_own_libraries_are_known() {
    libraries::look();
    assert!(is_the_systems(libc::abort as *mut c_void) && !is_the_systems(is_the_systems as fn(_) -> _ as *mut c_void));
}
