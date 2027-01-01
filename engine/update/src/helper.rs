//! What happens after the app has closed: this same program, started once more without a window,
//! puts the new version in place, or the one before it back. It is always the old version that does
//! both, for only of that one is it known that it runs.

use std::ffi::OsString;
use std::fmt::Display;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use crate::home::{BUNDLE, Home, PROGRAM};
use crate::journal::{self, Build, Journal, State};
use crate::known::Seal;
use crate::memory::Memory;
use crate::names::SAYS;
use crate::offer::{Verdict, judge};
use crate::proof::{BEGINS, UP};
use crate::web::Web;
use crate::{App, Channel, Package, disk, documents, fetch, names, process, swap, unpack};

const CALL: &str = "--finish-update";
const CHECK: &str = "--self-check";

/// Closing the app ends its process soon, and a run is on the disk before that.
const GOING: Duration = Duration::from_secs(20);
/// Whoever wants to play again does not wait for a server.
const QUESTION: Duration = Duration::from_millis(2500);
/// A virus scanner may read all of a program before its first start.
const SELF_CHECK: Duration = Duration::from_secs(if cfg!(feature = "trial") { 10 } else { 20 });
/// The new version looks at its own clock first, which started later than ours.
const GRACE: Duration = UP.checked_div(4).unwrap();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Install,
    Undo,
}

type Done<T> = Result<T, String>;

/// Why a new version did not go in.
enum Stop {
    /// Something was in the way that has nothing to do with it.
    NotNow(String),
    /// The change itself. After a few times the player is told to do it by hand.
    Fault(String),
    /// It is not what the channel says, or does not start here.
    Never(String),
}

fn fault(what: &str) -> impl Fn(std::io::Error) -> Stop {
    move |e| Stop::Fault(format!("{what}: {e}"))
}

fn told(what: &str) -> impl Fn(std::io::Error) -> String {
    move |e| format!("{what}: {e}")
}

/// The first thing a program with an updater does. `Some`: it was started for this, and is done.
/// `load` is whatever has to work before a window can open.
pub fn called(args: &[OsString], app: impl FnOnce(PathBuf) -> App, load: impl FnOnce() -> bool) -> Option<ExitCode> {
    let code = |fine: bool| if fine { ExitCode::SUCCESS } else { ExitCode::FAILURE };
    if args == [CHECK] {
        let app = app(PathBuf::new());
        let fine = load() && writeln!(std::io::stdout(), "{}", says(&app.build())).is_ok();
        return Some(code(fine));
    }
    let (first, rest) = args.split_first()?;
    if first != CALL {
        return None;
    }
    let [what, open, player, program, args @ ..] = rest else { return Some(code(false)) };
    let what = if what == "undo" { What::Undo } else { What::Install };
    let before = swap::Before::this().map_err(|e| format!("its own program: {e}"));
    let job = Job { what, open: open == "open", program: program.into(), args: args.to_vec(), before };
    let app = app(player.into());
    let mut log = Log::new(&app);
    let done = job.run(&app, &mut log);
    log.say(match &done {
        Ok(()) => "done",
        Err(why) => why,
    });
    Some(code(done.is_ok()))
}

fn says(build: &Build) -> String {
    format!("{} {} {}", names::SAYS, build.version, build.build)
}

/// What it takes to start this app once more.
#[derive(Clone)]
pub struct Caller {
    pub app: App,
    pub program: PathBuf,
    pub args: Vec<OsString>,
}

impl Caller {
    /// Makes the one ready that puts the new version in place, which may take a moment.
    pub fn prepare(&self, home: &Home) -> std::io::Result<()> {
        home.make_own()?;
        if cfg!(windows) {
            disk::patiently(|| fs::copy(home.program(), place(home)))?;
        }
        Ok(())
    }

    /// Starts it. It waits until this app has gone.
    pub fn install(&self, home: &Home, open: bool) -> std::io::Result<()> {
        // A program that runs cannot be replaced on Windows, so there a copy does it.
        let helper = if cfg!(windows) { place(home) } else { home.program() };
        self.call(&helper, What::Install, open)
    }

