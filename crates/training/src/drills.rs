//! `src/game/training/drills.ts`: what happens in each drill: which robots come, from where, and what
//! they do.

use ig_sim::Vec3;
use ig_sim::maths::{atan2, cos, hypot, max, min, sin};

use crate::dice::Dice;
use crate::pilots::{Drop, Flier, Peek, Pilot, Shuffle, Strafe};
use crate::robots::Key;
use crate::tables::{Spot, Zone, tables};

/// Somebody who comes.
pub struct Entry {
    pub at: Vec3,
    pub pilot: Pilot,
    pub key: Key,
}

fn dist(a: Vec3, b: Vec3) -> f64 {
    hypot(a[0] - b[0], a[2] - b[2])
}

/// The next place somebody steps out of: not where the last one stood, and far enough from it that one
/// has to move the mouse.
pub fn next_spot(d: &mut Dice, from: Vec3, last: Option<usize>, doors: bool) -> usize {
    let t = tables();
    let angle = |s: &Spot| atan2(s.show[0] - from[0], from[2] - s.show[2]);
    let fits = |i: usize, s: &Spot| {
        let away = |l: usize| l != i && (angle(s) - angle(&t.spots[l])).abs() > 0.17;
        (!doors || s.door) && last.is_none_or(away)
    };
    let list: Vec<(usize, &Spot)> = t.spots.iter().enumerate().filter(|(i, s)| fits(*i, s)).collect();
    let bands = t.bands.iter().filter(|b| list.iter().any(|(_, s)| s.band == b.band));
    let bands: Vec<(&str, f64)> = bands.map(|b| (b.band.as_str(), b.weight)).collect();
    let band = d.weighted(&bands);
    let there: Vec<usize> = list.iter().filter(|(_, s)| s.band == band).map(|(i, _)| *i).collect();
    d.pick(&there)
}

pub fn step_out(spot: usize) -> Entry {
    let s = &tables().spots[spot];
    Entry { at: s.hide, pilot: Pilot::Peek(Peek::new(s.hide, s.show, s.via)), key: Key::None }
}

fn place(d: &mut Dice, a: &Zone) -> Vec3 {
    let x = d.range(a.x0 + 1.0, a.x1 - 1.0);
    [x, a.top + 0.05, d.range(a.z0 + 0.8, a.z1 - 0.8)]
}

/// A zone nobody is in, if there is one.
fn other(d: &mut Dice, list: &[Zone], taken: &[Key]) -> (usize, Zone) {
    let all = || list.iter().enumerate().map(|(i, z)| (i, z.weight));
    let free: Vec<(usize, f64)> = all().filter(|(i, _)| !taken.contains(&Key::Zone(*i))).collect();
    let i = if free.is_empty() { d.weighted(&all().collect::<Vec<_>>()) } else { d.weighted(&free) };
    (i, list[i])
}

pub fn strafer(d: &mut Dice, taken: &[Key]) -> Entry {
    let (i, zone) = other(d, &tables().ground, taken);
    let at = place(d, &zone);
    Entry { at, pilot: Pilot::Strafe(Strafe::new(zone, d.fork())), key: Key::Zone(i) }
}

pub fn airborne(d: &mut Dice, taken: &[Key]) -> Entry {
    let t = tables();
    if d.chance(0.25) {
        let ledges: Vec<(usize, f64)> = t.ledges.iter().enumerate().map(|(i, l)| (i, l.weight)).collect();
        let l = &t.ledges[d.weighted(&ledges)];
        return Entry { at: l.from, pilot: Pilot::Drop(Drop::new(l.edge, l.below, d.fork())), key: Key::Ledge };
    }
    let (i, zone) = other(d, &t.sky, taken);
    let at = place(d, &zone);
    Entry { at, pilot: Pilot::Flier(Flier::new(zone, d.fork())), key: Key::Zone(i) }
}

