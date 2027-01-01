//! A crash outside our own code, as in a graphics driver. What is called here must do without
//! memory and locks, until the lines that count are on the disk.

use std::ffi::c_void;
use std::os::unix::ffi::OsStrExt;
use std::sync::OnceLock;

use libc::{SIGABRT, SIGBUS, SIGFPE, SIGILL, SIGSEGV, c_int, sigaction, siginfo_t};

use super::{Ready, ready};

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

/// On macOS the system writes a text of its own as well.
pub fn watch() {
    // Loads what it needs, which it could not do in the middle of a crash.
    let mut frames = [std::ptr::null_mut(); 1];
    // SAFETY: the buffer is as long as said.
    unsafe { libc::backtrace(frames.as_mut_ptr(), 1) };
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

extern "C" fn on_signal(signal: c_int, info: *mut siginfo_t, context: *mut c_void) {
    let index = FATAL.iter().position(|(s, _)| *s == signal).unwrap_or_default();
    // SAFETY: both only set a number of this process.
    unsafe {
        // Something below may hang, and then the player could not even start the app again.
        libc::signal(libc::SIGALRM, libc::SIG_DFL);
        libc::alarm(PATIENCE);
    }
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

type Line = Bytes<512>;

/// Bytes on the stack, cut off where they no longer fit.
struct Bytes<const N: usize> {
    all: [u8; N],
    len: usize,
}

impl<const N: usize> Bytes<N> {
    fn new() -> Bytes<N> {
        Bytes { all: [0; N], len: 0 }
    }

    /// One byte always stays zero, so it is a text for C as well.
    fn put(&mut self, bytes: &[u8]) -> &mut Self {
        for byte in bytes.iter().take(N - 1 - self.len) {
            self.all[self.len] = *byte;
            self.len += 1;
        }
        self
    }

    fn number(&mut self, mut n: u64, base: u64, width: usize) -> &mut Self {
        let mut digits = [b'0'; 20];
        let mut first = digits.len();
        while n > 0 {
            first -= 1;
            digits[first] = b"0123456789abcdef"[(n % base) as usize];
            n /= base;
        }
        self.put(&digits[first.min(digits.len() - width)..])
    }

    fn get(&self) -> &[u8] {
        &self.all[..self.len]
    }
}

fn write(ready: &Ready, signal: &Signal) {
    let mut path = Bytes::<1024>::new();
    let folder = path.put(ready.folder.as_os_str().as_bytes()).all.as_ptr();
    // SAFETY: a text of ours that ends in a zero. The folder is there but for the first time.
    unsafe { libc::mkdir(folder.cast(), 0o700) };
    path.put(b"/crash-").number(super::now(), 10, 13).put(b".txt");
    // SAFETY: as above.
    let file = unsafe { libc::open(path.all.as_ptr().cast(), libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL, 0o600) };
    if file < 0 {
        return;
    }
    // SAFETY: the file is ours, and the bytes are as many as said.
    let say = |bytes: &[u8]| unsafe { libc::write(file, bytes.as_ptr().cast(), bytes.len()) };
    say(ready.head.as_bytes());
    say(Line::new().put(b"signal ").number(signal.number as u64, 10, 1).put(b" ").put(signal.name.as_bytes()).get());

    let mut frames = [std::ptr::null_mut(); FRAMES];
    // SAFETY: the buffer is as long as said.
    let deep = unsafe { libc::backtrace(frames.as_mut_ptr(), FRAMES as c_int) }.max(0) as usize;
    // The two on top are this one and its caller. Who gave up says more than how the system ends it.
    let below = frames[..deep].iter().skip(2).copied();
    let at = std::iter::once(signal.at).chain(below).find(|at| !is_the_systems(*at)).unwrap_or(signal.at);
    say(place(Line::new().put(b" in "), at).put(b"\n\n").get());
    for frame in &frames[..deep] {
        say(place(&mut Line::new(), *frame).put(b"\n").get());
    }
    // SAFETY: opened above.
    unsafe { libc::close(file) };
}

/// How the program came here, for one that still has memory.
pub fn frames() -> Vec<String> {
    let mut frames = [std::ptr::null_mut(); FRAMES];
    // SAFETY: the buffer is as long as said.
    let deep = unsafe { libc::backtrace(frames.as_mut_ptr(), FRAMES as c_int) }.max(0) as usize;
    frames[..deep].iter().map(|at| String::from_utf8_lossy(place(&mut Line::new(), *at).get()).into_owned()).collect()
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

/// The library that an address is in, without its folder, and where it begins.
fn library(at: *mut c_void) -> Option<(&'static [u8], usize)> {
    // SAFETY: zeroes are a valid `Dl_info`; the name lives as long as the library is loaded.
    unsafe {
        let mut found: libc::Dl_info = std::mem::zeroed();
        if libc::dladdr(at, &mut found) == 0 || found.dli_fname.is_null() {
            return None;
        }
        let path = std::ffi::CStr::from_ptr(found.dli_fname).to_bytes();
        Some((path.rsplit(|b| *b == b'/').next()?, found.dli_fbase as usize))
    }
}

fn is_the_systems(at: *mut c_void) -> bool {
    let system: [&[u8]; 5] = [b"libc.so", b"libsystem_", b"libstdc++", b"libc++", b"libpthread"];
    library(at).is_some_and(|(name, _)| system.iter().any(|s| name.starts_with(s)))
}

/// `libvulkan_radeon.so+0x1a2b`: the same for everybody with the same version of it.
fn place(line: &mut Line, at: *mut c_void) -> &mut Line {
    match library(at) {
        Some((name, base)) => line.put(name).put(b"+0x").number((at as usize - base) as u64, 16, 1),
        None => line.put(b"0x").number(at as u64, 16, 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_without_memory() {
        let line = |n, base, width| String::from_utf8(Line::new().number(n, base, width).get().to_vec()).expect("text");
        assert_eq!(line(0, 10, 1), "0");
        assert_eq!(line(1_798_231_436_000, 10, 13), "1798231436000");
        assert_eq!(line(42, 10, 5), "00042");
        assert_eq!(line(u64::MAX, 16, 1), "ffffffffffffffff");
        let mut short = Bytes::<4>::new();
        short.put(b"abcdef");
        assert_eq!((short.get(), short.all[3]), (&b"abc"[..], 0));
    }

    #[test]
    fn a_place_is_named_by_its_library() {
        let at = |at: *mut c_void| String::from_utf8(place(&mut Line::new(), at).get().to_vec()).expect("text");
        let here = at(numbers_are_written_without_memory as fn() as *mut c_void);
        assert!(here.contains("+0x") && !here.contains('/'), "{here}");
        assert_eq!(at(16 as *mut c_void), "0x10");
        assert!(is_the_systems(libc::abort as *mut c_void), "{}", at(libc::abort as *mut c_void));
    }
}