    /// The version before puts itself back and starts. What waits there for it is known by its seal: it may be a
    /// version that somebody else's way back was for, or the one that does not run.
    pub fn undo(&self, home: &Home, seal: &Seal) -> std::io::Result<()> {
        let program = if cfg!(windows) {
            if !seal.is_of(&place(home)) {
                self.bring(home, seal)?;
            }
            place(home)
        } else {
            let waits = swap::waits(home, seal);
            waits.ok_or_else(|| std::io::Error::other("the version before is not there"))?.join(PROGRAM)
        };
        if !self.is_ours(home, &program)? {
            return Err(std::io::Error::other("others could have put the version before there"));
        }
        self.call(&program, What::Undo, true)
    }

    /// On Windows the one that knows the way back lies in the player's folder, under the name of the place where
    /// the app was. When the app was moved since, another one took its place or that folder was cleared, the same
    /// program still waits beside it.
    fn bring(&self, home: &Home, seal: &Seal) -> std::io::Result<()> {
        let (waits, place) = (swap::old(home.staging()).join(PROGRAM), place(home));
        if !disk::is_mine(home.staging())? || !disk::is_straight(home.root(), &waits) {
            return Err(std::io::Error::other("others could have put the version before there"));
        }
        home.make_own()?;
        let half = place.with_extension("half");
        disk::patiently(|| fs::copy(&waits, &half))?;
        if !seal.is_of(&half) {
            let _ = fs::remove_file(half);
            return Err(std::io::Error::other("the version before is not there"));
        }
        disk::put(&half, &place)
    }

    /// Whether only we can have put this program there, in which the version before waits for the way back.
    fn is_ours(&self, home: &Home, program: &Path) -> std::io::Result<bool> {
        let (updates, beside) = (std::path::absolute(self.app.updates())?, swap::beside(home));
        let (from, closed) = if program.starts_with(&updates) {
            (updates.parent().unwrap_or(&updates), vec![&*updates, home.own()])
        } else if program.starts_with(home.staging()) {
            (home.root(), vec![home.staging()])
        } else {
            (beside.parent().unwrap_or(&beside), vec![&*beside])
        };
        for folder in closed {
            if !disk::is_mine(folder)? {
                return Ok(false);
            }
        }
        Ok(disk::is_straight(from, program))
    }

    fn call(&self, helper: &Path, what: What, open: bool) -> std::io::Result<()> {
        let what = if what == What::Undo { "undo" } else { "install" };
        let mut all: Vec<OsString> = [CALL, what, if open { "open" } else { "quit" }].map(OsString::from).into();
        all.extend([std::path::absolute(&self.app.player)?.into(), self.program.clone().into()]);
        all.extend_from_slice(&self.args);
        process::open(helper, &self.app.updates(), &all).map(drop)
    }
}

/// On Windows a program that runs cannot be replaced: there a copy of it does all this, from the player's folder.
pub fn place(home: &Home) -> PathBuf {
    home.own().join(PROGRAM)
}

/// Whether the program that lies there says that it is this app. An error: nobody can say at this moment.
pub fn is_there(app: &App, home: &Home) -> std::io::Result<bool> {
    let said = process::ask(&home.program(), &app.updates(), CHECK, SELF_CHECK);
    said.map(|said| said == Ok(says(&app.build()))).map_err(|e| {
        eprintln!("{SAYS}: which version is there: {e}");
        ErrorKind::ResourceBusy.into()
    })
}

/// The last attempt, in a file for whoever has to find out what happened, with the seconds it took.
struct Log(Option<File>, Instant);

impl Log {
    fn new(app: &App) -> Log {
        let _ = disk::private_folder(&app.updates());
        Log(File::create(app.updates().join("last.txt")).ok(), Instant::now())
    }

    fn say(&mut self, what: impl Display) {
        if let Some(file) = &mut self.0 {
            let _ = writeln!(file, "{:7.3} {what}", self.1.elapsed().as_secs_f64());
        }
    }
}

