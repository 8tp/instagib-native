//! Whether a version that is new here runs. It goes round, and where somebody can see its window there are
//! pictures in it: either can be missing without the other.

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering::Relaxed};
use std::time::Duration;

/// For how long a window that is seen may stand still.
pub const UP: Duration = if cfg!(feature = "trial") { Duration::from_secs(4) } else { Duration::from_secs(20) };
/// A new version that draws for so long in the menus, runs.
const RUNS: Duration = Duration::from_secs(2);
const RUNS_FRAMES: u32 = 60;
/// Until the loop goes round for the first time: a computer that sees the program for the first time reads
/// all of it, and makes what the graphics card needs.
pub const BEGINS: Duration = UP.saturating_mul(3);

/// What the app's loop says of itself, in every turn.
#[derive(Default)]
pub struct Seen {
    turns: AtomicU32,
    frames: AtomicU32,
    drawn: AtomicBool,
    /// Whether somebody can see the window: 0 as long as nobody has said so, 1 no, 2 yes.
    sight: AtomicU8,
}

impl Seen {
    pub fn turn(&self, drawn: bool) {
        self.turns.fetch_add(1, Relaxed);
        self.frames.fetch_add(u32::from(drawn), Relaxed);
        self.drawn.store(drawn, Relaxed);
    }

    pub fn set_sight(&self, yes: bool) {
        self.sight.store(1 + u8::from(yes), Relaxed);
    }

    pub fn now(&self) -> Sight {
        Sight {
            turns: self.turns.load(Relaxed),
            frames: self.frames.load(Relaxed),
            drawn: self.drawn.load(Relaxed),
            sight: [None, Some(false), Some(true)][usize::from(self.sight.load(Relaxed).min(2))],
        }
    }
}

/// How often the app's loop has gone round, how many pictures came of it, whether the last turn had one,
/// and whether there was somebody to see it. A minimised window has no pictures, and neither has one whose
/// graphics card refuses each of them.
#[derive(Clone, Copy, Default)]
pub struct Sight {
    pub turns: u32,
    pub frames: u32,
    pub drawn: bool,
    pub sight: Option<bool>,
}

impl Sight {
    /// The third picture is asked for when the first has been shown.
    pub fn was_seen(self) -> bool {
        self.frames >= 3
    }
}

/// What a new version has shown of itself so far.
#[derive(Default)]
pub struct Proof {
    last: Sight,
    /// Without a turn.
    still: Duration,
    /// In sight and without a new picture.
    dark: Duration,
    ran: Duration,
}

impl Proof {
    /// `took`: since the last look. `Some`: it runs, or it does not.
    pub fn look(&mut self, now: Sight, in_menus: bool, took: Duration) -> Option<bool> {
        let last = std::mem::replace(&mut self.last, now);
        let (turns, draws) = (now.turns != last.turns, now.frames != last.frames);
        self.still = if turns { Duration::ZERO } else { self.still + took };
        // Without a word on who can see it, a window that has just had a picture is taken for one in sight.
        let in_sight = now.sight.unwrap_or(now.drawn);
        self.dark = match (draws, in_sight) {
            (true, _) => Duration::ZERO,
            (false, true) => self.dark + took,
            (false, false) => self.dark,
        };
        if draws && now.drawn && in_menus {
            self.ran += took;
        }
        let limit = if now.turns == 0 { BEGINS } else { UP };
        let runs = self.ran >= RUNS && now.frames >= RUNS_FRAMES;
        if runs || self.still >= limit || self.dark >= UP { Some(runs) } else { None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAP: Duration = Duration::from_millis(50);

    /// Looks every 50 ms for so many seconds. What the app does in between is up to `each`.
    fn proof(seconds: u32, mut each: impl FnMut(u32, &mut Sight) -> bool) -> (Option<bool>, f64) {
        let (mut proof, mut sight) = (Proof::default(), Sight::default());
        for i in 0..seconds * 20 {
            let in_menus = each(i, &mut sight);
            if let Some(word) = proof.look(sight, in_menus, NAP) {
                return (Some(word), f64::from(i + 1) / 20.0);
            }
        }
        (None, f64::from(seconds))
    }

    fn draws(sight: &mut Sight, drawn: bool) {
        sight.drawn = drawn;
        sight.turns += 5;
        sight.frames += if drawn { 5 } else { 0 };
    }

    #[test]
    fn a_version_that_draws_in_the_menus_runs() {
        for sight in [None, Some(true)] {
            let all = |_, now: &mut Sight| {
                now.sight = sight;
                draws(now, true);
                true
            };
            assert_eq!(proof(60, all), (Some(true), 2.0));
            // A run says nothing of the menus, and nothing against it.
            let run = |_, now: &mut Sight| {
                now.sight = sight;
                draws(now, true);
                false
            };
            assert_eq!(proof(300, run), (None, 300.0));
        }
    }

    /// Minimised, behind another window or on a locked screen, for as long as the player likes.
    #[test]
    fn a_window_that_nobody_can_see_is_no_hang() {
        let up = UP.as_secs() as u32;
        for sight in [None, Some(false)] {
            let later = |i, now: &mut Sight| {
                let comes = i >= 10 * up * 20;
                now.sight = sight.map(|_| comes);
                draws(now, comes);
                true
            };
            assert_eq!(proof(11 * up, later), (Some(true), f64::from(10 * up) + 2.0));
        }
    }

    #[test]
    fn one_that_stands_still_is_a_hang() {
        let up = UP.as_secs_f64();
        // In sight after a second, and the same picture ever since; or out of sight, and it does nothing.
        for drawn in [true, false] {
            let stops = |i, now: &mut Sight| {
                if i < 20 {
                    draws(now, drawn);
                }
                true
            };
            assert_eq!(proof(60, stops), (Some(false), 1.0 + up), "drawn: {drawn}");
        }
        // It never gets as far as its first turn.
        assert_eq!(proof(3 * UP.as_secs() as u32 + 9, |_, _| true), (Some(false), 3.0 * up));
    }

    /// It goes round, and the window is in front of the player and stays black.
    #[test]
    fn one_without_a_picture_is_not_one_that_nobody_sees() {
        let up = UP.as_secs_f64();
        let black = |_, now: &mut Sight| {
            now.sight = Some(true);
            draws(now, false);
            true
        };
        assert_eq!(proof(60, black), (Some(false), up));
        // One picture, and then the card refuses each.
        let goes_black = |i, now: &mut Sight| {
            now.sight = Some(true);
            draws(now, i == 0);
            true
        };
        assert_eq!(proof(60, goes_black), (Some(false), up + NAP.as_secs_f64()));
        // Time in which it is hidden counts neither for it nor against it.
        let now_and_then = |i, now: &mut Sight| {
            now.sight = Some(i % 2 == 0);
            draws(now, false);
            true
        };
        assert_eq!(proof(100, now_and_then).1, 2.0 * up - NAP.as_secs_f64());
        // Nobody says whether it can be seen: whoever closes it decides, see `Life::end`.
        let unknown = |_, now: &mut Sight| {
            draws(now, false);
            true
        };
        assert_eq!(proof(100, unknown).0, None);
    }
}
