//! What goes wrong leaves a text in the player's folder: a crash, one of a graphics driver too, and a
//! start that failed. It stays on this computer. A page has a button that shows the folder, and whoever
//! wants to tell us of it reads it first and sends it themselves.

use std::backtrace::Backtrace;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

use super::{COMMIT, VERSION, system};

#[cfg(windows)]
mod exceptions;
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
    faults::watch();
    let first = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        faults::free_pointer();
        first(info);
        let place = info.location().map_or(String::new(), |at| format!(" at {at}"));
        let mut text = format!("panic{place}: {}\n", info.payload_as_str().unwrap_or("without words"));
        let thread = std::thread::current();
        let _ = writeln!(text, "thread {}\n", thread.name().unwrap_or("without a name"));
        faults::frames().iter().for_each(|frame| _ = writeln!(text, "{frame}"));
        // The names of functions are only in a program that nobody has packed.
        let named = Backtrace::force_capture().to_string();
        if named.contains("instagib::") {
            let _ = writeln!(text, "\n{named}");
        }
        write(&text);
    }));
}

/// Which card it draws with, now that there is one. Again after another took its place.
pub fn on_card(card: &wgpu::AdapterInfo) {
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
    let file = ready.folder.join(name(now()));
    let names = |of: &[&str]| of.iter().find_map(|name| std::env::var(name).ok()).unwrap_or_default();
    let home = names(if cfg!(windows) { &["USERPROFILE"] } else { &["HOME"] });
    let text = nameless(&format!("{}{text}", ready.head), &home, &names(&["USERNAME", "USER"]));
    match std::fs::create_dir_all(&ready.folder).and_then(|()| std::fs::write(&file, text)) {
        Ok(()) => eprintln!("instagib: see {}", file.display()),
        Err(e) => eprintln!("instagib: {}: {e}", file.display()),
    }
    Some(file).filter(|f| f.exists())
}

/// Without what the player is called on this computer: they may show the text to somebody.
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
fn name(at: u64) -> String {
    format!("crash-{at:013}.txt")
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

    #[test]
    fn a_crash_is_told_once_and_an_old_one_never() {
        let folder = std::env::temp_dir().join(format!("instagib-notes-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let put = |at: u64| std::fs::write(folder.join(name(at)), "x").unwrap();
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
