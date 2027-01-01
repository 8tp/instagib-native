//! Which song is next: the one that hasn't been heard for the longest, and never a piece that is among
//! the last four songs, whichever of its takes that was. `src/music/rotation.ts`.

use super::songs::Song;

const APART: usize = 4;

/// Numbers that look random and are the same for the same beginning.
#[derive(Clone)]
pub(crate) struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Dice {
        Dice(seed % 2_147_483_646 + 1)
    }

    /// At least 0 and below 1.
    pub fn roll(&mut self) -> f64 {
        self.0 = self.0 * 16807 % 2_147_483_647;
        self.0 as f64 / 2_147_483_647.0
    }
}

/// Songs are numbers here: their places in the list.
pub(crate) struct Rotation {
    songs: Vec<Song>,
    /// Settles it between two that were never heard.
    order: Vec<usize>,
    /// What was played, and how much of it counts: "previous" goes back.
    log: Vec<usize>,
    here: usize,
    dice: Dice,
}

impl Rotation {
    /// `recent`: what was heard last time.
    pub fn new(songs: Vec<Song>, shuffled: bool, recent: &[String], dice: Dice) -> Rotation {
        let log: Vec<usize> = recent.iter().filter_map(|id| songs.iter().position(|s| s.id == *id)).collect();
        let mut all = Rotation { order: Vec::new(), here: log.len(), log, songs, dice };
        all.mix(shuffled);
        all
    }

    pub fn song(&self, i: usize) -> &Song {
        &self.songs[i]
    }

    /// The last four.
    pub fn recent(&self) -> &[usize] {
        &self.log[self.here.saturating_sub(APART)..self.here]
    }

    /// The next one, without going there.
    pub fn peek(&self, ok: impl Fn(usize) -> bool) -> Option<usize> {
        // There is one ahead after "previous".
        self.log.get(self.here).copied().filter(|i| ok(*i)).or_else(|| self.choose(ok))
    }

    pub fn next(&mut self, ok: impl Fn(usize) -> bool) -> Option<usize> {
        let next = self.peek(ok)?;
        if self.log.get(self.here) == Some(&next) {
            self.here += 1;
        } else {
            self.go(next);
        }
        Some(next)
    }

    pub fn prev(&mut self, ok: impl Fn(usize) -> bool) -> Option<usize> {
        let at = self.log[..self.here.saturating_sub(1)].iter().rposition(|i| ok(*i))?;
        self.here = at + 1;
        Some(self.log[at])
    }

    /// Somewhere else: this one now.
    pub fn go(&mut self, song: usize) {
        self.log.truncate(self.here);
        self.log.push(song);
        if self.log.len() > 60 {
            self.log.drain(..30);
        }
        self.here = self.log.len();
    }

    /// The menu's own song, its takes in turn. Heard just now: only to go on where it was left.
    pub fn own(&self, ok: impl Fn(usize) -> bool, left: bool) -> Option<usize> {
        let mine: Vec<usize> = self.order.iter().copied().filter(|i| self.songs[*i].menu() && ok(*i)).collect();
        match mine.iter().find(|i| self.recent().contains(i)) {
            Some(now) => left.then_some(*now),
            None => self.oldest(mine),
        }
    }

    /// Shuffle was switched on or off: it counts from the next song on.
    pub fn shuffle(&mut self, on: bool) {
        self.log.truncate(self.here);
        self.mix(on);
    }

    fn choose(&self, ok: impl Fn(usize) -> bool) -> Option<usize> {
        let near = |i: &usize| self.recent().iter().any(|r| self.songs[*r].piece == self.songs[*i].piece);
        let all: Vec<usize> = self.order.iter().copied().filter(|i| ok(*i)).collect();
        let far: Vec<usize> = all.iter().copied().filter(|i| !near(i)).collect();
        if !far.is_empty() {
            return self.oldest(far);
        }
        // Too few can be had.
        let now = self.here.checked_sub(1).map(|i| self.log[i]);
        self.oldest(all.into_iter().filter(|i| Some(*i) != now).collect())
    }

    fn oldest(&self, from: Vec<usize>) -> Option<usize> {
        // The first of those that are as old as each other.
        let last = self.here.max(1).min(self.log.len());
        from.into_iter().min_by_key(|i| self.log[..last].iter().rposition(|l| l == i).map_or(0, |at| at + 1))
    }

    fn mix(&mut self, shuffled: bool) {
        self.order = (0..self.songs.len()).collect();
        if shuffled {
            for n in (1..self.order.len()).rev() {
                let k = (self.dice.roll() * (n + 1) as f64) as usize;
                self.order.swap(n, k);
            }
        }
    }
}
