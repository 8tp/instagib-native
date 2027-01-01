//! When to look, and what the app may know of it. One thread, which sleeps nearly always.

use std::fs::{File, TryLockError};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use aim_rt::thread::{Role, prioritize};

use crate::channel::Channel;
use crate::fetch::{self, Gate};
use crate::helper::{self, Caller, UP};
use crate::home::{self, Home};
use crate::journal::{Journal, State};
use crate::life::Trial;
use crate::memory::{Memory, News};
use crate::names::SAYS;
use crate::offer::{Verdict, judge};
use crate::web::{PATIENCE, Trouble, Web};
use crate::{Notes, Version, disk, process, swap};

/// How long until the next look.
#[derive(Clone, Copy)]
struct Pace {
    every: Duration,
    /// After no answer, or one that is not to be taken.
    again: Duration,
    /// While another copy of the app sees to it. This asks nobody but the disk.
    busy: Duration,
}

const PACE: Pace = Pace {
    every: Duration::from_secs(6 * 60 * 60),
    again: Duration::from_secs(15 * 60),
    busy: Duration::from_secs(30),
};

/// A new version that draws for so long in the menus, runs.
const RUNS: Duration = Duration::from_secs(2);
const RUNS_FRAMES: u32 = 60;
/// How often it is looked at until then.
const NAP: Duration = Duration::from_millis(50);

pub(crate) struct Setup {
    pub caller: Caller,
    /// `None`: nothing there is ours to replace.
    pub home: Option<Home>,
    pub trial: Trial,
    /// Whether it looks and fetches without being asked.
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
    /// The player has asked for it, and the app is about to close and come back.
    Restarting {
        version: Version,
    },
    /// It has not run here. Asked, it is tried once more.
    GivenUp {
        version: Version,
    },
    /// The player asked, and no answer could be had.
    Failed,
}

/// What changes seldom.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// When the server last had something to say, in seconds since 1970.
    pub answered: Option<u64>,
    /// What is new in the version that runs, once that is known.
    pub news: Option<Notes>,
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
    turns: AtomicU32,
    frames: AtomicU32,
    seen: AtomicBool,
    /// The one that puts the new version in place waits for this app to go.
    leaving: AtomicBool,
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

    /// The third picture is asked for when the first has been shown.
    pub fn was_seen(&self) -> bool {
        self.frames.load(Ordering::Relaxed) >= 3
    }

    fn sight(&self) -> Sight {
        let seen = self.seen.load(Ordering::Relaxed);
        Sight { turns: self.turns.load(Ordering::Relaxed), frames: self.frames.load(Ordering::Relaxed), seen }
    }
}

/// Of the app's loop: how often it has gone round, how many pictures came of it, and whether there
/// is a window to see them in. A minimised one has none.
#[derive(Clone, Copy, Default)]
struct Sight {
    turns: u32,
    frames: u32,
    seen: bool,
}

/// What a new version has shown of itself so far.
#[derive(Default)]
struct Proof {
    last: Sight,
    /// Without a new picture, or without a turn while nobody could have seen one.
    still: Duration,
    ran: Duration,
}

impl Proof {
    /// `took`: since the last look. `Some`: it runs, or it stands still.
    fn look(&mut self, now: Sight, in_menus: bool, took: Duration) -> Option<bool> {
        let last = std::mem::replace(&mut self.last, now);
        let moves = if now.seen { now.frames != last.frames } else { now.turns != last.turns };
        self.still = if moves { Duration::ZERO } else { self.still + took };
        if moves && now.seen && in_menus {
            self.ran += took;
        }
        let runs = self.ran >= RUNS && now.frames >= RUNS_FRAMES;
        // Whoever has started it waits for the first turn.
        if runs || now.turns > 0 && self.still >= UP { Some(runs) } else { None }
    }
}

#[derive(Default)]
struct Orders {
    automatic: bool,
    asked: bool,
    /// The player asked for what is under way.
    serving: bool,
    /// To close and come back as the new version.
    restart: bool,
    end: bool,
}

