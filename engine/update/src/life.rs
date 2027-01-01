//! One start of the app, from before its window opens until after it has closed.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::helper::{self, Caller, UP};
use crate::home::Home;
use crate::journal::{Journal, MOST_STARTS, State};
use crate::names::SAYS;
use crate::updater::{Setup, Shared, Updater};
use crate::{App, process, swap};

/// A new version that has yet to show that it runs. Empty once it has.
#[derive(Clone, Default)]
pub(crate) struct Trial(Arc<Mutex<Option<Tried>>>);

struct Tried {
    home: Home,
    journal: Journal,
    /// There is no way back for this start.
    stuck: bool,
    since: Instant,
}

impl Trial {
    fn lock(&self) -> MutexGuard<'_, Option<Tried>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn is_on(&self) -> bool {
        self.lock().is_some()
    }

    /// The window is there and the app goes round. From here on it sees for itself whether it runs.
    pub fn shown(&self) {
        if let Some(Tried { home, journal, .. }) = &mut *self.lock()
            && !journal.shown
        {
            journal.shown = true;
            let _ = journal.write(home.staging());
        }
    }

    /// It runs: the version before is needed no more.
    pub fn passed(&self) {
        if let Some(Tried { home, .. }) = self.lock().take() {
            let _ = Journal::end(home.staging());
            // A helper that still looks on sees the journal go, and clears up after itself.
            if let Some(_turn) = helper::hold(&home) {
                swap::clear(&home);
            }
        }
    }

    /// It cannot run, or stands still. True: the version before is on its way, and this process has
    /// to end.
    pub fn failed(&self, caller: &Caller) -> bool {
        let Some(Tried { home, mut journal, stuck: false, .. }) = self.lock().take() else { return false };
        let _ = journal.set(State::Failed, home.staging());
        // Whoever has started us and still looks on reads that, ends us and does the rest.
        for _ in 0..50 {
            if let Some(turn) = helper::hold(&home) {
                let counted = journal.count_undo(home.staging());
                drop(turn);
                return counted.and_then(|()| caller.undo(&journal.helper)).is_ok();
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        true
    }

    /// Closed by the player before there was a picture. Soon, or while nobody could have seen one, that
    /// says nothing either way. Later it is what somebody does with a window that stays black, and the start
    /// counts like one that fell over.
    fn closed_early(&self, hidden: bool) {
        if let Some(Tried { home, mut journal, since, .. }) = self.lock().take()
            && (hidden || since.elapsed() < UP)
        {
            journal.starts = journal.starts.saturating_sub(1);
            let _ = journal.write(home.staging());
        }
    }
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
        // One of another version, or that names a program of somebody else: the updater's thread
        // clears that up.
        let is_mine = |j: &Journal| j.to == life.caller.app.build() && life.caller.is_helper(&j.helper);
        let journal = life.home.as_ref().and_then(|home| Journal::read(home.staging())).filter(is_mine);
        let (Some(home), Some(mut journal)) = (&life.home, journal) else { return Some(life) };
        let is_done_with = matches!(journal.state, State::Failed | State::Undoing) || journal.starts >= MOST_STARTS;
        life.stuck = journal.stuck || process::is_to_stay();
        if is_done_with && !life.stuck {
            match journal.count_undo(home.staging()).and_then(|()| life.caller.undo(&journal.helper)) {
                Ok(()) => return None,
                Err(e) => eprintln!("{SAYS}: no way back: {e}"),
            }
            life.stuck = true;
        }
        journal.starts += 1;
        let _ = journal.set(State::Trial, home.staging());
        let since = Instant::now();
        *life.trial.lock() = Some(Tried { home: home.clone(), journal, stuck: life.stuck, since });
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