/// Only the head counts: behind a wall as high as the chest, or in the open.
pub fn head_only(d: &mut Dice, taken: &[Key]) -> Entry {
    let t = tables();
    if d.chance(0.5) {
        let walls = t.low_walls.iter().enumerate().filter(|(i, _)| !taken.contains(&Key::Low(*i)));
        let walls: Vec<(usize, f64)> = walls.map(|(i, w)| (i, w.weight)).collect();
        if !walls.is_empty() {
            let i = d.weighted(&walls);
            let w = &t.low_walls[i];
            let k = d.roll();
            let at = [w.a[0] + (w.b[0] - w.a[0]) * k, w.a[1], w.a[2]];
            return Entry { at, pilot: Pilot::Shuffle(Shuffle::new(w.a, w.b, d.fork())), key: Key::Low(i) };
        }
    }
    let (i, zone) = other(d, &t.ground, taken);
    let (y, mid) = (zone.top + 0.05, (zone.z0 + zone.z1) / 2.0);
    let (a, b) = ([zone.x0 + 0.8, y, mid], [zone.x1 - 0.8, y, mid]);
    let at = [d.range(a[0], b[0]), y, mid];
    Entry { at, pilot: Pilot::Shuffle(Shuffle::new(a, b, d.fork())), key: Key::Zone(i) }
}

/// The warm-up's second part: they are around us, as near as in a match.
pub fn around(d: &mut Dice, me: Vec3, yaw: f64, others: &[Vec3]) -> Entry {
    let floors: Vec<(Zone, f64)> = tables().floors.iter().map(|z| (*z, z.weight)).collect();
    let (mut best, mut most) = (None, f64::NEG_INFINITY);
    for _ in 0..14 {
        let zone = d.weighted(&floors);
        let at = place(d, &zone);
        let far = dist(at, me);
        let turn = atan2(-(at[0] - me[0]), -(at[2] - me[2])) - yaw;
        let side = atan2(sin(turn), cos(turn)).abs();
        // 8 to 15 m away, to the front or the side, and not where another one is.
        let crowded = if others.iter().any(|o| dist(*o, at) < 5.0) { 3.0 } else { 0.0 };
        let good = -max(0.0, 8.0 - far) * 2.0 - max(0.0, far - 15.0) - max(0.0, side - 1.5) * 4.0 - crowded + d.roll();
        if good > most {
            (most, best) = (good, Some((zone, at)));
        }
    }
    // Fourteen numbers, and each is more than nothing.
    let (zone, at) = best.unwrap_or((floors[0].0, me));
    let part = Zone {
        x0: max(zone.x0, at[0] - 5.0),
        x1: min(zone.x1, at[0] + 5.0),
        z0: max(zone.z0, at[2] - 4.0),
        z1: min(zone.z1, at[2] + 4.0),
        ..zone
    };
    let pilot = if d.chance(0.7) {
        Pilot::Strafe(Strafe::new(part, d.fork()))
    } else {
        Pilot::Flier(Flier::new(part, d.fork()))
    };
    Entry { at, pilot, key: Key::None }
}

/// A place out of sight, `yaw` being where we look. Not right behind us: there both ears hear the same,
/// and nobody could say which way to turn.
pub fn behind_you(d: &mut Dice, me: Vec3, yaw: f64, stop: f64) -> Entry {
    let off = |s: &Vec3| {
        let turn = atan2(-(s[0] - me[0]), -(s[2] - me[2])) - yaw;
        atan2(sin(turn), cos(turn)).abs()
    };
    let ring = &tables().behind.ring;
    let fits = |s: &&Vec3| dist(**s, me) > 5.0 && off(s) > 1.75 && off(s) < 2.7;
    let mut list: Vec<Vec3> = ring.iter().filter(fits).copied().collect();
    if list.is_empty() {
        list = ring.clone();
        list.sort_by(|a, b| off(b).total_cmp(&off(a)));
        list.truncate(2);
    }
    let s = d.pick(&list);
    Entry { at: [s[0], s[1] + 0.9, s[2]], pilot: Pilot::circle(d.fork(), stop), key: Key::Behind }
}
