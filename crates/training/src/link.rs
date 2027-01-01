//! What the pages and the match share: the range, while one is open. The pages are given to the program in
//! a box, so whoever runs the match takes a [`Link`] out of them before.

use std::cell::{RefCell, RefMut};
use std::rc::Rc;
use std::thread::JoinHandle;

use ig_desk::Desk;
use ig_shell::Keep;
use ig_sim::{Arena, Player};

use crate::bests::Store;
use crate::keys::Keys;
use crate::places::Places;
use crate::range::{Range, Way};
use crate::runs::{Carry, Kept, Owner, Runs, WeekNews};
use crate::weekly::week_of;
use crate::words::Nth;

/// Runs that are not at the server yet.
const RUNS: &str = "weekly-runs";
/// Seconds: a disk that is full is not tried every frame.
const AGAIN: f64 = 5.0;

/// What became of a run nobody watches any more. None: somebody else's, or nothing came of it.
pub(crate) fn told(news: &WeekNews) -> Option<String> {
    Some(match news {
        WeekNews::Saved(s) if s.guest => "Your weekly run is saved".into(),
        WeekNews::Saved(s) => format!("Your weekly run is saved: {} of {}", Nth(s.place), s.of),
        WeekNews::Kept(_) => "Your weekly run is in, an earlier one was better".into(),
        WeekNews::Away => "No connection, your weekly run wasn’t saved".into(),
        WeekNews::Refused | WeekNews::OldGame => "Your weekly run didn’t count".into(),
        WeekNews::Saving | WeekNews::TooLong | WeekNews::SignedOut => return None,
    })
}

#[derive(Debug, Default)]
pub(crate) struct Shared {
    pub range: Option<Range>,
    /// While no range is open. None: not read yet.
    store: Option<Store>,
    places: Option<Rc<Places>>,
    /// What a page led to, until somebody goes there.
    pub wanted: Option<Way>,
    /// Of this week's challenge, while the open one is for that …
    pub carry: Carry,
    /// … and of those that were left with a run still on its way, or that an earlier time left.
    pub left: Vec<(Runs, Carry)>,
    /// Of somebody who is not here now, and until when the server would take them.
    away: Vec<(Kept, f64)>,
    /// Who we are, as far as that is about those runs. None: their file was not read yet.
    owner: Option<(u32, Owner)>,
    /// They are not on the disk as they are.
    dirty: bool,
    /// They are being written down: true once that is done.
    saving: Option<JoinHandle<bool>>,
    /// Not before that again.
    wait: f64,
    keys: Option<Keys>,
    sensitivity: f64,
    /// The bests of the last one are not written yet.
    pub save: bool,
    /// On the week's board. Empty for a guest.
    pub name: String,
    pub clock: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Link(pub(crate) Rc<RefCell<Shared>>);

impl Link {
    /// The pages have led to the range: [`Ask::Resume`](ig_shell::Ask::Resume) then means this, and
    /// whoever runs the match answers it with [`Link::enter`].
    pub fn wanted(&self) -> Option<Way> {
        self.0.borrow().wanted
    }

    /// Opens the range for whatever the last page led to, or else the hub. `map` is
    /// `assets/maps/training.map`. Puts the player where it begins.
    pub fn enter(&self, map: &Arena, you: &mut Player, gun: &mut f64) {
        let way = self.wanted().unwrap_or_default();
        self.enter_for(way, map, you, gun);
    }

    pub fn enter_for(&self, way: Way, map: &Arena, you: &mut Player, gun: &mut f64) {
        self.leave();
        let mut shared = self.0.borrow_mut();
        let Shared { range, store, places, keys, sensitivity, name, clock, .. } = &mut *shared;
        // The ground of the pit is worked out once.
        let places = places.get_or_insert_with(|| Rc::new(Places::new(map)));
        let weekly = (way == Way::Weekly).then(|| Runs::new(name));
        let mut new = Range::new(places, store.take().unwrap_or_default(), way, weekly, *clock);
        if let Some(keys) = keys {
            new.set_keys(*keys);
        }
        new.sensitivity = *sensitivity;
        new.settle(you, gun);
        *range = Some(new);
        shared.wanted = None;
    }

    /// The match is another one now, or none.
    pub fn leave(&self) {
        let mut shared = self.0.borrow_mut();
        let Some(range) = shared.range.take() else { return };
        shared.save |= range.errands.save;
        shared.store = Some(range.store);
        let carry = std::mem::take(&mut shared.carry);
        shared.left.extend(range.weekly.filter(Runs::is_sending).map(|runs| (runs, carry)));
    }

    /// A word about a run that was finished is to come any moment: the program had better wait for it a
    /// little before it ends.
    pub fn is_arriving(&self) -> bool {
        let shared = self.0.borrow();
        let open = shared.range.as_ref().and_then(|r| r.weekly.as_ref());
        open.into_iter().chain(shared.left.iter().map(|l| &l.0)).any(Runs::is_arriving)
    }

    /// The program ends: what is not on the disk yet is, once this comes back.
    pub fn finish(&self, keep: &Keep) {
        let mut shared = self.0.borrow_mut();
        shared.written(f64::MAX);
        if std::mem::take(&mut shared.dirty) {
            keep.write_through(RUNS, &shared.pending());
        }
    }

