//! When to look, and what the app may know of it. One thread, which sleeps nearly always.

use std::fs::{File, TryLockError};
use std::io::{self, ErrorKind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use aim_rt::thread::{Role, prioritize};

use crate::channel::Channel;
use crate::fetch::{self, Gate};
use crate::helper::{self, Caller};
use crate::home::{self, Home};
use crate::journal::Journal;
use crate::life::Trial;
use crate::memory::{Memory, News};
use crate::names::SAYS;
use crate::offer::{Verdict, judge};
use crate::proof::{Proof, Seen};
use crate::web::{PATIENCE, Trouble, Web};
use crate::{Notes, Version, disk, known, process, swap};

/// How long until the next look.
#[derive(Clone, Copy)]
struct Pace {
    every: Duration,
    /// After no answer, or one that is not to be taken.
    again: Duration,
    /// While another copy of the app sees to it. This asks nobody but the disk.
    busy: Duration,
}

const PACE: Pace =
    Pace { every: Duration::from_secs(60 * 60), again: Duration::from_secs(15 * 60), busy: Duration::from_secs(30) };

/// How often a new version is looked at until it has shown that it runs.
const NAP: Duration = Duration::from_millis(50);

pub(crate) struct Setup {
    pub caller: Caller,
    /// `None`: nothing there is ours to replace.
    pub home: Option<Home>,
    pub trial: Trial,
    /// Whether it fetches without being asked. It looks in any case.
    pub automatic: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    /// Nobody has an answer yet.
    #[default]
    Unknown,
    Looking,
    /// There is nothing newer for this player now.
    Current,
    /// This version does not fit the server any more, and the one that does is not given out at this moment.
    Held {
        version: Version,
    },
    /// It is out, and comes once the player asks for it: new versions do not come by themselves here.
    Found {
        version: Version,
        notes: Notes,
    },
    Loading {
        version: Version,
        percent: u8,
    },
    /// It lies here, whole and checked.
    Ready {
        version: Version,
        notes: Notes,
    },
    /// It is out, and the player has to fetch it: this copy cannot change itself, or has `tried`.
    Out {
        version: Version,
        notes: Notes,
        tried: bool,
    },
    /// The player has asked for it, and the app is about to close and come back, unless a match begins.
    Restarting {
        version: Version,
    },
    /// It has not run here. Asked, it is tried once more.
    GivenUp {
        version: Version,
    },
    /// The player asked, and no answer could be had.
    Failed,
    /// The player asked, and what came could not be written down here: the disk may be full.
    NotKept,
    /// What this computer knew of the channels before is damaged, so an old one would pass for a new one.
    /// Asked, it begins again, and what was there is kept beside it.
    Damaged,
}

/// What changes seldom.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// When the server last had something to say, in seconds since 1970.
    pub answered: Option<u64>,
    /// What is new in the version that runs, once that is known.
    pub news: Option<Notes>,
    /// This version does not fit the server any more.
    pub is_behind: bool,
}

#[derive(Default)]
pub(crate) struct Shared {
    gate: Gate,
    orders: Mutex<Orders>,
    bell: Condvar,
    stage: Mutex<Stage>,
    facts: Mutex<Facts>,
    /// Counts what is new in those two, so that a frame need not look at them.
    changes: AtomicU32,
    seen: Seen,
    /// All is ready for the new version to go in, and the app may say when. What was shown before.
    at_hand: Mutex<Option<Stage>>,
    /// The one that puts the new version in place waits for this app to go.
    leaving: AtomicBool,
    /// For a test: the looks that came to something, also where the player is not told of it. One that finds
    /// another copy at it counts half.
    #[cfg(feature = "trial")]
    looked: AtomicU32,
}

impl Shared {
    /// The version that goes in now that the app has closed.
    pub fn goes_in(&self) -> Option<Version> {
        let automatic = lock(&self.orders).automatic;
        match *lock(&self.stage) {
            Stage::Ready { version, .. } if automatic => Some(version),
            _ => None,
        }
    }