/// The app's end of it. Dropping it stops the thread, without waiting for it.
pub struct Updater {
    shared: Arc<Shared>,
}

impl Updater {
    /// Nothing happens before `set_quiet(true)`.
    pub(crate) fn start(setup: Setup) -> std::io::Result<Updater> {
        Updater::at_pace(setup, PACE)
    }

    fn at_pace(setup: Setup, pace: Pace) -> std::io::Result<Updater> {
        let shared = Arc::new(Shared::default());
        lock(&shared.orders).automatic = setup.automatic;
        let theirs = shared.clone();
        let work = move || {
            prioritize(Role::Aside);
            match Worker::new(setup, pace, theirs) {
                Ok(mut worker) => worker.work(),
                Err(e) => eprintln!("{SAYS}: no updates: {e}"),
            }
        };
        std::thread::Builder::new().name("updates".into()).spawn(work)?;
        Ok(Updater { shared })
    }

    pub(crate) fn shared(&self) -> Arc<Shared> {
        self.shared.clone()
    }

    /// Each time the app's loop goes round, also in a run, where it costs three numbers. `seen`: there
    /// is a picture to draw into.
    pub fn turn(&self, seen: bool) {
        self.shared.turns.fetch_add(1, Ordering::Relaxed);
        self.shared.frames.fetch_add(u32::from(seen), Ordering::Relaxed);
        self.shared.seen.store(seen, Ordering::Relaxed);
    }

    /// Whether the player is in the menus, once in each frame.
    pub fn set_quiet(&self, quiet: bool) {
        if self.shared.gate.set(quiet) && quiet {
            self.order(|_| {});
        }
    }

    /// Off, it also drops what it is fetching by itself.
    pub fn set_automatic(&self, on: bool) {
        self.order(|orders| {
            orders.automatic = on;
            self.shared.gate.call_off(!on && !orders.serving);
        });
    }

    pub fn look_now(&self) {
        self.order(|orders| orders.asked = true);
    }

    /// The app stays until `is_leaving`: if the new version cannot be put in place, nothing is lost.
    pub fn restart(&self) {
        self.order(|orders| orders.restart = true);
    }

    /// Time to close.
    pub fn is_leaving(&self) -> bool {
        self.shared.is_leaving()
    }

    /// Another number whenever `stage` or `facts` has something new to say.
    pub fn changes(&self) -> u32 {
        self.shared.changes.load(Ordering::Acquire)
    }

    pub fn stage(&self) -> Stage {
        lock(&self.shared.stage).clone()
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
    Restart,
    /// The app closes.
    End,
}

struct Worker {
    caller: Caller,
    home: Option<Home>,
    trial: Trial,
    folder: PathBuf,
    web: Web,
    memory: Memory,
    /// Held as long as this copy of the app is the one that sees to updates.
    lock: File,
    is_ours: bool,
    /// Found out with the first turn.
    can_change: bool,
    pace: Pace,
    /// The SHA-256 of a package that was not the signed one. It is not fetched over and over.
    spoiled: Option<[u8; 32]>,
    /// The last to go: whoever sees that nobody holds it any more finds the lock free.
    shared: Arc<Shared>,
}

impl Worker {
    fn new(setup: Setup, pace: Pace, shared: Arc<Shared>) -> std::io::Result<Worker> {
        let Setup { caller, home, trial, .. } = setup;
        let folder = caller.app.updates();
        disk::private_folder(&folder)?;
        let lock = File::create(folder.join("lock"))?;
        let memory = Memory::open(&folder);
        let web = Web::new(caller.app.trust.clone(), caller.app.version);
        let (is_ours, can_change, spoiled) = (false, false, None);
        Ok(Worker { caller, home, trial, folder, web, memory, lock, is_ours, can_change, pace, spoiled, shared })
    }

