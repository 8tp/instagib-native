//! What goes wrong leaves a text in the player's folder: a crash, one of a graphics driver too, and a
//! start that failed. It stays on this computer. A page has a button that shows the folder, and whoever
//! wants to tell us of it reads it first and sends it themselves.

use std::backtrace::Backtrace;
use std::fmt::Write as _;
use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

use line::{Bytes, Line};

use super::{COMMIT, VERSION, system};

#[cfg(windows)]
mod exceptions;
mod libraries;
mod line;
#[cfg(unix)]
mod signals;

#[cfg(windows)]
use exceptions as faults;
#[cfg(unix)]
use signals as faults;

/// Texts kept; older ones go.
const KEPT: usize = 10;
/// The time of the last one the player was told of, in milliseconds.
const TOLD: &str = "told";
/// Nobody remembers what they did when an older one was written.
const FRESH: u64 = 7 * 24 * 3600 * 1000;

/// Everything a crash needs that is not about itself. It is made before it is needed, for a crash may
/// leave no memory to make it with.
struct Ready {
    folder: PathBuf,
    /// The text down to where the crash begins.
    head: String,
}

static READY: AtomicPtr<Ready> = AtomicPtr::new(std::ptr::null_mut());
/// One end has one text: after a panic the system ends the program with a signal as well.
static WRITTEN: AtomicBool = AtomicBool::new(false);

/// `None` without a folder, or when there is a text already.
fn ready() -> Option<&'static Ready> {
    if WRITTEN.swap(true, Ordering::AcqRel) { None } else { known() }
}

fn known() -> Option<&'static Ready> {
    // SAFETY: null, or a `Ready` that was leaked and changes no more.
    unsafe { READY.load(Ordering::Acquire).as_ref() }
}

/// The one before stays where it is, for a crash may be reading it: a few hundred bytes, twice in the
/// life of the program.
fn prepare(folder: PathBuf, card: &str) {
    let arch = std::env::consts::ARCH;
    let mut head = format!("Instagib Arena {VERSION} ({COMMIT})\nSystem: {}, {arch}\n", system::name());
    if !card.is_empty() {
        let _ = writeln!(head, "Graphics: {card}");
    }
    READY.store(Box::into_raw(Box::new(Ready { folder, head: head + "\n" })), Ordering::Release);
}

/// Call once, early.
pub fn watch(folder: &Path) {
    tidy(folder);
    prepare(folder.into(), "");
    libraries::watch();
    faults::watch(folder);
    let first = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        faults::free_pointer();
        // Where the program goes on without the thread, nothing ends it.
        if cfg!(any(panic = "abort", test)) {
            faults::hurry();
        }
        let place = info.location().map_or(String::new(), |at| format!(" at {at}"));
        let thread = std::thread::current();
        let (why, thread) = (info.payload_as_str(), thread.name());
        let (why, thread) = (why.unwrap_or("without words"), thread.unwrap_or("without a name"));
        let file = write(&format!("panic{place}: {why}\nthread {thread}\n\n"));
        // From here on it may hang: the system may wait for whoever loads a library.
        first(info);
        let Some(mut file) = file.and_then(|file| OpenOptions::new().append(true).open(file).ok()) else { return };
        let mut text = String::new();
        libraries::look();
        let (frames, deep) = faults::stack();
        for frame in &frames[..deep] {
            let _ = writeln!(text, "{}", String::from_utf8_lossy(libraries::place(&mut Line::new(), *frame).get()));
        }
        // The names of functions are only in a program that nobody has packed.
        let named = Backtrace::force_capture().to_string();
        if named.contains("instagib::") {
            let _ = writeln!(text, "\n{named}");
        }
        let _ = file.write_all(own_words(&text).as_bytes());
    }));
}

/// Which card it draws with, now that there is one. Again after another took its place.
pub fn on_card(card: &wgpu::AdapterInfo) {
    libraries::look();
    let words = format!("{}, {} {} ({:?})", card.name, card.driver, card.driver_info, card.backend);
    if let Some(ready) = known() {
        prepare(ready.folder.clone(), &words.split_whitespace().collect::<Vec<_>>().join(" "));
    }
}