/// What the new version has to say of itself.
#[derive(Clone, Copy, Default)]
struct Word {
    /// It ends the journal when it runs.
    ran: bool,
    failed: bool,
    shown: bool,
}

impl Word {
    /// What cannot be read at this moment says nothing new.
    fn now(self, home: &Home) -> Word {
        match Journal::find(home.staging()) {
            Ok(None) => Word { ran: true, ..self },
            Ok(Some(journal)) => Word { failed: journal.state == State::Failed, shown: journal.shown, ..self },
            Err(_) => self,
        }
    }
}

struct Job {
    what: What,
    /// The player wants to go on, so an app is started at the end, whatever came of it.
    open: bool,
    program: PathBuf,
    args: Vec<OsString>,
    before: Done<swap::Before>,
}

/// One lock for each player's folder, which the app takes too, and one beside the app.
struct Turn {
    _player: File,
    _home: Hold,
}

impl Job {
    fn run(&self, app: &App, log: &mut Log) -> Done<()> {
        let home = Home::of(&self.program, &app.updates()).ok_or("this is no place of ours")?;
        let gone = frees(&app.running(), GOING);
        log.say(format_args!("{:?} in {}", self.what, home.root().display()));
        let turn = if gone { take_turn(app, &home) } else { Err("the app is still there".into()) };
        let done = match self.what {
            What::Undo => return self.back(app, &home, turn, log),
            What::Install => turn.and_then(|turn| install(app, &home, turn, log)),
        };
        if !self.open {
            return done.map(drop);
        }
        match done {
            Ok(turn) => self.watch(app, &home, turn, log),
            Err(why) => {
                // Nothing has changed, and the player goes on with what they had.
                self.start(&home, log)?;
                Err(why)
            }
        }
    }

    fn start(&self, home: &Home, log: &mut Log) -> Done<std::process::Child> {
        log.say("starts the app");
        let folder = home.root().parent().unwrap_or(home.root());
        process::open(&home.program(), folder, &self.args).map_err(told("the app does not start"))
    }

    /// Stays until the new version has shown that it runs, or has not.
    fn watch(&self, app: &App, home: &Home, turn: Turn, log: &mut Log) -> Done<()> {
        // The new version sees to updates from here on.
        let Turn { _player, _home } = turn;
        drop(_player);
        let mut child = match self.start(home, log) {
            Ok(child) => child,
            Err(why) => {
                log.say(why);
                drop(_home);
                return self.back(app, home, take_turn(app, home), log);
            }
        };
        let mut word = Word::default();
        // Up to its first turn it may take as long as it gives itself, and then there is a moment more.
        let mut status = process::wait(&mut child, BEGINS + GRACE, || {
            word = word.now(home);
            word.ran || word.failed || word.shown
        });
        word = word.now(home);
        if matches!(status, Ok(None)) && word.shown && !word.ran && !word.failed {
            status = process::wait(&mut child, UP, || {
                word = word.now(home);
                word.ran || word.failed
            });
        }
        let status = status.map_err(told("the new version is lost"))?;
        let Word { ran, failed, shown } = word.now(home);
        let hangs = status.is_none() && !ran && !shown;
        log.say(format_args!("the new version: {status:?}, ran {ran}, failed {failed}, shown {shown}"));
        if !(failed || hangs || status.is_some_and(process::fell_over)) {
            // From here on it sees for itself whether it runs.
            swap::clear(home);
            return Ok(());
        }
        process::end(&mut child);
        drop(_home);
        self.back(app, home, take_turn(app, home), log)
    }

    /// The version before comes back, or this one stays. Either way there is an app afterwards.
    fn back(&self, app: &App, home: &Home, turn: Done<Turn>, log: &mut Log) -> Done<()> {
        let done = turn.and_then(|turn| {
            let done = self.undo(app, home, log);
            drop(turn);
            done
        });
        // It was counted because it might die, and it has not: whatever is in the way now may go.
        if done.is_err() && self.what == What::Undo {
            let journal = Journal::find(home.staging()).ok().flatten();
            if let Some(mut journal) = journal.filter(|journal| journal.from == app.build()) {
                journal.uncount_undo(home.staging());
            }
        }
        let why = match done {
            Ok(()) if self.open => return self.start(home, log).map(drop),
            Ok(()) => return Ok(()),
            Err(why) => why,
        };
        if self.open {
            log.say("no way back, so this one stays");
            let folder = home.root().parent().unwrap_or(home.root());
            process::open_to_stay(&home.program(), folder, &self.args).map_err(told("the app does not start"))?;
        }
        Err(why)
    }