    fn work(&mut self) {
        // Without a key there is nobody to believe, and so nobody to ask.
        if !self.prove() || !self.web.trust().has_keys() {
            return;
        }
        let mut due = Instant::now();
        // What the player asked for stays asked for while a run is in the way.
        let mut asked = false;
        loop {
            match self.wait(due, &mut asked) {
                Next::Look => {}
                Next::Restart => {
                    self.restart();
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
                        self.show(self.after_trouble(asked));
                    }
                    continue;
                }
                Err(why) => {
                    if *why != Trouble::Busy {
                        eprintln!("{SAYS}: update: {why}");
                    }
                    self.show(self.after_trouble(asked));
                }
            }
            asked = false;
            due = Instant::now()
                + match done {
                    Ok(_) => self.pace.every,
                    Err(Trouble::Busy) => self.pace.busy,
                    Err(_) => self.pace.again,
                };
        }
    }

    /// A version that is new here first has to run for a while. False: the app closes.
    fn prove(&self) -> bool {
        let mut proof = Proof::default();
        while self.trial.is_on() {
            let orders = lock(&self.shared.orders);
            if orders.end {
                return false;
            }
            let began = Instant::now();
            drop(self.shared.bell.wait_timeout(orders, NAP).unwrap_or_else(PoisonError::into_inner));
            let now = self.shared.sight();
            if now.turns > 0 {
                self.trial.shown();
            }
            // A computer that was asleep meanwhile has not looked on.
            match proof.look(now, self.shared.gate.is_open(), began.elapsed().min(NAP * 2)) {
                Some(true) => self.trial.passed(),
                Some(false) => {
                    eprintln!("{SAYS}: this version stands still");
                    self.trial.failed(&self.caller);
                    process::leave();
                }
                None => {}
            }
        }
        true
    }

