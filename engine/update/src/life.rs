//! One start of the app, from before its window opens until after it has closed.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use crate::helper::{self, Caller};
use crate::home::{self, Home};
use crate::journal::{Build, Journal, MOST_STARTS, State};
use crate::names::SAYS;
use crate::proof::UP;
use crate::updater::{Setup, Shared, Updater};
use crate::{App, known, process, swap};

/// A version that has yet to show that it runs, since there is a journal. Empty once it has.
#[derive(Clone, Default)]
pub(crate) struct Trial(Arc<Mutex<Option<Tried>>>);

struct Tried {
    home: Home,
    me: Build,
    /// The one that says how this version came here. `None`: it is about others, or nobody can read it.
    journal: Option<Journal>,
    has_gone_round: bool,
    /// There is no way back for this start.
    stuck: bool,
    since: Instant,
}

impl Tried {
    /// What could not be read at the start may be read by now.
    fn journal(&mut self) -> Option<&mut Journal> {
        if self.journal.is_none() {
            let found = Journal::find(self.home.staging()).ok().flatten().filter(|journal| journal.to == self.me);
            self.journal = found.map(|journal| Journal { starts: journal.starts + 1, ..journal });
        }
        self.journal.as_mut()
    }
}

impl Trial {
    fn lock(&self) -> MutexGuard<'_, Option<Tried>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn is_on(&self) -> bool {
        self.lock().is_some()
    }

    /// The app goes round. From here on it sees for itself whether it runs.
    pub fn shown(&self) {
        let mut tried = self.lock();
        let Some(tried) = tried.as_mut().filter(|tried| !tried.has_gone_round) else { return };
        tried.has_gone_round = true;
        let staging = tried.home.staging().to_path_buf();
        if let Some(journal) = tried.journal() {
            journal.shown = true;
            journal.note(&staging);
        }
    }

    /// It runs: the version before is needed no more. A journal that is not about this version, or that nobody
    /// can read, is left to the updater, which asks again.
    pub fn passed(&self) {
        let Some(mut tried) = self.lock().take() else { return };
        let staging = tried.home.staging().to_path_buf();
        if let Some(journal) = tried.journal()
            && let Err(e) = Journal::end(&staging)
        {
            eprintln!("{SAYS}: the journal: {e}");
            // Somebody holds it, perhaps the next time too. This start was none of those that came to nothing.
            (journal.starts, journal.state) = (0, State::Swapping);
            journal.note(&staging);
        }
        // A helper that still looks on sees the journal go, and clears up after itself.
        if let Some(_turn) = helper::hold(&tried.home) {
            swap::clear(&tried.home);
        }
    }

    /// It cannot run, or stands still. True: the version before is on its way, and this process has
    /// to end.
    pub fn failed(&self, caller: &Caller) -> bool {
        let Some(mut tried) = self.lock().take().filter(|tried| !tried.stuck) else { return false };
        let home = tried.home.clone();
        let Some(journal) = tried.journal() else { return false };
        journal.state = State::Failed;
        journal.note(home.staging());
        // Whoever has started us and still looks on reads that, ends us and does the rest.
        let Some(_turn) = helper::hold_soon(&home) else { return true };
        goes_back(caller, &home, journal)
    }

    /// Closed by the player before there was a picture. Soon, or while nobody could have seen one, that
    /// says nothing either way. Later it is what somebody does with a window that stays black, and the start
    /// counts like one that fell over.
    fn closed_early(&self, hidden: bool) {
        let Some(mut tried) = self.lock().take() else { return };
        let (staging, soon) = (tried.home.staging().to_path_buf(), tried.since.elapsed() < UP);
        if let Some(journal) = tried.journal().filter(|_| hidden || soon) {
            journal.starts = journal.starts.saturating_sub(1);
            journal.note(&staging);
        }
    }
}