    /// While one is open. Let go of it before the pages are called again: they borrow it, too.
    pub fn range(&self) -> Option<RefMut<'_, Range>> {
        RefMut::filter_map(self.0.borrow_mut(), |s| s.range.as_mut()).ok()
    }

    /// The player's keys and how fast they turn, at first and whenever one of them changes.
    pub fn settings(&self, keys: Keys, sensitivity: f64) {
        let mut shared = self.0.borrow_mut();
        (shared.keys, shared.sensitivity) = (Some(keys), sensitivity);
        if let Some(range) = &mut shared.range {
            range.set_keys(keys);
            range.sensitivity = sensitivity;
        }
    }
}

impl Shared {
    /// Reads what was kept the last time, once.
    pub(crate) fn load(&mut self, keep: &Keep) {
        if self.store.is_none() && self.range.is_none() {
            self.store = Some(Store::load(keep));
        }
    }

    /// Whose runs these are. What somebody else did waits until they are back.
    pub(crate) fn sort_runs(&mut self, keep: &Keep, desk: &Desk, now: f64, clock: f64) {
        let before = match &self.owner {
            Some((person, owner)) if *person == desk.person() && owner.is(desk) => return self.forget_old(now, clock),
            Some(before) => Some(before.clone()),
            None => {
                let all: Vec<Kept> = keep.read(RUNS);
                self.dirty |= !all.iter().all(Kept::is_sound);
                self.away =
                    all.into_iter().filter(Kept::is_sound).map(|k| (k.until(now), k)).map(|(u, k)| (k, u)).collect();
                None
            }
        };
        if let Some((_, theirs)) = before.as_ref().filter(|(person, _)| *person != desk.person()) {
            self.put_away(theirs);
        }
        self.dirty |= before.is_some() && !self.pending().is_empty();
        let owner = Owner::of(desk);
        // At once after the start, and otherwise once an answer that is on its way has been there.
        let at = if before.is_some() { now + 2.0 } else { now };
        for (kept, until) in self.away.extract_if(.., |(kept, _)| kept.is_of(&owner)) {
            self.left.push((Runs::back(&kept, until, at, clock), Carry::default()));
        }
        self.owner = Some((desk.person(), owner));
    }

    fn put_away(&mut self, theirs: &Owner) {
        let open = self.range.as_mut().and_then(|r| r.weekly.as_mut());
        for runs in open.into_iter().chain(self.left.iter_mut().map(|l| &mut l.0)) {
            self.away.extend(runs.another(theirs));
        }
        self.carry = Carry::default();
    }

    /// The server has forgotten the account we are signed in to.
    pub(crate) fn signed_out(&mut self, desk: &mut Desk) {
        let Some((_, owner)) = self.owner.clone() else { return };
        self.put_away(&owner);
        if let Some(runs) = self.range.as_mut().and_then(|r| r.weekly.as_mut()) {
            runs.signed_out();
        }
        desk.who();
    }

    fn forget_old(&mut self, now: f64, clock: f64) {
        let all = self.away.len();
        self.away.retain(|(kept, until)| now < *until && (*until < f64::MAX || !kept.is_old(week_of(clock))));
        self.dirty |= self.away.len() < all;
    }

    fn pending(&self) -> Vec<Kept> {
        let open = self.range.as_ref().and_then(|r| r.weekly.as_ref());
        let ours = open.into_iter().chain(self.left.iter().map(|l| &l.0));
        let owner = self.owner.iter().map(|o| &o.1);
        let ours = owner.flat_map(|owner| ours.clone().flat_map(move |runs| runs.keep(owner)));
        ours.chain(self.away.iter().map(|a| a.0.clone())).collect()
    }

    /// Takes what came of the last writing, if that is done or has to be.
    fn written(&mut self, now: f64) {
        if let Some(saving) = self.saving.take_if(|s| now == f64::MAX || s.is_finished())
            && !saving.join().unwrap_or(false)
        {
            (self.dirty, self.wait) = (true, now + AGAIN);
        }
    }

    /// A run that is done stays on the disk until the server has it. Another thread writes that down.
    pub(crate) fn keep_runs(&mut self, keep: &Keep, now: f64, ended: bool) {
        self.dirty |= ended;
        let open = self.range.as_mut().and_then(|r| r.weekly.as_mut());
        let all = open.into_iter().chain(self.left.iter_mut().map(|l| &mut l.0));
        // All of them, for each says so once.
        all.for_each(|runs| self.dirty |= runs.changed());
        self.written(now);
        if !self.dirty || self.saving.is_some() || now < self.wait {
            return;
        }
        let (keep, all) = (keep.clone(), self.pending());
        let write = move || keep.write_through(RUNS, &all);
        self.saving = std::thread::Builder::new().name("weekly runs".into()).spawn(write).ok();
        (self.dirty, self.wait) = (self.saving.is_none(), if self.saving.is_none() { now + AGAIN } else { 0.0 });
    }

    pub(crate) fn store(&self) -> Option<&Store> {
        self.range.as_ref().map(|r| &r.store).or(self.store.as_ref())
    }
}
