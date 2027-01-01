//! What the pages and the match share: the range, while one is open. The pages are given to the program in
//! a box, so whoever runs the match takes a [`Link`] out of them before.

use std::cell::{RefCell, RefMut};
use std::rc::Rc;

use ig_desk::Desk;
use ig_shell::Keep;
use ig_sim::{Arena, Player};

use crate::bests::Store;
use crate::keys::Keys;
use crate::places::Places;
use crate::range::{Range, Way};
use crate::runs::{Carry, Kept, Runs, WeekNews};
use crate::words::Nth;

/// Runs that are not at the server yet.
const RUNS: &str = "weekly-runs";

/// What became of a run nobody watches any more. None: somebody else's, or nothing came of it.
pub(crate) fn told(news: &WeekNews) -> Option<String> {
    Some(match news {
        WeekNews::Saved(s) if s.guest => "Your weekly run is saved".into(),
        WeekNews::Saved(s) => format!("Your weekly run is saved: {} of {}", Nth(s.place), s.of),
        WeekNews::Kept(_) => "Your weekly run is in, an earlier one was better".into(),
        WeekNews::Away => "No connection, your weekly run wasn’t saved".into(),
        WeekNews::Refused | WeekNews::OldGame => "Your weekly run didn’t count".into(),
        WeekNews::Saving | WeekNews::TooLong => return None,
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
    /// The file with such runs was read, and whose they were when it was written.
    kept: Option<Option<u64>>,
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

    /// A run that is done stays on the disk until the server has it.
    pub(crate) fn keep_runs(&mut self, keep: &Keep, desk: &Desk, clock: f64, ended: bool) {
        let (site, who) = (desk.site(), desk.mark());
        let mut changed = ended || self.kept.is_some_and(|whose| whose != who);
        if self.kept.is_none() {
            let all: Vec<Kept> = keep.read(RUNS);
            let back: Vec<Runs> = all.iter().filter_map(|kept| Runs::back(kept, site, who, clock)).collect();
            changed |= back.len() < all.len();
            self.left.extend(back.into_iter().map(|runs| (runs, Carry::default())));
        }
        let open = self.range.as_mut().and_then(|r| r.weekly.as_mut());
        open.into_iter().chain(self.left.iter_mut().map(|l| &mut l.0)).for_each(|runs| changed |= runs.changed());
        self.kept = Some(who);
        if !changed {
            return;
        }
        let open = self.range.as_ref().and_then(|r| r.weekly.as_ref());
        let all = open.into_iter().chain(self.left.iter().map(|l| &l.0)).flat_map(|runs| runs.keep(site, who));
        keep.write(RUNS, &all.collect::<Vec<Kept>>());
    }

    pub(crate) fn store(&self) -> Option<&Store> {
        self.range.as_ref().map(|r| &r.store).or(self.store.as_ref())
    }
}