    pub fn is_leaving(&self) -> bool {
        self.leaving.load(Ordering::Acquire)
    }

    pub fn was_seen(&self) -> bool {
        self.seen.now().was_seen()
    }

    fn show(&self, stage: Stage) {
        self.tell(&self.stage, stage);
    }

    fn tell<T: PartialEq>(&self, place: &Mutex<T>, new: T) {
        let mut now = lock(place);
        if *now != new {
            *now = new;
            self.changes.fetch_add(1, Ordering::Release);
        }
    }

    /// Nobody could have seen it in its last turn.
    pub fn is_hidden(&self) -> bool {
        self.seen.now().sight == Some(false)
    }
}

#[derive(Default)]
struct Orders {
    automatic: bool,
    /// A look before the hour is over, which is no wish of the player's.
    at_once: bool,
    asked: bool,
    /// They were told that what is known from before is damaged, and want to go on without it.
    afresh: bool,
    /// The player asked for what is under way.
    serving: bool,
    /// To close and come back as this version, which was the one that lay here.
    restart: Option<Version>,
    end: bool,
}

/// The app's end of it. Dropping it stops the thread, without waiting for it.
pub struct Updater {
    shared: Arc<Shared>,
    caller: Caller,
    home: Option<Home>,
}

impl Updater {
    /// Nothing happens before `set_quiet(true)`.
    pub(crate) fn start(setup: Setup) -> std::io::Result<Updater> {
        Updater::at_pace(setup, PACE)
    }

    fn at_pace(setup: Setup, pace: Pace) -> std::io::Result<Updater> {
        let shared = Arc::new(Shared::default());
        lock(&shared.orders).automatic = setup.automatic;
        let (theirs, caller, home) = (shared.clone(), setup.caller.clone(), setup.home.clone());
        let work = move || {
            prioritize(Role::Aside);
            // Before anything that could go wrong, or a version that does not run would stay.
            if !prove(&setup, &theirs) {
                return;
            }
            match Worker::new(setup, pace, theirs) {
                Ok(mut worker) => worker.work(),
                Err(e) => eprintln!("{SAYS}: no updates: {e}"),
            }
        };
        std::thread::Builder::new().name("updates".into()).spawn(work)?;
        Ok(Updater { shared, caller, home })
    }

    pub(crate) fn shared(&self) -> Arc<Shared> {
        self.shared.clone()
    }

    /// Each time the app's loop goes round, also in a run, where it costs three numbers. `drawn`: a picture
    /// came of it.
    pub fn turn(&self, drawn: bool) {
        self.shared.seen.turn(drawn);
    }

    /// Whether anybody can see the window. An app that says nothing leaves that open: a window without a
    /// picture is then taken for one that nobody sees.
    pub fn set_in_sight(&self, yes: bool) {
        self.shared.seen.set_sight(yes);
    }

    /// Whether the player is in the menus, once in each frame.
    pub fn set_quiet(&self, quiet: bool) {
        if self.shared.gate.set(quiet) && quiet {
            self.order(|_| {});
        }
    }

    /// Off, it only says what is out, and drops what it is fetching by itself.
    pub fn set_automatic(&self, on: bool) {
        self.order(|orders| {
            orders.at_once = on && !orders.automatic;
            orders.automatic = on;
            self.shared.gate.call_off(!on && !orders.serving);
        });
    }

    /// The player asks for what is new, and gets it whoever else has it by now.
    pub fn look_now(&self) {
        self.order(|orders| orders.asked = true);
    }

    /// The same after `Stage::Damaged`, for a button of its own: what is known from before may be forgotten. No
    /// other press is leave for that.
    pub fn begin_again(&self) {
        self.order(|orders| (orders.asked, orders.afresh) = (true, true));
    }

    /// Something says that there is a new version, such as a server with newer rules. It is looked for now
    /// and not in an hour, and nothing comes that would not have come by itself.
    pub fn refresh(&self) {
        self.order(|orders| orders.at_once = true);
    }