    /// Back to the version before, which is not told of the new one again. Whatever is in the way, the next start
    /// may have more luck. It takes a turn.
    fn undo(&self, app: &App, home: &Home, log: &mut Log) -> Done<()> {
        let journal = Journal::find(home.staging()).map_err(told("the journal"))?;
        let mut journal = journal.ok_or("there is nothing to undo")?;
        if journal.from != app.build() {
            return Err("this is not the version before".into());
        }
        log.say(format_args!("back from {} to {}", says(&journal.to), says(&journal.from)));
        let before = self.before.as_ref()?;
        // A disk that takes no note of it may still change names.
        journal.state = State::Failed;
        journal.note(home.staging());
        crate::step("undoing");
        // From here on the journal is as it stays.
        journal::give_all_room(home.staging());
        before.mend(home, &journal.seal).map_err(told("the version before"))?;
        documents::put_back(app, &journal);
        // On a Mac one step is all there is to it, and it must not be taken twice.
        let is_back = BUNDLE && journal.seal.is_on(home.root());
        swap::back(home, &journal, !is_back).map_err(told("the way back"))?;
        // Until all of it is there, the journal stays, and with it the way.
        if !journal.seal.is_on(home.root()) {
            return Err("the version before did not get to its place".into());
        }
        crate::step("undone");
        let note = |journal: &_| Memory::open(&app.updates()).and_then(|mut memory| gave_up(&mut memory, journal));
        if let Err(e) = swap::settle(home, &journal.from, || Ok(true), note) {
            log.say(format_args!("it may come once more: {e}"));
        }
        Ok(())
    }
}

pub fn gave_up(memory: &mut Memory, journal: &Journal) -> std::io::Result<()> {
    journal.to.version.parse().map_or(Ok(()), |version| memory.give_up(version))
}

/// Alone with what is known from earlier starts, which is written over as a whole.
pub fn with_memory(app: &App, what: impl FnOnce(&mut Memory) -> std::io::Result<()>) -> Done<()> {
    let _player = lock_player(app)?;
    Memory::open(&app.updates()).and_then(|mut memory| what(&mut memory)).map_err(told("what is known"))
}

/// Whether nobody holds this lock, now or in a while. It is let go at once: a start of the app at
/// this moment must find it free.
pub fn frees(lock: &Path, within: Duration) -> bool {
    let nap = Duration::from_millis(20);
    for _ in 0..=within.as_millis() / nap.as_millis() {
        // No such file: the app has never run with this folder.
        if File::open(lock).map_or(true, |f| f.try_lock().is_ok()) {
            return true;
        }
        std::thread::sleep(nap);
    }
    false
}

fn take_turn(app: &App, home: &Home) -> Done<Turn> {
    let player = lock_player(app)?;
    let home = hold(home).ok_or("another copy is at it")?;
    Ok(Turn { _player: player, _home: home })
}

fn lock_player(app: &App) -> Done<File> {
    let updates = app.updates();
    disk::private_folder(&updates).map_err(told("the folder for updates"))?;
    let player = File::create(updates.join("lock")).map_err(told("the lock"))?;
    for left in (0..100).rev() {
        match player.try_lock() {
            Ok(()) => break,
            Err(_) if left == 0 => return Err("the app is there again".into()),
            Err(_) => std::thread::sleep(Duration::from_millis(50)),
        }
    }
    Ok(player)
}

/// The lock on the app. The folder it lies in goes with it, once there is nothing else in it.
pub struct Hold {
    lock: Option<File>,
    staging: PathBuf,
    /// On a Mac each player has a folder of their own for this, and the app may be everybody's.
    _app: Option<File>,
}