    /// Until there is something to do and the player is in the menus.
    fn wait(&self, due: Instant, asked: &mut bool) -> Next {
        let mut orders = lock(&self.shared.orders);
        loop {
            if orders.end {
                return Next::End;
            }
            if std::mem::take(&mut orders.restart) {
                return Next::Restart;
            }
            *asked |= std::mem::take(&mut orders.asked);
            let left = due.saturating_duration_since(Instant::now());
            let quiet = self.shared.gate.is_open();
            if quiet && (*asked || orders.automatic && left.is_zero()) {
                orders.serving = *asked;
                self.shared.gate.call_off(false);
                return Next::Look;
            }
            // Without a time to wait for, the bell is all there is.
            let nap = if quiet && orders.automatic { left } else { self.pace.every };
            orders = self.shared.bell.wait_timeout(orders, nap).unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    /// The one that puts the new version in place starts while the app is still there.
    fn restart(&self) {
        let (Some(home), Some(Stage::Ready { version, notes })) = (&self.home, self.waiting()) else {
            return self.show(self.after_trouble(true));
        };
        self.show(Stage::Restarting { version });
        if let Err(e) = self.caller.install(home, true) {
            eprintln!("{SAYS}: no update: {e}");
            return self.show(Stage::Out { version, notes, tried: true });
        }
        self.shared.leaving.store(true, Ordering::Release);
    }

    /// Nobody is told of trouble they did not ask for.
    fn after_trouble(&self, asked: bool) -> Stage {
        let now = lock(&self.shared.stage).clone();
        match self.waiting() {
            Some(ready) => ready,
            None if asked => Stage::Failed,
            None if matches!(now, Stage::Loading { .. }) => Stage::Unknown,
            None => now,
        }
    }

    fn look(&mut self, asked: bool) -> Result<Stage, Trouble> {
        self.take_turn()?;
        // What an earlier start has fetched can be used before there is an answer.
        if let Some(stage) = self.waiting().or(asked.then_some(Stage::Looking)) {
            self.show(stage);
        }
        let bytes = self.web.channel(PATIENCE)?;
        let channel = self.memory.take(&bytes, self.web.trust())?;
        if channel.version == self.caller.app.version {
            let _ = self.memory.set_news(&channel);
        }
        self.tell_facts();
        let gave_up = self.memory.gave_up(channel.version);
        let package = match judge(&channel, &self.caller.app.me(&self.memory), gave_up, asked) {
            Verdict::Get(package) => package,
            other => {
                self.keep(None)?;
                let version = channel.version;
                return Ok(if other == Verdict::GivenUp { Stage::GivenUp { version } } else { Stage::Current });
            }
        };
        let tried = self.memory.is_stuck(channel.version);
        if tried || !self.can_change {
            return Ok(Stage::Out { version: channel.version, notes: channel.notes, tried });
        }
        if self.spoiled == Some(package.sha256) && !asked {
            return Err(Trouble::Spoiled);
        }
        self.load(&channel, &package).inspect_err(|why| {
            self.spoiled = (*why == Trouble::Spoiled).then_some(package.sha256);
        })?;
        self.keep(Some(String::from_utf8_lossy(&bytes).into_owned()))?;
        Ok(ready(channel))
    }

    /// Of two copies of the app, one sees to updates.
    fn take_turn(&mut self) -> Result<(), Trouble> {
        if self.is_ours {
            return Ok(());
        }
        match self.lock.try_lock() {
            Ok(()) if self.home.as_ref().is_some_and(|home| swap::has_passed(home, &self.caller.app.build())) => {
                let _ = self.lock.unlock();
                return Err(Trouble::Busy);
            }
            Ok(()) => self.is_ours = true,
            Err(TryLockError::WouldBlock) => return Err(Trouble::Busy),
            Err(TryLockError::Error(e)) => return Err(Trouble::Disk(e.to_string())),
        }
        // The other one may have changed it since.
        self.memory = Memory::open(&self.folder);
        self.can_change = self.home.as_ref().is_some_and(Home::can_change);
        self.tidy();
        self.tell_facts();
        Ok(())
    }

    /// What a change of versions has left behind, however it was cut short.
    fn tidy(&mut self) {
        if let Some(home) = self.home.as_ref().filter(|_| cfg!(windows)) {
            // Whatever has this name would be in the way of the next one.
            let _ = std::fs::remove_dir_all(home.own()).or_else(|_| std::fs::remove_file(home.own()));
        }
        home::sweep(&self.folder, self.home.as_ref().map(Home::own));
        let Some(home) = self.home.as_ref().filter(|home| home.staging().exists()) else { return };
        let Some(_turn) = helper::hold(home) else { return };
        if let Some(journal) = Journal::read(home.staging()).filter(|j| j.from == self.caller.app.build()) {
            let is_half = matches!(journal.state, State::Swapping | State::Undoing);
            if is_half && swap::back(home, &journal, false).is_err() {
                return;
            }
            if journal.state != State::Swapping {
                helper::gave_up(&mut self.memory, &journal);
            }
        }
        swap::clear(home);
    }

    fn tell_facts(&self) {
        let news = self.memory.news().filter(|n| n.version == self.caller.app.version);
        let news = news.map(|News { notes, .. }| notes.clone());
        self.tell(&self.shared.facts, Facts { answered: self.memory.answered(), news });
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

    /// The package that lies here whole. Only the copy of the app that sees to updates may offer it.
    fn waiting(&self) -> Option<Stage> {
        let channel = self.memory.ready(self.web.trust()).filter(|_| self.is_ours)?;
        let is_newer =
            channel.version > self.caller.app.version && self.can_change && !self.memory.is_stuck(channel.version);
        let package = channel.package(self.caller.app.system).filter(|_| is_newer)?;
        let file = std::fs::symlink_metadata(fetch::place(&self.folder, package)).ok()?;
        (file.is_file() && file.len() == package.size).then(|| ready(channel.clone()))
    }

    fn keep(&mut self, channel: Option<String>) -> Result<(), Trouble> {
        self.memory.set_ready(channel).map_err(|e| Trouble::Disk(e.to_string()))
    }

    fn show(&self, stage: Stage) {
        self.tell(&self.shared.stage, stage);
    }

    fn tell<T: PartialEq>(&self, place: &Mutex<T>, new: T) {
        let mut now = lock(place);
        if *now != new {
            *now = new;
            self.shared.changes.fetch_add(1, Ordering::Release);
        }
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
