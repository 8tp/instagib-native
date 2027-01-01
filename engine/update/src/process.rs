//! Other programs: the one that changes the files once the app has gone, and the app after it.

use std::ffi::OsString;
use std::io::{self, Read};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use crate::disk;
use crate::names::STAYS;

const LOOK: Duration = Duration::from_millis(20);

/// A program that outlives this one and takes nothing of it along: no console, no signal meant for
/// us, and not the folder we stand in, which could not be changed otherwise.
fn apart(program: &Path, folder: &Path) -> Command {
    let mut command = Command::new(program);
    // It is for one start, not for what that starts.
    command.env_remove(STAYS);
    command.current_dir(folder).stdin(Stdio::null()).stdout(Stdio::null());
    // A test sees by its end of this line when the last of them has gone.
    command.stderr(if cfg!(feature = "trial") { Stdio::inherit() } else { Stdio::null() });
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::{CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW};
        std::os::windows::process::CommandExt::creation_flags(
            &mut command,
            CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW,
        );
    }
    command
}

pub fn open(program: &Path, folder: &Path, args: &[OsString]) -> io::Result<Child> {
    spawn(apart(program, folder).args(args))
}

/// The version that stays, because the one before it could not come back.
pub fn open_to_stay(program: &Path, folder: &Path, args: &[OsString]) -> io::Result<Child> {
    spawn(apart(program, folder).args(args).env(STAYS, "1"))
}

/// A sign and no order: all it does is keep this start from trying the way back again.
pub fn is_to_stay() -> bool {
    std::env::var_os(STAYS).is_some()
}

fn spawn(command: &mut Command) -> io::Result<Child> {
    // A good version goes back when it does not start, so that must not hang on a virus scanner.
    let child = disk::patiently(|| command.spawn())?;
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
        // SAFETY: a number goes in. The player has just used the app, so its window may come in front.
        unsafe { AllowSetForegroundWindow(child.id()) };
    }
    Ok(child)
}

/// What a program says of itself, or how it ended if not well.
pub type Answer = Result<String, ExitStatus>;

/// An error: it could not be asked, or did not answer in time. That says nothing about the program.
pub fn ask(program: &Path, folder: &Path, question: &str, limit: Duration) -> io::Result<Answer> {
    let mut command = apart(program, folder);
    command.arg(question).stdout(Stdio::piped());
    let mut child = disk::patiently(|| command.spawn())?;
    match wait(&mut child, limit, || false)? {
        Some(status) if status.success() => {}
        Some(status) => return Ok(Err(status)),
        None => {
            end(&mut child);
            return Err(io::ErrorKind::TimedOut.into());
        }
    }
    let mut said = String::new();
    let from = child.stdout.take().ok_or(io::ErrorKind::BrokenPipe)?;
    from.take(1000).read_to_string(&mut said)?;
    Ok(Ok(said.trim().into()))
}

/// `None`: it still runs after so long, or `enough` says that this will do. The time is counted
/// here, in short sleeps, so that a computer that is asleep itself takes nothing from it. Where there is
/// much to do, and on a Mac that saves power, a short one takes its time, and that counts.
pub fn wait(child: &mut Child, limit: Duration, mut enough: impl FnMut() -> bool) -> io::Result<Option<ExitStatus>> {
    const MOST: Duration = LOOK.saturating_mul(5);
    let mut waited = Duration::ZERO;
    while waited < limit {
        let began = Instant::now();
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        if enough() {
            return Ok(None);
        }
        std::thread::sleep(LOOK);
        waited += began.elapsed().min(MOST);
    }
    child.try_wait()
}

/// Whether somebody has this program open, in another account perhaps, and it cannot be replaced.
/// One that has just ended may take a moment to go.
pub fn is_open(program: &Path) -> bool {
    /// ERROR_SHARING_VIOLATION
    const TAKEN: i32 = 32;
    let is_taken = || {
        cfg!(windows)
            && std::fs::File::options().write(true).open(program).is_err_and(|e| e.raw_os_error() == Some(TAKEN))
    };
    (0..100).all(|_| {
        let taken = is_taken();
        if taken {
            std::thread::sleep(LOOK);
        }
        taken
    })
}