impl Drop for Hold {
    fn drop(&mut self) {
        // Windows keeps the name of an open file, and with it the folder.
        self.lock = None;
        let lock = self.staging.join("lock");
        let is_empty = fs::read_dir(&self.staging).is_ok_and(|all| all.flatten().all(|e| e.path() == lock));
        if cfg!(windows) && is_empty {
            // It is gone already where everything was cleared.
            let _ = fs::remove_file(lock);
            let _ = fs::remove_dir(&self.staging);
        }
    }
}

/// The one who has it may be about to go.
pub fn hold_soon(home: &Home) -> Option<Hold> {
    (0..50).find_map(|look| {
        if look > 0 {
            std::thread::sleep(Duration::from_millis(20));
        }
        hold(home)
    })
}

/// For everybody who changes something about the app.
pub fn hold(home: &Home) -> Option<Hold> {
    let staging = home.staging();
    // What was open to others until now may say what they want.
    let is_to_believe = match disk::is_mine(staging) {
        Err(e) if e.kind() != ErrorKind::NotFound => return None,
        known => known.unwrap_or(true),
    };
    if BUNDLE {
        home.make_own().ok()?;
    }
    match fs::create_dir(staging) {
        Err(e) if e.kind() != ErrorKind::AlreadyExists => return None,
        _ => disk::private_folder(staging).ok()?,
    }
    // One that somebody else has made could be changed by them while we work in it.
    if !disk::is_mine(staging).unwrap_or(false) || !is_to_believe && Journal::end(staging).is_err() {
        return None;
    }
    let lock = File::create(staging.join("lock")).ok()?;
    // One who has just gone may have taken the file along.
    let is_ours = lock.try_lock().is_ok() && staging.join("lock").exists();
    let app = if BUNDLE { Some(File::open(home.root()).ok().filter(|app| app.try_lock().is_ok())?) } else { None };
    is_ours.then(|| Hold { lock: Some(lock), staging: staging.into(), _app: app })
}

fn install(app: &App, home: &Home, turn: Turn, log: &mut Log) -> Done<Turn> {
    if !Journal::is_over(home.staging()) {
        return Err("the last one is not settled".into());
    }
    let mut memory = Memory::open(&app.updates()).map_err(told("what is known"))?;
    let done = change(app, home, &mut memory, log);
    if done.is_err() {
        swap::clear(home);
    }
    done.map(|()| turn)
}

fn change(app: &App, home: &Home, memory: &mut Memory, log: &mut Log) -> Done<()> {
    let (channel, package) = still_wanted(app, memory)?;
    log.say(format_args!("{} {} is still the one", channel.version, package.build));
    match put_in(app, home, &package, Build::new(channel.version, &package.build), log) {
        Ok(()) => {
            // Of a full disk the new version hears when it asks again what is new.
            let _ = memory.installed(&channel);
            fetch::sweep(&app.updates(), &[]);
            log.say("the new version is in place");
            Ok(())
        }
        Err(Stop::NotNow(why)) => Err(why),
        Err(Stop::Fault(why)) => {
            let _ = memory.count_failure(channel.version);
            Err(why)
        }
        // The next version is asked for again; this one would only do the same.
        Err(Stop::Never(why)) => {
            let _ = memory.give_up(channel.version);
            fetch::sweep(&app.updates(), &[]);
            Err(why)
        }
    }
}

/// The package that waits, if the server still names it at this moment.
fn still_wanted(app: &App, memory: &mut Memory) -> Done<(Channel, Package)> {
    let waits = memory.ready(&app.trust).ok_or("nothing waits here")?;
    let web = Web::new(app.trust.clone(), app.version);
    let bytes = web.channel(QUESTION).map_err(|e| e.to_string())?;
    let channel = memory.take(&bytes, &app.trust).map_err(|e| e.to_string())?;
    let me = app.me(memory);
    let Verdict::Get(package) = judge(&channel, &me, memory.gave_up(channel.version), memory.is_wanted()) else {
        return Err("it is held back now".into());
    };
    let same = channel.version == waits.version && waits.package(app.system) == Some(&package);
    if same { Ok((channel, package)) } else { Err("another version is out by now".into()) }
}

