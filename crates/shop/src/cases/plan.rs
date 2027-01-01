//! When everything of an opening happens: `shot`, `finish` and `openAll` of
//! `src/screens/case/stage.ts`, second for second. The result is known before this starts, and
//! nothing in it hints at a better one.

use ig_items::{Slot, Tier};

use super::deck::{Card, big, hold};
use super::spin::{ALONE, Ending, FAST, Spin};
use super::spring::Dice;

/// Seconds from the stop of the ring until the thing comes off its card.
fn rest(tier: Tier) -> f32 {
    [0.16, 0.18, 0.24, 0.32, 0.46, 0.55, 0.65][tier as usize]
}

/// Out of its card, up into the light, to its place beside the robot, and onto it.
pub const OUT: f32 = 0.24;
pub const LIFT: f32 = 0.42;
pub const ASIDE: f32 = 0.5;
pub const SEAT: f32 = 0.32;
/// From the ring to the shelf.
pub const FLIES: f32 = 0.42;

/// What was in the case.
#[derive(Clone, Copy, Debug)]
pub struct Got {
    pub card: Card,
    /// It has a sound of its own.
    pub anomalous: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Do {
    /// The robot turns to the case, which knocks.
    Begin,
    /// A case of the pile comes down.
    Drop(usize),
    Shot,
    /// The cards come out.
    Ring,
    /// The robot takes the mark into its sight.
    Aim,
    Lean,
    Breath,
    Land,
    /// The thing comes off its card.
    Free,
    /// The ring is gone.
    Clear,
    Glow,
    /// The words may come.
    Words,
    Paper,
    /// From the light to where it stays.
    Hop,
    /// It is there.
    Worn,
    Settle,
    /// "Open all": this one leaves the ring, and stands on the shelf.
    Leave(usize),
    Stand(usize),
    /// The camera goes down to the shelf.
    ToShelf,
}

pub struct Plan {
    pub todo: Vec<(f32, Do)>,
    pub spin: Spin,
    pub fast: bool,
    /// The cards begin to turn, and stop.
    pub from: f32,
    pub stop: f32,
    /// The thing comes off its card, and goes from the light to its place.
    pub free: f32,
    pub hop: f32,
    /// Everything has happened.
    pub end: f32,
}

/// Nothing to put on: a picture that stays beside the robot. Without dolls that is so with all.
pub fn stays(slot: Slot) -> bool {
    !crate::DOLLS || matches!(slot, Slot::Intro | Slot::Parting)
}

pub fn one(got: &Got, fast: bool, dice: &mut Dice) -> Plan {
    let tier = got.card.tier;
    let (big, rank) = (big(tier), tier as usize);
    // It is not told what was won.
    let spin = Spin::new(if fast { &FAST } else { &ALONE }, None, &mut || dice.roll());
    let pull = if fast { 0.1 } else { 0.42 };
    let from = pull + 0.05;
    let stop = from + spin.stop;
    let free = stop + if fast { 0.08 } else { rest(tier) };
    // Light first, then sound a hair after, then the words.
    let glow = free + 0.1;
    let hop = (free + 0.62).max(glow + hold(tier, fast));
    let mut todo = vec![
        (0.0, Do::Begin),
        (pull, Do::Shot),
        (from, Do::Ring),
        (pull + if fast { 0.12 } else { 0.34 }, Do::Aim),
        (from + (spin.slow - 0.5).max(0.1), Do::Lean),
        (stop, Do::Land),
        (free, Do::Free),
        (free + 0.9, Do::Clear),
        (glow, Do::Glow),
        (glow + [0.14, 0.14, 0.28, 0.28, 0.55, 0.55, 0.55][rank], Do::Words),
        (hop, Do::Hop),
    ];
    if spin.stop - spin.edge >= 0.2 {
        todo.push((from + spin.edge, Do::Breath));
    }
    if big {
        todo.push((glow + 0.5, Do::Paper));
    }
    let settled = if stays(got.card.slot) {
        todo.push((hop + ASIDE, Do::Worn));
        hop + ASIDE
    } else {
        todo.push((hop + SEAT, Do::Worn));
        hop + SEAT + if big { 1.1 } else { 0.42 }
    };
    todo.push((settled, Do::Settle));
    done(todo, spin, fast, [from, stop, free, hop])
}

/// Where the thing number `i` of "Open all" leaves the ring, in seconds from the first one.
pub fn every(n: usize) -> f32 {
    if n > 6 { 0.13 } else { 0.2 }
}

pub fn all(n: usize, dice: &mut Dice) -> Plan {
    // Which cards are yours is said at once.
    let spin = Spin::new(&FAST, Some(Ending::Dead), &mut || dice.roll());
    let shot = 0.62;
    let from = shot + 0.04;
    let stop = from + spin.stop;
    let start = stop + 0.16;
    let mut todo = vec![(0.0, Do::Begin), (shot, Do::Shot), (from, Do::Ring), (from, Do::Aim), (stop, Do::Land)];
    todo.extend((0..n.min(3)).map(|i| (0.05 + i as f32 * 0.09, Do::Drop(i))));
    for i in 0..n {
        let t = start + i as f32 * every(n);
        todo.extend([(t, Do::Leave(i)), (t + FLIES, Do::Stand(i))]);
    }
    let last = start + n.saturating_sub(1) as f32 * every(n);
    todo.extend([(last, Do::ToShelf), (last + FLIES + 0.3, Do::Clear)]);
    done(todo, spin, true, [from, stop, start, f32::INFINITY])
}

fn done(mut todo: Vec<(f32, Do)>, spin: Spin, fast: bool, [from, stop, free, hop]: [f32; 4]) -> Plan {
    todo.sort_by(|a, b| a.0.total_cmp(&b.0));
    let end = todo.last().map_or(0.0, |(t, _)| *t);
    Plan { todo, spin, fast, from, stop, free, hop, end }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn when(p: &Plan, what: Do) -> f32 {
        p.todo.iter().find(|(_, d)| *d == what).unwrap().0
    }

    #[test]
    fn what_is_rare_takes_its_time_only_after_the_ring_has_stopped() {
        let mut dice = Dice::from(21);
        let got = |id: &str| Got { card: ig_items::item(id).unwrap(), anomalous: false };
        let (cap, crown) = (got("hat.cap"), got("hat.crown"));
        assert!(crown.card.tier >= Tier::Legendary && cap.card.tier == Tier::Common);
        for _ in 0..50 {
            // The same chance: the same way, whatever is in it.
            let mut same = dice.clone();
            let (a, b) = (one(&cap, false, &mut dice), one(&crown, false, &mut same));
            assert_eq!((a.stop, a.spin.land), (b.stop, b.spin.land));
            assert!(b.free > a.free && b.hop - b.free > a.hop - a.free);
            // No word and no light before it has stopped.
            for p in [&a, &b] {
                assert!(when(p, Do::Glow) > p.stop && when(p, Do::Words) > when(p, Do::Glow));
                assert!(p.todo.windows(2).all(|w| w[0].0 <= w[1].0) && p.end >= p.hop);
            }
        }
    }

    #[test]
    fn all_of_them_reach_the_shelf_before_the_end() {
        let p = all(12, &mut Dice::from(8));
        let stands: Vec<f32> = (0..12).map(|i| when(&p, Do::Stand(i))).collect();
        assert!(stands.windows(2).all(|w| w[0] < w[1]) && *stands.last().unwrap() < p.end);
        assert!(when(&p, Do::Leave(0)) > p.stop);
    }
}