/// A start that failed, or an error the game could not go on with.
pub fn failed(error: &str) -> Option<PathBuf> {
    write(&format!("{error}\n"))
}

fn write(text: &str) -> Option<PathBuf> {
    let ready = ready()?;
    let file = ready.folder.join(String::from_utf8_lossy(file_name(now()).get()).as_ref());
    let text = own_words(&format!("{}{text}", ready.head));
    match std::fs::create_dir_all(&ready.folder).and_then(|()| std::fs::write(&file, text)) {
        Ok(()) => eprintln!("instagib: see {}", file.display()),
        Err(e) => eprintln!("instagib: {}: {e}", file.display()),
    }
    Some(file).filter(|f| f.exists())
}

/// Without what the player is called on this computer: they may show the text to somebody.
fn own_words(text: &str) -> String {
    let names = |of: &[&str]| of.iter().find_map(|name| std::env::var(name).ok()).unwrap_or_default();
    nameless(text, &names(if cfg!(windows) { &["USERPROFILE"] } else { &["HOME"] }), &names(&["USERNAME", "USER"]))
}

fn nameless(text: &str, home: &str, user: &str) -> String {
    let mut text = text.to_string();
    // As it is, and as Rust writes it in quotes.
    for home in [home.replace('\\', "\\\\"), home.into()].iter().filter(|home| home.len() > 3) {
        text = text.replace(home, "~");
    }
    // A short one is part of other words.
    if user.chars().count() > 3 { text.replace(user, "[name]") } else { text }
}

/// Sorts by time.
fn file_name(at: u64) -> Bytes<40> {
    let mut name = Bytes::new();
    name.put(b"crash-").number(at, 10, 13).put(b".txt");
    name
}

/// Milliseconds by the wall clock.
fn now() -> u64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.map_or(0, |d| d.as_millis() as u64)
}

/// The newest last.
fn all(folder: &Path) -> Vec<(u64, PathBuf)> {
    let time = |file: &Path| -> Option<u64> {
        file.file_name()?.to_str()?.strip_prefix("crash-")?.strip_suffix(".txt")?.parse().ok()
    };
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut all: Vec<_> = files.filter_map(|f| Some((time(&f.path())?, f.path()))).collect();
    all.sort();
    all
}

fn tidy(folder: &Path) {
    let mut all = all(folder);
    let extra = all.len().saturating_sub(KEPT);
    all.drain(..extra).for_each(|(_, file)| drop(std::fs::remove_file(file)));
}