    /// The app stays until `leaves`: if the new version cannot be put in place, nothing is lost. Outside of
    /// the menus it does nothing. `version`: the one the player was shown. Another one that has come meanwhile
    /// does not go in for it.
    pub fn restart(&self, version: Version) {
        self.order(|orders| orders.restart = Some(version));
    }

    /// Once in each turn, by whoever can begin a match, before it can. `quiet`: nobody is in one or on the
    /// way to one, at this moment. True: the one that puts the new version in place waits, and the app has
    /// to close in this same turn. Whatever the player has begun since the button was pressed goes on
    /// instead.
    pub fn leaves(&self, quiet: bool) -> bool {
        // The other thread holds it for the length of a move.
        let Some(before) = lock(&self.shared.at_hand).take() else { return self.shared.is_leaving() };
        if !quiet {
            self.shared.show(before);
            return false;
        }
        let started = self.home.as_ref().ok_or(std::io::ErrorKind::NotFound.into());
        match started.and_then(|home| self.caller.install(home, true)) {
            Ok(()) => self.shared.leaving.store(true, Ordering::Release),
            Err(e) => self.shared.show(not_in(before, &e)),
        }
        self.shared.is_leaving()
    }

    /// Another number whenever `stage` or `facts` has something new to say.
    pub fn changes(&self) -> u32 {
        self.shared.changes.load(Ordering::Acquire)
    }

    pub fn stage(&self) -> Stage {
        lock(&self.shared.stage).clone()
    }

    /// Nothing more comes for a quarter of an hour, or another copy of the app still is at it after half a minute.
    #[cfg(feature = "trial")]
    pub fn has_looked(&self) -> bool {
        self.shared.looked.load(Ordering::Acquire) >= 2
    }

    pub fn facts(&self) -> Facts {
        lock(&self.shared.facts).clone()
    }

    fn order(&self, change: impl FnOnce(&mut Orders)) {
        change(&mut lock(&self.shared.orders));
        self.shared.bell.notify_all();
    }
}

impl Drop for Updater {
    fn drop(&mut self) {
        self.shared.gate.set(false);
        self.order(|orders| orders.end = true);
    }
}

/// What there is to do.
enum Next {
    Look,
    Restart(Version),
    /// The app closes.
    End,
}

/// A version that is new here first has to run for a while. False: the app closes.
fn prove(setup: &Setup, shared: &Shared) -> bool {
    let mut proof = Proof::default();
    while setup.trial.is_on() {
        let orders = lock(&shared.orders);
        if orders.end {
            return false;
        }
        let began = Instant::now();
        drop(shared.bell.wait_timeout(orders, NAP).unwrap_or_else(PoisonError::into_inner));
        let now = shared.seen.now();
        if now.turns > 0 {
            setup.trial.shown();
        }
        // A computer that was asleep meanwhile has not looked on.
        match proof.look(now, shared.gate.is_open(), began.elapsed().min(NAP * 2)) {
            Some(true) => setup.trial.passed(),
            Some(false) => {
                eprintln!("{SAYS}: this version stands still, or shows nothing");
                setup.trial.failed(&setup.caller);
                process::leave();
            }
            None => {}
        }
    }
    true
}

struct Worker {
    caller: Caller,
    home: Option<Home>,
    folder: PathBuf,
    web: Web,
    /// `None`: another copy of the app may be writing it.
    memory: Option<Memory>,
    /// Held as long as this copy of the app is the one that sees to updates.
    lock: File,
    /// Found out with the first turn.
    can_change: bool,
    pace: Pace,
    is_behind: bool,
    /// The SHA-256 of a package that was not the signed one. It is not fetched over and over.
    spoiled: Option<[u8; 32]>,
    /// The server has said something newer that could not be written down, so nobody knows here whether what lies
    /// ready still is the one. The program that would put it in its place would find out, and do nothing.
    is_unsure: bool,
    /// The last to go: whoever sees that nobody holds it any more finds the lock free.
    shared: Arc<Shared>,
}