/// Only what was really started counts as a try.
fn goes_back(caller: &Caller, home: &Home, journal: &mut Journal) -> bool {
    if !journal.count_undo(home.staging()) {
        return false;
    }
    let done = caller.undo(home, &journal.seal).inspect_err(|e| eprintln!("{SAYS}: no way back: {e}"));
    if done.is_err() {
        journal.uncount_undo(home.staging());
    }
    done.is_ok()
}

/// See the module. What it needs to start this app once more is taken down at the beginning.
pub struct Life {
    caller: Caller,
    home: Option<Home>,
    trial: Trial,
    updates: Option<Arc<Shared>>,
    stuck: bool,
}

impl Life {
    /// Before the window opens, and after it is clear that this is the only copy of the app.
    /// `None`: this version has not run here before, the one before it takes over, and this
    /// process has to end.
    pub fn begin(app: App, program: PathBuf, args: Vec<OsString>) -> Option<Life> {
        let home = Home::of(&program, &app.updates());
        let caller = Caller { app, program, args };
        let mut life = Life { caller, home, trial: Trial::default(), updates: None, stuck: false };
        let Some(home) = &life.home else { return Some(life) };
        let (staging, me) = (home.staging(), life.caller.app.build());
        home::follow(home, &life.caller.app.updates());
        if known::is_others(home.staging(), home.root()) {
            return Some(life);
        }
        let mut journal = match Journal::find(staging) {
            // Nothing is going on.
            Ok(None) => return Some(life),
            // This is the version before. Its updater finds out how far it came.
            Ok(Some(journal)) if journal.from == me => return Some(life),
            Ok(Some(journal)) if journal.to == me => Some(journal),
            // Between two others, damaged, or not to be read now. All of it stays until this one has shown
            // that it runs.
            _ => None,
        };
        if let Some(journal) = &mut journal {
            life.stuck = journal.is_stuck() || process::is_to_stay();
            let is_done_with = journal.state == State::Failed || journal.starts >= MOST_STARTS;
            if is_done_with && !life.stuck {
                if goes_back(&life.caller, home, journal) {
                    return None;
                }
                life.stuck = true;
            }
            (journal.starts, journal.state) = (journal.starts + 1, State::Swapping);
            journal.note(staging);
        }
        let (home, stuck, since) = (home.clone(), life.stuck, Instant::now());
        *life.trial.lock() = Some(Tried { home, me, journal, has_gone_round: false, stuck, since });
        Some(life)
    }

    /// This version did not run here, and the one before it could not come back: the player has to
    /// fetch one by hand. The next start tries the way back again, unless there is none.
    pub fn is_stuck(&self) -> bool {
        self.stuck
    }

    pub fn updater(&mut self, automatic: bool) -> std::io::Result<Updater> {
        let (caller, home, trial) = (self.caller.clone(), self.home.clone(), self.trial.clone());
        let updater = Updater::start(Setup { caller, home, trial, automatic })?;
        self.updates = Some(updater.shared());
        Ok(updater)
    }

    /// The last thing the app does. `fine`: the player has closed it. True: another start is on its
    /// way, so there is nothing to tell them.
    pub fn end(self, fine: bool) -> bool {
        if self.trial.is_on() {
            return self.end_of_trial(fine);
        }
        let (Some(home), Some(updates)) = (&self.home, &self.updates) else { return false };
        if updates.is_leaving() {
            return true;
        }
        let Some(version) = updates.goes_in() else { return false };
        if let Err(e) = self.caller.prepare(home).and_then(|()| self.caller.install(home, false)) {
            eprintln!("{SAYS}: no update: {e}");
            if let Err(e) = helper::with_memory(&self.caller.app, |memory| memory.count_failure(version)) {
                eprintln!("{SAYS}: {e}");
            }
        }
        false
    }

    fn end_of_trial(&self, fine: bool) -> bool {
        if !fine {
            return self.trial.failed(&self.caller);
        }
        let updates = self.updates.as_ref();
        if updates.is_some_and(|updates| updates.was_seen()) {
            self.trial.passed();
        } else {
            self.trial.closed_early(updates.is_some_and(|updates| updates.is_hidden()));
        }
        false
    }
}