/// Is there one that the player was not told of? Once is enough, whatever they do about it.
pub fn is_new(folder: &Path) -> bool {
    let Some((at, _)) = all(folder).pop() else { return false };
    let told = std::fs::read_to_string(folder.join(TOLD)).ok().and_then(|t| t.trim().parse::<u64>().ok());
    if told.is_some_and(|told| at <= told) {
        return false;
    }
    let _ = std::fs::write(folder.join(TOLD), at.to_string());
    now().saturating_sub(at) < FRESH
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Somebody else holds the lock of the memory (Windows) or of the libraries (Linux), and never lets go.
    #[cfg(windows)]
    fn hold_a_lock() {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetProcessHeap() -> *mut std::ffi::c_void;
            fn HeapLock(heap: *mut std::ffi::c_void) -> i32;
        }
        static HELD: AtomicBool = AtomicBool::new(false);
        std::thread::spawn(|| {
            // SAFETY: the heap that is always there.
            HELD.store(unsafe { HeapLock(GetProcessHeap()) } != 0, Ordering::Release);
            loop {
                std::thread::sleep(std::time::Duration::from_secs(60));
            }
        });
        while !HELD.load(Ordering::Acquire) {
            std::thread::yield_now();
        }
    }

    #[cfg(target_os = "linux")]
    fn hold_a_lock() {
        use std::ffi::{c_int, c_void};
        unsafe extern "C" fn stays(_: *mut libc::dl_phdr_info, _: usize, _: *mut c_void) -> c_int {
            loop {
                std::thread::sleep(std::time::Duration::from_secs(60));
            }
        }
        // The first one has the list of them, and the second the lock of all, where it waits for that list.
        // SAFETY: a function of the right type, and a library of the system's.
        std::thread::spawn(|| unsafe { libc::dl_iterate_phdr(Some(stays), std::ptr::null_mut()) });
        std::thread::sleep(std::time::Duration::from_millis(300));
        std::thread::spawn(|| unsafe { libc::dlopen(c"libBrokenLocale.so.1".as_ptr(), libc::RTLD_NOW) } as usize);
        std::thread::sleep(std::time::Duration::from_millis(300));
    }

    /// What a program leaves that ends as `test` says, the name of a test here that calls this as well.
    #[cfg(any(windows, target_os = "linux"))]
    fn note_of(test: &str, ends: impl FnOnce()) -> String {
        const CHILD: &str = "INSTAGIB_TEST_CRASH";
        if let Some(folder) = std::env::var_os(CHILD) {
            watch(Path::new(&folder));
            hold_a_lock();
            ends();
            std::process::exit(0);
        }
        let folder = std::env::temp_dir().join(format!("instagib-crash-{}-{test}", std::process::id()));
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &format!("ship::notes::tests::{test}")])
            .env(CHILD, &folder)
            .spawn()
            .unwrap();
        let begun = std::time::Instant::now();
        let ended = loop {
            if let Some(ended) = child.try_wait().unwrap() {
                break ended;
            }
            if begun.elapsed().as_secs() > 25 {
                child.kill().unwrap();
                panic!("it hangs, and nobody can start the game again");
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        };
        let all = all(&folder);
        let text = std::fs::read_to_string(&all.last().expect("a note").1).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(!ended.success(), "{ended}: {text}");
        text
    }

    /// Not on a Mac, where the system would tell whoever sits at it.
    #[cfg(any(windows, target_os = "linux"))]
    #[test]
    fn a_crash_waits_for_nobody() {
        let text = note_of("a_crash_waits_for_nobody", || {
            // SAFETY: none. It is what has to go wrong.
            unsafe { std::ptr::read_volatile(std::hint::black_box(64) as *const i32) };
        });
        let own = std::env::current_exe().unwrap();
        let what = if cfg!(windows) { "exception 0xc0000005 in " } else { "signal 11 SIGSEGV in " };
        assert!(text.contains(&format!("{what}{}+0x", own.file_name().unwrap().display())), "{text}");
    }

    /// Nor does one of our own. On Windows that lock is the one of the memory, without which there are no words.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_panic_waits_for_nobody() {
        let text = note_of("a_panic_waits_for_nobody", || panic!("as it was asked to"));
        assert!(text.contains(": as it was asked to\nthread ship::notes"), "{text}");
    }

    #[test]
    fn a_crash_is_told_once_and_an_old_one_never() {
        let folder = std::env::temp_dir().join(format!("instagib-notes-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let put = |at: u64| std::fs::write(folder.join(format!("crash-{at:013}.txt")), "x").unwrap();
        assert!(!is_new(&folder));
        put(now() - FRESH - 1);
        assert!(!is_new(&folder), "last month");
        put(now() - 20);
        assert!(is_new(&folder) && !is_new(&folder));
        put(now());
        assert!(is_new(&folder), "another");
        (0..20).for_each(|i| put(now() + i));
        tidy(&folder);
        assert_eq!(all(&folder).len(), KEPT);
        assert!(folder.join(TOLD).exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_note_does_not_say_who_plays() {
        let note = "panic at C:\\Users\\Jo Smith\\x: \"C:\\\\Users\\\\Jo Smith\\\\maps\": of Jo Smith";
        assert_eq!(nameless(note, "C:\\Users\\Jo Smith", "Jo Smith"), "panic at ~\\x: \"~\\\\maps\": of [name]");
        assert_eq!(nameless("a mad map", "", "ma"), "a mad map");
    }
}