impl Worker {
    fn new(setup: Setup, pace: Pace, shared: Arc<Shared>) -> std::io::Result<Worker> {
        let Setup { caller, home, .. } = setup;
        let folder = caller.app.updates();
        disk::private_folder(&folder)?;
        let lock = File::create(folder.join("lock"))?;
        let web = Web::new(caller.app.trust.clone(), caller.app.version);
        let (memory, can_change, spoiled) = (None, false, None);
        let (is_behind, is_unsure) = (false, false);
        Ok(Worker { caller, home, folder, web, memory, lock, can_change, pace, is_behind, spoiled, is_unsure, shared })
    }

    fn work(&mut self) {
        // Without a key there is nobody to believe, and so nobody to ask.
        if !self.web.trust().has_keys() {
            return;
        }
        let mut due = Instant::now();
        // What the player asked for stays asked for while a run is in the way.
        let mut asked = false;
        loop {
            match self.wait(due, &mut asked) {
                Next::Look => {}
                Next::Restart(version) => {
                    self.restart(version);
                    continue;
                }
                Next::End => return,
            }
            let done = self.look(asked);
            match &done {
                Ok(stage) => self.show(stage.clone()),
                Err(Trouble::Stopped) => {
                    // By a run, after which it goes on, or for good.
                    if !asked && !lock(&self.shared.orders).automatic {
                        self.show(self.after_trouble(None));
                    }
                    continue;
                }
                Err(why) => {
                    if *why != Trouble::Busy {
                        eprintln!("{SAYS}: update: {why}");
                    }
                    let is_told = asked || *why == Trouble::Damaged;
                    self.show(self.after_trouble(is_told.then_some(why)));
                }
            }
            #[cfg(feature = "trial")]
            self.shared.looked.fetch_add(if done == Err(Trouble::Busy) { 1 } else { 2 }, Ordering::Release);
            asked = false;
            due = Instant::now()
                + match done {
                    Ok(_) => self.pace.every,
                    Err(Trouble::Busy) => self.pace.busy,
                    Err(_) => self.pace.again,
                };
        }
    }