fn put_in(app: &App, home: &Home, package: &Package, to: Build, log: &mut Log) -> Result<(), Stop> {
    let files = make_ready(app, home.staging(), package)?;
    log.say("unpacked");
    check(app, home.staging(), &to, log)?;
    replace(app, home, files, to)
}

/// Takes away what an earlier attempt has left. A program in it that never ended keeps its file on
/// Windows, but not the name.
fn make_room(staging: &Path, name: &str) {
    let folder = staging.join(name);
    if fs::remove_dir_all(&folder).is_err() && folder.exists() {
        let _ = fs::rename(folder.join(PROGRAM), staging.join(format!("gone-{}", std::process::id())));
        let _ = fs::remove_dir_all(&folder);
    }
}

/// The new version lies there whole.
fn make_ready(app: &App, staging: &Path, package: &Package) -> Result<Vec<String>, Stop> {
    ["new.tmp", "new", "old.tmp", "old"].iter().for_each(|left| make_room(staging, left));
    let file = fetch::place(&app.updates(), package);
    let bytes = fetch::signed_bytes(&file, package).map_err(|e| Stop::Fault(e.to_string()))?;
    let half = staging.join("new.tmp");
    let files = unpack::unpack(&bytes, &half).map_err(fault("unpacking"))?;
    drop(bytes);
    crate::step("unpacked");
    if !files.iter().any(|f| f == PROGRAM) {
        return Err(Stop::Never("there is no program in it".into()));
    }
    let whole = swap::new(staging);
    disk::put(&half, &whole).and_then(|()| disk::sync_folder(staging)).map_err(fault("unpacking"))?;
    Ok(files)
}

fn ask(app: &App, folder: &Path) -> std::io::Result<process::Answer> {
    process::ask(&folder.join(PROGRAM), &app.updates(), CHECK, SELF_CHECK)
}

/// The new program starts here, and is the build the channel names.
fn check(app: &App, staging: &Path, new: &Build, log: &mut Log) -> Result<(), Stop> {
    let said = ask(app, &swap::new(staging));
    if let Ok(said) = &said {
        log.say(format_args!("it says: {said:?}"));
    }
    crate::step("checked");
    match said {
        Ok(Ok(said)) if said == says(new) => Ok(()),
        Ok(Ok(_)) => Err(Stop::Never("that is not what the channel says".into())),
        // The player closes the game and then the computer, which ends whatever runs.
        Ok(Err(status)) if process::was_ended(status) => {
            Err(Stop::NotNow(format!("its own check was ended from outside: {status}")))
        }
        Ok(Err(status)) => Err(Stop::Never(format!("its own check ended with {status}"))),
        // Late is not broken, and neither is one that could not be asked: a virus scanner may have it.
        Err(e) if e.kind() == ErrorKind::TimedOut => Err(Stop::Fault("its own check takes too long".into())),
        Err(e) => Err(Stop::Fault(format!("its own check: {e}"))),
    }
}

fn replace(app: &App, home: &Home, files: Vec<String>, to: Build) -> Result<(), Stop> {
    documents::keep(app).map_err(fault("the copies of the settings"))?;
    let journal = swap::prepare(home, files, app.build(), to).map_err(fault("the way back"))?;
    crate::step("prepared");
    // On a Mac somebody with another player's folder may have changed the app since we were started.
    if BUNDLE && ask(app, &swap::old(home.staging())).map_err(fault("the way back"))? != Ok(says(&app.build())) {
        return Err(Stop::NotNow("another version is here by now".into()));
    }
    if !frees(&app.running(), Duration::ZERO) || process::is_open(&home.program()) {
        return Err(Stop::NotNow("the app is there again".into()));
    }
    swap::go(home, &journal).map_err(|e| {
        let why = format!("the swap: {e}");
        if process::is_open(&home.program()) { Stop::NotNow(why) } else { Stop::Fault(why) }
    })
}