/// Ends this program at once, whatever its other threads are stuck in.
pub fn leave() -> ! {
    // SAFETY: it asks nothing of anybody, and does not come back.
    #[cfg(unix)]
    unsafe {
        libc::_exit(1)
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
        // SAFETY: this process's own handle.
        unsafe { TerminateProcess(GetCurrentProcess(), 1) };
        std::process::abort()
    }
}

pub fn end(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// Whether a program fell over by itself. Being closed by the player, by the system that shuts
/// down or by its tools is no such thing.
#[cfg(unix)]
pub fn fell_over(status: ExitStatus) -> bool {
    use std::os::unix::process::ExitStatusExt;
    let own = [libc::SIGSEGV, libc::SIGBUS, libc::SIGABRT, libc::SIGILL, libc::SIGFPE, libc::SIGTRAP, libc::SIGSYS];
    status.signal().is_some_and(|signal| own.contains(&signal))
}

#[cfg(not(unix))]
pub fn fell_over(status: ExitStatus) -> bool {
    // The errors of Windows itself begin here; a program that is ended gets a small number.
    status.code().is_some_and(|code| code as u32 >= 0xC000_0000) && !was_ended(status)
}

/// Whether somebody else ended it, which says nothing about the program. On Windows a tool may give it any number,
/// and then nobody can tell.
#[cfg(unix)]
pub fn was_ended(status: ExitStatus) -> bool {
    use std::os::unix::process::ExitStatusExt;
    status.signal().is_some() && !fell_over(status)
}

#[cfg(not(unix))]
pub fn was_ended(status: ExitStatus) -> bool {
    /// Ctrl+C or the console's window, a start while the player signs out, and what the system ends then.
    const CLOSED: [u32; 3] = [0xC000_013A, 0xC000_0142, 0x4001_0004];
    status.code().is_some_and(|code| CLOSED.contains(&(code as u32)))
}

#[cfg(all(test, unix))]
mod time {
    use super::*;

    #[test]
    fn a_wait_takes_as_long_as_it_says_where_each_look_takes_its_time() {
        // How often it looks within a second. However slow this computer is, that says what was counted.
        let looks = |each: u64| {
            let (mut child, mut looks) = (Command::new("sleep").arg("60").spawn().unwrap(), 0);
            let enough = || {
                looks += 1;
                std::thread::sleep(Duration::from_millis(each));
                false
            };
            assert!(wait(&mut child, Duration::from_secs(1), enough).unwrap().is_none());
            end(&mut child);
            looks
        };
        assert!((10..=12).contains(&looks(70)));
        // A computer that sleeps for most of it.
        assert_eq!(looks(300), 10);
    }
}

/// A Mac starts it, and ends it at once: somebody could have changed what is signed.
#[cfg(all(test, not(target_os = "macos")))]
mod tests {
    use super::*;
    use crate::testing::Folder;

    #[test]
    fn a_program_that_is_still_being_written_is_waited_for() {
        let folder = Folder::new("busy");
        let program = folder.0.join("busy.exe");
        std::fs::copy(std::env::current_exe().unwrap(), &program).unwrap();
        // This very program says with it how it is to be called.
        const QUESTION: &str = "--help";
        let asked = || ask(&program, &folder.0, QUESTION, Duration::from_secs(60)).unwrap().unwrap();
        let opened = || open(&program, &folder.0, &[QUESTION.into()]).unwrap().wait().unwrap().to_string();
        for start in [&asked as &dyn Fn() -> String, &opened] {
            let writes = std::fs::File::options().write(true).open(&program).unwrap();
            std::thread::scope(|s| {
                s.spawn(move || {
                    std::thread::sleep(Duration::from_millis(300));
                    drop(writes);
                });
                let said = start();
                assert!(said.starts_with("Usage") || said.ends_with(": 0"), "{said}");
            });
        }
    }
}
