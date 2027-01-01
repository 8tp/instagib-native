//! A player with 0.0.2, a server of their own and real programs. Nothing here has a window.
#![allow(dead_code, reason = "each test program needs another part of it")]

use std::io::PipeReader;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use aim_update::channel::Written;
use aim_update::hex;
use aim_update::testing::{Folder, PROGRAM, Server, Signer, install, own_folder, package, written};
use sha2::{Digest, Sha256};

pub struct Player {
    pub server: Server,
    pub signer: Signer,
    pub folder: Folder,
    pub program: PathBuf,
    /// What the last start and all that came of it had to say.
    said: Mutex<String>,
}

/// The stand-in as this version, with this mood.
pub fn program(version: &str, mood: &str) -> Vec<u8> {
    // On another computer than the one that built it, it lies somewhere else.
    let built = std::env::var_os("AIM_STANDIN").unwrap_or(env!("CARGO_BIN_EXE_standin").into());
    let mut bytes = std::fs::read(built).unwrap();
    bytes.extend(format!("{:<64}", format!(" {version} {} {mood}", build(version))).as_bytes());
    bytes
}

/// Windows keeps the file of a program that has just ended for a moment. And Linux starts none that somebody
/// can still write to: whatever a test beside this one starts while we write it can, until it is somebody else.
#[track_caller]
pub fn patiently<T>(mut what: impl FnMut() -> std::io::Result<T>) -> T {
    let passes = |e: &std::io::Error| cfg!(windows) || e.kind() == std::io::ErrorKind::ExecutableFileBusy;
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        match what() {
            Err(e) if passes(&e) && Instant::now() < end => std::thread::sleep(Duration::from_millis(20)),
            done => return done.unwrap(),
        }
    }
}

fn build(version: &str) -> String {
    format!("abcdef{}", version.rsplit('.').next().unwrap())
}

/// The channel of a version, and its package.
pub fn release(serial: u64, version: &str, mood: &str) -> (Written, Vec<u8>) {
    let bytes = package(&[(PROGRAM, &program(version, mood)), ("new.txt", version.as_bytes())]);
    let mut channel = written(serial, version, &bytes);
    channel.packages.iter_mut().for_each(|p| p.build = build(version));
    (channel, bytes)
}

/// A program and all it has started, which hold the other end of the line.
pub struct Running {
    pub app: Child,
    line: PipeReader,
    #[cfg(windows)]
    all: job::Job,
}

pub fn start(mut command: Command) -> Running {
    let (line, theirs) = std::io::pipe().unwrap();
    command.stderr(theirs);
    let app = patiently(|| command.spawn());
    #[cfg(windows)]
    let all = job::Job::of(&app);
    Running {
        app,
        line,
        #[cfg(windows)]
        all,
    }
}

/// A program and whatever it starts from then on, for Windows.
#[cfg(windows)]
mod job {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

    use windows_sys::Win32::System::JobObjects::{AssignProcessToJobObject, CreateJobObjectW, TerminateJobObject};

    pub struct Job(OwnedHandle);

    impl Job {
        pub fn of(child: &std::process::Child) -> Job {
            // SAFETY: a job without a name or rights of its own; the handle is new and ours.
            let job = unsafe { OwnedHandle::from_raw_handle(CreateJobObjectW(std::ptr::null(), std::ptr::null())) };
            // SAFETY: both handles are open. One that has ended already cannot be taken in.
            unsafe { AssignProcessToJobObject(job.as_raw_handle(), child.as_raw_handle()) };
            Job(job)
        }

        pub fn end(&self) {
            // SAFETY: the handle is open.
            unsafe { TerminateJobObject(self.0.as_raw_handle(), 1) };
        }
    }
}

impl Running {
    /// The power goes. On Windows with all it has started: a program that is ended while it starts
    /// another leaves that one standing there for good, with its file open.
    pub fn cut(&mut self) {
        #[cfg(windows)]
        self.all.end();
        let _ = self.app.kill();
    }

