//! One copy of the app for one player's folder. A second start brings the
//! first to the front, hands it the link it was started for and ends, or waits
//! its turn while the first closes.

use std::fs::{File, OpenOptions, TryLockError};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// For how long a start waits for a copy that is closing.
const GOING: Duration = Duration::from_secs(6);
/// What a second start was started for. It lies beside the lock, where only this player's programs write.
const LINK: &str = "link";
/// Bytes of it that are read. `link.rs` has the last word on what it may be.
const LONGEST: u64 = 1024;

/// We are the only one, for as long as this lives.
pub struct Front {
    _lock: File,
    bell: Option<bell::Bell>,
    leaving: Leaving,
}

/// Says that this copy is on its way out: another start need not call it.
pub struct Leaving(PathBuf);

impl Leaving {
    pub fn say(&self) {
        let _ = File::create(&self.0);
    }
}

/// `None`: another copy runs and has been told to come forward, and where `link` leads.
pub fn front(folder: &Path, link: Option<&str>) -> Result<Option<Front>, String> {
    let told = |e: std::io::Error| format!("{}: {e}", folder.display());
    std::fs::create_dir_all(folder).map_err(told)?;
    let lock =
        OpenOptions::new().create(true).truncate(false).write(true).open(folder.join("running")).map_err(told)?;
    let leaving = Leaving(folder.join("leaving"));
    match patient(&lock, &leaving.0) {
        Ok(()) => {
            // Said by the copy before us.
            let _ = std::fs::remove_file(&leaving.0);
            // Of a start that nobody heard.
            let _ = std::fs::remove_file(folder.join(LINK));
            Ok(Some(Front { bell: bell::Bell::hang(folder), _lock: lock, leaving }))
        }
        Err(TryLockError::WouldBlock) => {
            let said = folder.join(LINK);
            let done = match link {
                Some(link) => std::fs::write(said, link),
                None => std::fs::remove_file(said).or(Ok(())),
            };
            done.unwrap_or_else(|e| eprintln!("instagib: the link stays here: {e}"));
            bell::ring(folder);
            Ok(None)
        }
        // A folder on a network drive that knows no locks: better two copies
        // than none.
        Err(TryLockError::Error(e)) if e.kind() == ErrorKind::Unsupported => {
            Ok(Some(Front { bell: None, _lock: lock, leaving }))
        }
        Err(TryLockError::Error(e)) => Err(told(e)),
    }
}

/// Whether a copy runs with this folder. Nothing is written there, and nobody is called.
pub fn is_open(folder: &Path) -> bool {
    let wait = |lock: File| matches!(patient(&lock, &folder.join("leaving")), Err(TryLockError::WouldBlock));
    File::open(folder.join("running")).is_ok_and(wait)
}