    /// Until there is something to do and the player is in the menus.
    fn wait(&self, due: Instant, asked: &mut bool) -> Next {
        let mut orders = lock(&self.shared.orders);
        loop {
            if orders.end {
                return Next::End;
            }
            let quiet = self.shared.gate.is_open();
            // Asked for in a match it is not done later, when nobody thinks of it any more.
            if let Some(version) = orders.restart.take().filter(|_| quiet) {
                return Next::Restart(version);
            }
            *asked |= std::mem::take(&mut orders.asked);
            let left = due.saturating_duration_since(Instant::now());
            if quiet && (*asked || orders.at_once || left.is_zero()) {
                orders.serving = *asked;
                orders.at_once = false;
                self.shared.gate.call_off(false);
                return Next::Look;
            }
            // Without a time to wait for, the bell is all there is.
            let nap = if quiet { left } else { self.pace.every };
            orders = self.shared.bell.wait_timeout(orders, nap).unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    /// Makes all ready while the app is still there. It starts when the app says so, see `Updater::leaves`.
    fn restart(&mut self, version: Version) {
        let waits = self.waiting().filter(|channel| channel.version == version);
        // Whoever presses that button wants it, also if it goes to fewer players by the time the app has closed.
        if let Some(Err(e)) = self.memory.as_mut().filter(|_| waits.is_some()).map(Memory::set_wanted) {
            eprintln!("{SAYS}: what is wanted: {e}");
        }
        let (Some(home), Some(channel)) = (&self.home, waits) else {
            // It went meanwhile, and what is there instead was not what they meant.
            let was_shown =
                matches!(*lock(&self.shared.stage), Stage::Ready { version: shown, .. } if shown == version);
            return self.show(self.after_trouble(was_shown.then_some(&Trouble::Stopped)));
        };
        self.show(Stage::Restarting { version: channel.version });
        match self.caller.prepare(home) {
            Ok(()) => *lock(&self.shared.at_hand) = Some(ready(channel)),
            Err(e) => self.show(not_in(ready(channel), &e)),
        }
    }

    /// Nobody is told of trouble they did not ask for. `why`: of what they did.
    fn after_trouble(&self, why: Option<&Trouble>) -> Stage {
        let now = lock(&self.shared.stage).clone();
        match (self.waiting(), why) {
            (Some(channel), _) => ready(channel),
            (None, Some(Trouble::Disk(_))) => Stage::NotKept,
            (None, Some(Trouble::Damaged)) => Stage::Damaged,
            (None, Some(_)) => Stage::Failed,
            (None, None) if self.is_unsure && matches!(now, Stage::Ready { .. }) => Stage::NotKept,
            (None, None) if matches!(now, Stage::Loading { .. }) => Stage::Unknown,
            (None, None) => now,
        }
    }

    fn look(&mut self, asked: bool) -> Result<Stage, Trouble> {
        self.take_turn()?;
        // What an earlier start has fetched can be used before there is an answer.
        let waits = self.waiting();
        if let Some(stage) = waits.clone().map(ready).or(asked.then_some(Stage::Looking)) {
            self.show(stage);
        }
        let bytes = self.web.channel(PATIENCE)?;
        let Some(memory) = &mut self.memory else { return Err(Trouble::Busy) };
        let taken = memory.take(&bytes, self.web.trust());
        // Another answer that says nothing does not change that.
        self.is_unsure = match &taken {
            Ok(_) => false,
            Err(Trouble::Disk(_)) => true,
            Err(_) => self.is_unsure,
        };
        let channel = taken?;
        if channel.version == self.caller.app.version {
            let _ = memory.set_news(&channel);
        }
        let (gave_up, tried) = (memory.gave_up(channel.version), memory.is_stuck(channel.version));
        let is_wanted = memory.is_wanted();
        let me = self.caller.app.me(memory);
        self.is_behind = channel.is_needed(me.version);
        self.tell_facts();
        let system = self.caller.app.system;
        let lies_here = waits.is_some_and(|waits| waits.package(system) == channel.package(system));
        // Whoever has asked for it once need not ask again each hour, as long as it is the one that is out, and
        // may have pressed the button that starts it while the server was asked. What came by itself goes again
        // when it is for fewer players now.
        let is_pressed = lock(&self.shared.orders).restart == Some(channel.version);
        let wanted = asked || lies_here && (is_wanted || is_pressed);
        let package = match judge(&channel, &me, gave_up, wanted) {
            Verdict::Get(package) => package,
            other => {
                self.keep(None, false)?;
                let version = channel.version;
                return Ok(match other {
                    Verdict::GivenUp => Stage::GivenUp { version },
                    _ if self.is_behind => Stage::Held { version },
                    _ => Stage::Current,
                });
            }
        };
        if tried || !self.can_change {
            return Ok(Stage::Out { version: channel.version, notes: channel.notes, tried });
        }
        if !asked && !lies_here && !lock(&self.shared.orders).automatic {
            return Ok(Stage::Found { version: channel.version, notes: channel.notes });
        }
        if self.spoiled == Some(package.sha256) && !asked {
            return Err(Trouble::Spoiled);
        }
        self.load(&channel, &package).inspect_err(|why| {
            self.spoiled = (*why == Trouble::Spoiled).then_some(package.sha256);
        })?;
        self.keep(Some(String::from_utf8_lossy(&bytes).into_owned()), wanted)?;
        Ok(ready(channel))
    }

    /// Of two copies of the app, one sees to updates.
    fn take_turn(&mut self) -> Result<(), Trouble> {
        let afresh = std::mem::take(&mut lock(&self.shared.orders).afresh);
        if self.memory.is_some() {
            return Ok(());
        }
        match self.lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Err(Trouble::Busy),
            Err(TryLockError::Error(e)) => return Err(Trouble::Disk(e.to_string())),
        }
        // What cannot be told now is asked for again later, and no answer counts before.
        let begun = self.begin(afresh).inspect_err(|_| drop(self.lock.unlock()));
        self.memory = Some(begun.map_err(|e| match e.kind() {
            ErrorKind::ResourceBusy => Trouble::Busy,
            ErrorKind::InvalidData => Trouble::Damaged,
            _ => Trouble::Disk(e.to_string()),
        })?);
        self.tell_facts();
        Ok(())
    }

    fn begin(&mut self, afresh: bool) -> io::Result<Memory> {
        let mut memory = match Memory::open(&self.folder) {
            Err(e) if e.kind() == ErrorKind::InvalidData && afresh => Memory::afresh(&self.folder)?,
            opened => opened?,
        };
        self.can_change = self.home.as_ref().is_some_and(Home::can_change);
        home::sweep(&self.folder, self.home.as_ref().map(Home::own));
        // What a change of versions has left behind, however it was cut short. This version runs, or we would
        // not have come this far.
        let has_left = |home: &&Home| home.staging().exists() || cfg!(windows) && home.own().exists();
        if let Some(home) = self.home.as_ref().filter(|_| self.can_change).filter(has_left) {
            // The next start finds its own.
            let is_others = known::is_others(home.staging(), home.root()) && !Journal::is_over(home.staging());
            let _turn = helper::hold_soon(home).filter(|_| !is_others).ok_or(ErrorKind::ResourceBusy)?;
            let (app, note) = (&self.caller.app, |journal: &_| helper::gave_up(&mut memory, journal));
            swap::settle(home, &app.build(), || helper::is_there(app, home), note)?;
        }
        Ok(memory)
    }

    fn tell_facts(&self) {
        let Some(memory) = &self.memory else { return };
        let news = memory.news().filter(|n| n.version == self.caller.app.version);
        let news = news.map(|News { notes, .. }| notes.clone());
        self.shared.tell(&self.shared.facts, Facts { answered: memory.answered(), news, is_behind: self.is_behind });
    }

    fn load(&self, channel: &Channel, package: &crate::Package) -> Result<PathBuf, Trouble> {
        let mut shown = None;
        let mut told = |done: u64| {
            let percent = (done * 100 / package.size) as u8;
            if shown.replace(percent) != Some(percent) {
                self.show(Stage::Loading { version: channel.version, percent });
            }
        };
        fetch::fetch(&self.web, package, &self.folder, &self.shared.gate, &mut told)
    }

    /// The one whose package lies here whole. Only the copy of the app that sees to updates may offer it.
    fn waiting(&self) -> Option<Channel> {
        let memory = self.memory.as_ref().filter(|_| !self.is_unsure)?;
        let channel = memory.ready(self.web.trust())?;
        let is_newer =
            channel.version > self.caller.app.version && self.can_change && !memory.is_stuck(channel.version);
        let package = channel.package(self.caller.app.system).filter(|_| is_newer)?;
        let file = std::fs::symlink_metadata(fetch::place(&self.folder, package)).ok()?;
        (file.is_file() && file.len() == package.size).then_some(channel)
    }

    fn keep(&mut self, channel: Option<String>, wanted: bool) -> Result<(), Trouble> {
        let Some(memory) = &mut self.memory else { return Err(Trouble::Busy) };
        memory.set_ready(channel, wanted).map_err(|e| Trouble::Disk(e.to_string()))
    }

    fn show(&self, stage: Stage) {
        self.shared.show(stage);
    }
}

/// It lies here, and nobody can put it in its place but the player.
fn not_in(ready: Stage, why: &std::io::Error) -> Stage {
    eprintln!("{SAYS}: no update: {why}");
    match ready {
        Stage::Ready { version, notes } => Stage::Out { version, notes, tried: true },
        other => other,
    }
}

fn ready(channel: Channel) -> Stage {
    Stage::Ready { version: channel.version, notes: channel.notes }
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests;