    /// Until it and all it has started have gone, with what they have said.
    pub fn end(mut self) -> String {
        self.app.wait().unwrap();
        let (tell, told) = std::sync::mpsc::channel();
        std::thread::spawn(move || tell.send(std::io::read_to_string(self.line)));
        // A Mac looks through each program before its first start, one after the other, and a small one takes its time.
        told.recv_timeout(Duration::from_secs(180)).expect("it goes on and on").unwrap()
    }
}

/// All of them side by side, eight at a time, since most of the time is waiting.
pub fn each<T: Sync>(all: &[T], test: impl Fn(&T) + Sync) {
    let next = Mutex::new(all.iter());
    let work = || {
        while let Some(one) = { next.lock().unwrap().next() } {
            test(one)
        }
    };
    std::thread::scope(|s| (0..8).for_each(|_| drop(s.spawn(work))));
}

impl Player {
    /// Has 0.0.2, and what the server has is up to the test.
    pub fn new(name: &str) -> Player {
        let folder = Folder::new(&format!("way-{name}"));
        std::fs::create_dir(folder.0.join("player")).unwrap();
        let program = install(&folder.0, "Instagib Arena", &program("0.0.2", "good"));
        // As the app finds out about itself.
        let program = if cfg!(windows) { program } else { program.canonicalize().unwrap() };
        Player { server: Server::start(), signer: Signer::new(1), folder, program, said: Mutex::default() }
    }

    pub fn put(&self, serial: u64, version: &str, mood: &str) {
        let (channel, bytes) = release(serial, version, mood);
        self.server.put(&self.signer, &channel, &bytes);
    }

    pub fn data(&self) -> PathBuf {
        self.folder.0.join("player")
    }

    pub fn command(&self, args: &[&str]) -> Command {
        self.command_in(&self.data(), args)
    }

    pub fn command_in(&self, player: &Path, args: &[&str]) -> Command {
        let mut command = Command::new(&self.program);
        command.arg(player).args(args).stdin(Stdio::null()).stdout(Stdio::null());
        command.env("AIM_TRIAL", format!("{} {}", self.server.origin, self.signer.public()));
        command
    }

    /// The player starts it and closes it once it has looked for updates; then whatever follows.
    pub fn play(&self, args: &[&str]) {
        *self.said.lock().unwrap() = start(self.command(args)).end();
    }

    pub fn play_until(&self, step: &str) {
        let mut command = self.command(&[]);
        command.env("AIM_TRIAL_DIE", step);
        *self.said.lock().unwrap() = start(command).end();
    }