/// An update that has just ended may have looked at the lock at that very moment, and a copy whose
/// window is gone needs a moment for the graphics card.
fn patient(lock: &File, leaving: &Path) -> Result<(), TryLockError> {
    let start = Instant::now();
    loop {
        let taken = lock.try_lock();
        let limit = if leaving.exists() { GOING } else { Duration::from_millis(50) };
        if !matches!(taken, Err(TryLockError::WouldBlock)) || start.elapsed() >= limit {
            return taken;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

impl Front {
    pub fn leaving(&self) -> Leaving {
        Leaving(self.leaving.0.clone())
    }

    /// Call `each` whenever another start asks for us, with the link it was given.
    pub fn listen(&mut self, each: impl Fn(Option<String>) + Send + 'static) {
        if let Some(bell) = self.bell.take() {
            let link = self.leaving.0.with_file_name(LINK);
            let each = move || each(take(&link));
            let _ = std::thread::Builder::new().name("front".into()).spawn(move || bell.wait(&each));
        }
    }
}

fn take(link: &Path) -> Option<String> {
    let mut text = String::new();
    let read = File::open(link).and_then(|file| file.take(LONGEST).read_to_string(&mut text));
    let _ = std::fs::remove_file(link);
    read.is_ok().then_some(text).filter(|text| !text.is_empty())
}

#[cfg(unix)]
mod bell {
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::{Path, PathBuf};

    fn place(folder: &Path) -> PathBuf {
        folder.join("front.sock")
    }

    pub struct Bell(UnixListener);

    impl Bell {
        /// `None` when the folder's path is too long for a socket: then a
        /// second start only ends.
        pub fn hang(folder: &Path) -> Option<Bell> {
            // Left by a copy that did not end well; we hold the lock.
            let _ = std::fs::remove_file(place(folder));
            UnixListener::bind(place(folder)).ok().map(Bell)
        }

        pub fn wait(self, each: &dyn Fn()) {
            for caller in self.0.incoming() {
                if caller.is_ok() {
                    each();
                }
            }
        }
    }

    pub fn ring(folder: &Path) {
        let _ = UnixStream::connect(place(folder));
    }
}

#[cfg(windows)]
mod bell {
    use std::hash::{DefaultHasher, Hash, Hasher};
    use std::path::Path;
    use std::ptr::null;

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject};
    use windows_sys::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};

    pub struct Bell(isize);

    fn open(folder: &Path) -> HANDLE {
        let mut hash = DefaultHasher::new();
        folder.canonicalize().unwrap_or_else(|_| folder.into()).hash(&mut hash);
        let name: Vec<u16> = format!("Local\\Instagib-Arena-front-{:016x}\0", hash.finish()).encode_utf16().collect();
        // SAFETY: `name` ends in a zero and lives through the call. Opens the
        // event when it exists already.
        unsafe { CreateEventW(null(), 0, 0, name.as_ptr()) }
    }

    impl Bell {
        pub fn hang(folder: &Path) -> Option<Bell> {
            let event = open(folder);
            (!event.is_null()).then_some(Bell(event as isize))
        }

        pub fn wait(self, each: &dyn Fn()) {
            // SAFETY: our own event, open as long as the process.
            while unsafe { WaitForSingleObject(self.0 as HANDLE, INFINITE) } == WAIT_OBJECT_0 {
                each();
            }
        }
    }

    pub fn ring(folder: &Path) {
        let event = open(folder);
        if event.is_null() {
            return;
        }
        // SAFETY: a live event. The player has just started us, so we may
        // hand the right to come forward to the first copy.
        unsafe {
            AllowSetForegroundWindow(ASFW_ANY);
            SetEvent(event);
            CloseHandle(event);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn a_start_waits_for_a_copy_that_is_closing() {
        let folder = std::env::temp_dir().join(format!("instagib-front-leaving-{}", std::process::id()));
        let first = front(&folder, None).expect("a folder").expect("nobody else");
        first.leaving().say();
        let closing = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(400));
            drop(first);
        });
        let second = front(&folder, None).expect("a folder").expect("its turn has come");
        closing.join().expect("closed");
        let start = Instant::now();
        assert!(front(&folder, None).expect("a folder").is_none(), "the second is there to stay");
        assert!(start.elapsed() < GOING / 2, "and a third is told so at once");
        drop(second);
        std::fs::remove_dir_all(&folder).expect("ours to remove");
    }

    #[test]
    fn the_second_calls_the_first() {
        let folder = std::env::temp_dir().join(format!("instagib-front-{}", std::process::id()));
        let mut first = front(&folder, None).expect("a folder").expect("nobody else");
        let (tell, told) = channel();
        first.listen(move |link| tell.send(link).expect("we wait"));
        for link in [None, Some("instagib://join/KJ4PX"), None] {
            assert!(front(&folder, link).expect("a folder").is_none());
            let heard = told.recv_timeout(Duration::from_secs(5)).expect("called");
            assert_eq!(heard.as_deref(), link);
        }
        drop(first);
        assert!(front(&folder, None).expect("a folder").is_some(), "free again");
        std::fs::remove_dir_all(&folder).expect("ours to remove");
    }
}