    #[track_caller]
    pub fn until(&self, what: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !what() {
            assert!(Instant::now() < end, "it does not come to that: {}", self.story());
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    pub fn home(&self) -> &Path {
        self.program.ancestors().nth(PROGRAM.split('/').count()).unwrap()
    }

    /// What was started since the last call, and how each of them went.
    pub fn starts(&self) -> Vec<String> {
        let text = std::fs::read_to_string(self.data().join("starts.txt")).unwrap_or_default();
        let _ = std::fs::remove_file(self.data().join("starts.txt"));
        text.lines().map(String::from).collect()
    }

    pub fn packages(&self) -> Vec<PathBuf> {
        let all = std::fs::read_dir(self.data().join("updates")).into_iter().flatten().flatten().map(|e| e.path());
        all.filter(|p| p.extension().is_some_and(|e| e == "package")).collect()
    }

    pub fn log(&self) -> String {
        std::fs::read_to_string(self.data().join("updates/last.txt")).unwrap_or_default()
    }

    pub fn stage(&self) -> String {
        std::fs::read_to_string(self.data().join("stage.txt")).unwrap_or_default()
    }

    /// All there is to read for whoever has to find out why a test went wrong.
    pub fn story(&self) -> String {
        let (said, memory) = (self.said.lock().unwrap(), self.memory());
        format!("\nit came to: {}\nsaid:\n{said}\nremembers: {memory}\nlog:\n{}", self.stage(), self.log())
    }

    /// What the app remembers of the server and of what went wrong.
    pub fn memory(&self) -> serde_json::Value {
        let bytes = std::fs::read(self.data().join("updates/state.json")).unwrap_or_default();
        let sealed: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
        serde_json::from_str(sealed["kept"].as_str().unwrap_or_default()).unwrap_or_default()
    }

    /// Changes of versions that count as failed. After three the player has to do it by hand.
    pub fn failures(&self) -> u64 {
        self.memory()["failures"].as_u64().unwrap_or(0)
    }

    /// In the player's folder, for this copy of the app.
    pub fn own(&self) -> PathBuf {
        own_folder(&self.program, &self.data().join("updates"))
    }

    /// Where a change of versions happens.
    pub fn staging(&self) -> PathBuf {
        if cfg!(target_os = "macos") { self.own() } else { self.home().join(aim_update::names::STAGING) }
    }

    /// As if an earlier start had fetched it.
    pub fn has_fetched(&self, channel: &Written, package: &[u8]) {
        std::fs::create_dir_all(self.data().join("updates")).unwrap();
        let mut memory = self.memory();
        if memory.is_null() {
            memory = serde_json::json!({ "id": "1", "key": "", "serial": 0 });
        }
        memory["ready"] = String::from_utf8(self.signer.seal(channel)).unwrap().into();
        let kept = memory.to_string();
        let sealed = serde_json::json!({ "sum": hex::write(&Sha256::digest(&kept)), "kept": kept });
        std::fs::write(self.data().join("updates/state.json"), sealed.to_string()).unwrap();
        std::fs::write(self.package_file(package), package).unwrap();
    }

    pub fn package_file(&self, package: &[u8]) -> PathBuf {
        self.data().join("updates").join(format!("{}.package", hex::write(&Sha256::digest(package)[..12])))
    }

    /// The program that puts the new version in place, started as the app does it.
    pub fn helper(&self, open: &str) -> Command {
        let mut program = self.program.clone();
        if cfg!(windows) {
            program = self.own().join(PROGRAM);
            std::fs::create_dir_all(program.parent().unwrap()).unwrap();
            std::fs::copy(&self.program, &program).unwrap();
        }
        let mut command = Command::new(program);
        command.args(["--finish-update", "install", open]).arg(self.data()).arg(&self.program).arg(self.data());
        command.current_dir(self.data().join("updates")).stdin(Stdio::null()).stdout(Stdio::null());
        command.env("AIM_TRIAL", format!("{} {}", self.server.origin, self.signer.public()));
        command
    }

    /// The version whose program lies there, if it is that program to the last byte.
    pub fn whole(&self) -> Option<String> {
        let bytes = std::fs::read(&self.program).ok()?;
        let end = String::from_utf8_lossy(&bytes[bytes.len().checked_sub(64)?..]).into_owned();
        let mut words = end.split_whitespace();
        let (version, _, mood) = (words.next()?, words.next()?, words.next()?);
        (bytes == program(version, mood)).then(|| version.to_string())
    }

    /// The version that lies there, with nothing left lying about.
    #[track_caller]
    pub fn is_clean(&self, version: &str) {
        assert_eq!(self.whole().as_deref(), Some(version), "{}", self.story());
        assert!(!self.staging().exists(), "{}", self.story());
        let beside = std::fs::read_to_string(self.home().join("new.txt")).ok();
        assert_eq!(beside.as_deref(), (version != "0.0.2").then_some(version), "a file that is new since 0.0.2");
        let names = |path: &Path| -> Vec<String> {
            std::fs::read_dir(path).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect()
        };
        let left: Vec<_> =
            names(self.home()).into_iter().chain(names(&self.folder.0)).filter(|n| n.starts_with('.')).collect();
        assert_eq!(left, [""; 0], "{}", self.story());
    }
}
