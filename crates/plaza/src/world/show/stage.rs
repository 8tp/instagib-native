//! One battle: what is around each of the two and between them, moment by moment.

use std::rc::Rc;

use ig_items::Quality;
use ig_render::plaza::Town;

use super::case::Case;
use super::half::{HERO, Half, RADIUS, Thing, rank};
use super::ring::{Face, focus};
use super::{Host, Own, apart, tier_hex};
use crate::battle::beats::{ARRIVES, Beat, FALL, LAND, RATTLE, SPINS, TAKES, UNLATCH, beat_at, known_at};
use crate::battle::reel::{DECK, Known, deck_of};
use crate::battle::stand::{CASE_OFF, Ground, case_off};
use crate::wire::{End, Seen, SeenRound, SeenWon};
use crate::words::number;
use crate::world::fly::{CREAM, Flyer, GOLDEN, lay, word};
use crate::world::paper::{LONG, Paper};
use crate::world::space::{V3, add, light_of, long, small, smooth};
use crate::world::star::{Light, Star};

/// Sparks of somebody else's.
const LESS: f32 = 0.6;
/// The ring around somebody. Seen from where we are, the card at its mark is right over their head: so far
/// over the feet that is at their own distance, and it is never lower or higher than this.
const OVER: f32 = 2.17;
const LOWEST: f32 = 1.7;
const HIGHEST: f32 = 2.25;
/// Of the way to the middle.
const ROOM: f32 = 0.72;
/// Milliseconds before a round is known, with reduced effects.
const CALM: [f64; 2] = [1600.0, 1440.0];
/// Each second: how the rings turn with us when we walk around.
const TURNS: f32 = 6.0;
/// From the pieces of the case up to the mark.
const LIGHT: u32 = 0xff_f3d6;
/// Over the head: how high, how large, one row of them so wide apart and as long as this at most, and how
/// far the sum is over it.
const PILE: [f32; 5] = [2.72, 0.38, 0.42, 2.3, 0.42];
/// Its own sound.
const ANOMALOUS: f32 = 7.0;
/// Milliseconds: somebody who comes in the middle sees it as it stands by now.
const LATE: f64 = 300.0;
/// Seconds until it has gone.
const GOES: f32 = 0.45;

pub struct Stage {
    pub seen: Seen,
    /// Ours: its drops, who won, and when it began.
    own: Option<(Vec<SeenRound>, SeenWon, f64)>,
    page: u8,
    /// Of case.
    kind: u8,
    halves: [Half; 2],
    /// Behind the winner's things, and under the winner.
    glory: Star,
    shine: Light,
    rubble: Vec<Case>,
    /// From one to the other, and the middle on the floor.
    axis: V3,
    mid: V3,
    deck: Rc<[Face]>,
    reels: Known,
    yaw: Option<f32>,
    /// The round whose cases have come, and where it was then, in milliseconds.
    cased: Option<u32>,
    last: f64,
    /// Rounds that were known in the last picture.
    known: u32,
    taken: bool,
    arrived: bool,
    /// 1: here, 0: away.
    gone: f32,
}

fn cell_of(n: u32, s: usize) -> usize {
    DECK + n as usize * 2 + s
}

impl Stage {
    pub fn new(
        page: u8,
        seen: Seen,
        own: Option<&Own>,
        ground: Option<Ground>,
        calm: bool,
        files: &ig_render::plaza::Files,
        paper: &mut Paper,
    ) -> Stage {
        let axis = match ground {
            Some(g) => {
                let way = add(small(g.b), small(g.a), -1.0);
                let far = long([way[0], 0.0, way[2]]).max(1e-3);
                [way[0] / far, 0.0, way[2] / far]
            }
            None => [-seen.yaw.sin() as f32, 0.0, -seen.yaw.cos() as f32],
        };
        let kind = files.kinds().iter().position(|k| k.id == seen.case_id).unwrap_or(0);
        // All of it is painted before it is wanted: what is on the cards, and our own things.
        let deck = if calm { Vec::new() } else { deck_of(seen.id, &seen.case_id) };
        let face = |(cell, item): (usize, &&'static ig_items::Item)| {
            lay(paper, (page, cell), &item.id, "Name");
            Face { id: item.id.as_str().into(), tier: item.tier, cell }
        };
        let deck = deck.iter().enumerate().map(face).collect();
        for (n, round) in own.iter().flat_map(|o| o.drops.iter().enumerate()) {
            for (s, end) in End::BOTH.into_iter().enumerate() {
                lay(paper, (page, cell_of(n as u32, s)), &round.of(end).look.id, &seen.of(end).name);
            }
        }
        let half = || Half::new(&files.kinds()[kind]);
        Stage {
            own: own.map(|o| (o.drops.clone(), o.won, o.start)),
            mid: ground.map_or(small(seen.at.into()), |g| small(g.mid)),
            page,
            kind: kind as u8,
            halves: [half(), half()],
            glory: Star::default(),
            shine: Light::default(),
            rubble: Vec::new(),
            axis,
            deck,
            reels: Known::default(),
            yaw: None,
            cased: None,
            last: 0.0,
            known: 0,
            taken: false,
            arrived: false,
            gone: 1.0,
            seen,
        }
    }

    /// What is known of it by now.
    pub fn tell(&mut self, seen: &Seen, own: Option<&Own>) {
        if self.seen != *seen {
            self.seen.clone_from(seen);
        }
        if self.own.is_some() != own.is_some() {
            self.own = own.map(|o| (o.drops.clone(), o.won, o.start));
        }
    }

    fn won(&self) -> Option<End> {
        match self.own.as_ref().map_or(self.seen.won, |o| Some(o.1))? {
            SeenWon::A => Some(End::A),
            SeenWon::B => Some(End::B),
            SeenWon::Both => None,
        }
    }

    fn told(&self) -> &[SeenRound] {
        self.own.as_ref().map_or(&self.seen.drops, |o| &o.0)
    }

    /// `here`: it still goes on. False: this stage can be thrown away.
    pub fn step(&mut self, host: &mut Host, here: bool, town: &mut Town) -> bool {
        self.gone = if here { 1.0 } else { (self.gone - host.dt / GOES).max(0.0) };
        if self.gone == 0.0 {
            return false;
        }
        if !here {
            self.glory.hide();
            self.shine.hide();
            self.halves.iter_mut().for_each(Half::hide);
        }
        let (start, rounds, now) =
            (self.own.as_ref().map_or(self.seen.start_at, |o| o.2), self.seen.rounds, host.clock);
        let since = |n: u32| now - known_at(start, n);
        let beat = beat_at(start, rounds, now);
        let falls = beat.fell.checked_sub(1);
        self.places(host);
        if let Some(n) = falls {
            self.cases(host, n, since(n));
        }
        for s in 0..2 {
            self.expect(host, s, &beat);
            if let Some(n) = falls.filter(|_| here) {
                self.turn(host, s, n, since(n));
            }
            for i in 0..self.halves[s].things.len() {
                let Thing { out, n, .. } = self.halves[s].things[i];
                if !out && since(n) >= self.reels.of(self.seen.id, n, End::BOTH[s]).out {
                    self.out(host, s, i, n == beat.round, since(n));
                }
            }
            if self.halves[s].hero.is_some_and(|n| n < beat.round || beat.called) {
                self.halves[s].lift();
            }
        }
        if beat.known > self.known {
            self.known = beat.known;
            if beat.round + 1 == self.known {
                self.compare(beat.round);
            }
        }
        self.ends(host, &beat);
        self.draw(host, town);
        true
    }

    /// Everything goes to the winner, and is there.
    fn ends(&mut self, host: &mut Host, beat: &Beat) {
        let Some(won) = self.won() else { return };
        let won = won as usize;
        if beat.takes && !self.taken {
            self.take(won);
            host.said.push(("battleWon", beat.end - TAKES, 0.0));
        }
        if beat.arrives && !self.arrived {
            self.arrived = true;
            self.glory.show(GOLDEN, 6);
            self.shine.show(GOLDEN, 6, 1.0);
            if beat.end < ARRIVES + LATE && !host.calm {
                let head = self.halves[won].feet();
                host.dust.ring(head, 12, 1.1, 1.2);
                host.dust.sparks([head[0], head[1] + 1.7, head[2]], head[1], GOLDEN, 6, self.more());
            }
        }
    }

    fn more(&self) -> f32 {
        if self.own.is_some() { 1.0 } else { LESS }
    }

    /// The lock is on the side we look from when the first case comes.
    fn locks(&mut self, eye: V3) -> f32 {
        *self.yaw.get_or_insert_with(|| {
            // Across from one to the other.
            let side = [-self.axis[2], 0.0, self.axis[0]];
            let d = add(eye, self.mid, -1.0);
            let k = if d[0] * side[0] + d[2] * side[2] < 0.0 { -1.0 } else { 1.0 };
            (side[0] * k).atan2(side[2] * k)
        })
    }

    /// Where the heads, the cases and the rings are now.
    fn places(&mut self, host: &Host) {
        let mut half = 9.0f32;
        for (s, h) in self.halves.iter_mut().enumerate() {
            let feet = host.feet[s].map(|p| (p, apart(p, self.mid))).filter(|(_, by)| *by < 4.0);
            if let Some((feet, by)) = feet {
                h.head = Some(feet);
                half = half.min(by);
            } else if h.head.is_none() {
                h.head = Some(add(self.mid, self.axis, if s == 0 { -1.8 } else { 1.8 }));
            }
        }
        let off = case_off(f64::from(half)) as f32;
        self.halves[0].spot = add(self.mid, self.axis, -off);
        self.halves[1].spot = add(self.mid, self.axis, off);
        let eye = host.eye.at;
        for h in &mut self.halves {
            // The mark is always before us: whoever watches sees what is at it.
            let (head, reel) = (h.head.unwrap_or_default(), &mut h.reel);
            let yaw = (eye[0] - head[0]).atan2(eye[2] - head[2]);
            let turn = yaw - reel.yaw;
            let turn = turn - (turn / std::f32::consts::TAU).round() * std::f32::consts::TAU;
            reel.yaw += turn * if h.spins.is_none() { 1.0 } else { 1.0 - (-TURNS * host.dt).exp() };
            reel.radius = (half * ROOM).clamp(0.8, RADIUS);
            let far = (reel.radius + 1.0).max(apart(eye, head));
            let y = eye[1] + (head[1] + OVER - eye[1]) * (far - reel.radius) / far;
            reel.at = [head[0], y.clamp(head[1] + LOWEST, head[1] + HIGHEST), head[2]];
        }
    }

    /// The cases of round `n`, `t` after it is known (less than 0: before).
    fn cases(&mut self, host: &mut Host, n: u32, t: f64) {
        if self.cased != Some(n) && t < 0.0 {
            self.cased = Some(n);
            let fresh = t < -FALL + LATE;
            self.last = if fresh { -FALL } else { t };
            let yaw = self.locks(host.eye.at);
            for h in &mut self.halves {
                let size = (apart(h.spot, self.mid) / CASE_OFF as f32).min(1.0);
                let mut case = Case::new(self.kind, h.spot, yaw, size);
                if fresh {
                    let sec = ((FALL - LAND) / 1000.0) as f32;
                    case.falls(10.0 * sec * sec);
                }
                h.case = Some(case);
            }
        }
        // That moment is now.
        let last = self.last;
        let past = |ms: f64| last < -ms && t >= -ms;
        let cases = self.halves.iter_mut().filter_map(|h| h.case.as_mut());
        if past(LAND) {
            host.said.push(("crateDrop", t + LAND, 0.0));
        }
        // Nothing turns: then they stand a while, and rattle just before the first one bursts.
        let [rattle, unlatch] = if host.calm { CALM } else { [RATTLE, UNLATCH] };
        for case in cases {
            if past(rattle) {
                case.rattle(1.4, host.chance);
            }
            if past(unlatch) {
                case.unlatch(host.calm);
            }
        }
        if past(rattle) {
            host.said.push(("crateRattle", t + rattle, 0.0));
        }
        if past(SPINS) && !host.calm {
            host.said.push(("crateShot", t + SPINS, 0.0));
        }
        if past(180.0) {
            self.rubble.iter_mut().for_each(Case::clear);
        }
        self.last = self.last.max(t);
    }

    fn burst(&mut self, host: &mut Host, s: usize) {
        let h = &mut self.halves[s];
        let Some(mut case) = h.case.take() else { return };
        h.from = case.centre(host.files);
        case.burst([0.0, 0.25, 0.0], 0.9, host.calm, host.files, host.chance);
        self.rubble.push(case);
        if !host.calm {
            host.dust.ring(h.spot, 7, 0.6, 0.8);
        }
    }

    /// The things of the rounds that are told, before their ring needs them: their picture goes onto a card
    /// first.
    fn expect(&mut self, host: &mut Host, s: usize, beat: &Beat) {
        let end = End::BOTH[s];
        let first = self.halves[s].things.last().map_or(0, |t| t.n + 1);
        let most = (self.told().len() as u32).min(beat.fell.max(beat.known));
        if self.taken {
            return;
        }
        for n in first..most {
            let drop = self.told()[n as usize].of(end).clone();
            let fly = Flyer::new(host.paper, (self.page, cell_of(n, s)), &drop.look.id, &self.seen.of(end).name);
            let h = &mut self.halves[s];
            if h.spins == Some(n) {
                h.reel.tell(Face { id: drop.look.id.as_str().into(), tier: drop.tier, cell: fly.cell() });
            }
            h.things.push(Thing { fly, drop, n, out: false, over: false });
        }
    }

    /// The ring of round `n`, `t` after that is known.
    fn turn(&mut self, host: &mut Host, s: usize, n: u32, t: f64) {
        let reels = self.reels.of(self.seen.id, n, End::BOTH[s]);
        let (from, land, slow, stop, out) = (reels.from, reels.spin.land, reels.spin.slow, reels.spin.stop, reels.out);
        let sec = (t + SPINS) / 1000.0;
        if self.halves[s].spins != Some(n) {
            self.halves[s].reel.hide();
            // (In the web game it stays on when a ring is skipped while it turns.)
            self.halves[s].sight.show(false);
            if sec < 0.0 || t >= out || host.calm || self.deck.is_empty() {
                return;
            }
            self.burst(host, s);
            let h = &mut self.halves[s];
            (h.spins, h.stopped) = (Some(n), false);
            let won = h.things.iter().find(|x| x.n == n);
            let won = won.map(|x| Face { id: x.drop.look.id.as_str().into(), tier: x.drop.tier, cell: x.fly.cell() });
            h.reel.begin(&self.deck, from, land, won);
            h.was = self.reels.of(self.seen.id, n, End::BOTH[s]).spin.at(sec);
            h.sight.show(true);
        }
        let h = &mut self.halves[s];
        if t > out + 900.0 {
            return h.reel.hide();
        }
        let spin = &self.reels.of(self.seen.id, n, End::BOTH[s]).spin;
        if sec < stop {
            let p = spin.at(sec);
            let went = p - h.was;
            h.reel.turn((sec as f32, host.dt), p as f32, went as f32, h.from, focus((sec - slow) as f32));
            // They go in step: one is heard, until every card counts.
            let speed = if host.dt > 0.0 { went.abs() / f64::from(host.dt) } else { 0.0 };
            if p.round() != h.was.round() && (s == 0 || speed < 5.0) {
                host.said.push(("reelTick", 0.0, 1.0 - (speed / 15.0).min(1.0).powf(0.55) as f32));
            }
            h.was = p;
            return;
        }
        if !h.stopped {
            h.stopped = true;
            h.reel.blow(spin.at(stop) as f32, 0.5, host.chance);
            h.sight.show(false);
            host.said.push(("reelLand", (sec - stop) * 1000.0, 0.0));
        }
        h.reel.after(host.dt);
    }

    /// What was in it. `fresh`: somebody may be looking right now; `t`: since the round is known.
    fn out(&mut self, host: &mut Host, s: usize, i: usize, fresh: bool, t: f64) {
        let thing = &mut self.halves[s].things[i];
        (thing.out, thing.over) = (true, !fresh);
        let (n, color, rank) = (thing.n, tier_hex(thing.drop.tier), rank(&thing.drop));
        let strange = thing.drop.quality.contains(&Quality::Unusual);
        self.burst(host, s);
        if !fresh {
            return;
        }
        let late = t - self.reels.of(self.seen.id, n, End::BOTH[s]).out;
        host.said.push(("reveal", late, if strange { ANOMALOUS } else { f32::from(rank) }));
        let more = self.more();
        let h = &mut self.halves[s];
        h.lift();
        h.hero = Some(n);
        let fly = &mut h.things[i].fly;
        if h.spins == Some(n) && late < LATE {
            fly.put(h.reel.mark(), h.reel.picture(fly.wide()));
            fly.go(0.32, 0.08, 0.0);
            h.reel.release();
        } else {
            fly.put([h.spot[0], h.spot[1] + 0.5, h.spot[2]], 0.0);
            fly.go(0.4, 0.25, 0.0);
            fly.grow();
            if host.calm {
                host.said.push(("crateShot", late, 0.0));
            }
        }
        h.star.show(color, rank);
        h.light.show(color, rank, 1.0);
        if !host.calm && late < LATE {
            host.dust.sparks(h.before(host.eye.at), h.feet()[1], color, rank, more);
        }
    }

    /// Both are known: the better one of the two gives off more from now on.
    fn compare(&mut self, n: u32) {
        let Some(round) = self.told().get(n as usize) else { return };
        let two = End::BOTH.map(|end| (round.of(end).value, round.of(end).tier));
        if two[0].0 == two[1].0 {
            return;
        }
        for (s, (value, tier)) in two.into_iter().enumerate() {
            let best = value > two[1 - s].0;
            if self.halves[s].hero.is_some() {
                self.halves[s].light.show(tier_hex(tier), tier as u8, if best { 1.4 } else { 0.7 });
            }
        }
    }

    fn take(&mut self, won: usize) {
        self.taken = true;
        self.halves.iter_mut().for_each(Half::lift);
        let mut lost = std::mem::take(&mut self.halves[1 - won].things);
        for (i, t) in lost.iter_mut().enumerate() {
            t.fly.go(((ARRIVES - TAKES) / 1000.0) as f32, 0.9, i as f32 * 0.13);
        }
        self.halves[won].things.append(&mut lost);
    }

    fn draw(&mut self, host: &mut Host, town: &mut Town) {
        let (eye, dt, scale) = (host.eye, host.dt, smooth(self.gone));
        let [pile, small, wide, all, _] = PILE;
        for h in &mut self.halves {
            if let Some(case) = &mut h.case {
                if case.step(dt) && !host.calm {
                    host.dust.ring(h.spot, 9, 0.9, 1.0);
                }
                case.draw(&mut town.crates, host.files);
            }
            h.reel.draw(&mut town.cards, host.paper, self.page);
            h.sight.step(&mut town.flats, eye, (h.from, h.reel.mark()), h.reel.size(), light_of(LIGHT), dt);
            let mut before = h.before(eye.at);
            let (head, floats) = (h.feet(), if host.calm { 0.0 } else { (host.now / 0.42).sin() * 0.03 });
            let many = h.things.iter().filter(|t| t.over).count() as f32;
            let (mut i, mut hero) = (0.0, None);
            for t in h.things.iter_mut().filter(|t| t.out) {
                if t.over {
                    let along = (i - (many - 1.0) / 2.0) * wide.min(all / many);
                    i += 1.0;
                    t.fly.step(dt, add([head[0], head[1] + pile, head[2]], eye.right, along), small);
                } else {
                    t.fly.step(dt, [before[0], before[1] + floats, before[2]], HERO[1]);
                }
                if h.hero == Some(t.n) {
                    hero = Some(t.fly.at);
                }
                // Our own: no piece of a case is before it.
                t.fly.draw(&mut town.flats, host.paper, eye, scale, self.own.is_some());
            }
            before = hero.unwrap_or(before);
            h.star.step(&mut town.flats, eye, before, dt);
            h.light.step(&mut town.flats, eye, head, HERO[0], (dt, host.fine));
        }
        let best = self.halves[if self.won() == Some(End::B) { 1 } else { 0 }].feet();
        self.glory.step(&mut town.flats, eye, [best[0], best[1] + pile + 0.1, best[2]], dt);
        self.shine.step(&mut town.flats, eye, best, pile, (dt, host.fine));
        for case in &mut self.rubble {
            case.step(dt);
            case.draw(&mut town.crates, host.files);
        }
        self.rubble.retain(|c| !c.gone());
        self.sums(host, scale, town);
    }

    /// The sum over their things. (The two themselves have it on the screen, larger.)
    fn sums(&mut self, host: &mut Host, scale: f32, town: &mut Town) {
        let all = self.known == self.seen.rounds;
        for h in &mut self.halves {
            let sum = h.things.iter().filter(|t| t.over || t.out && all).map(|t| t.drop.value).sum();
            if h.sum != Some(sum) {
                (h.sum, h.said) = (Some(sum), number(sum));
                h.bump.x = 1.5;
            }
            let high = 0.42 * h.bump.step(host.dt) * scale;
            if self.own.is_none() && sum > 0 {
                let head = h.feet();
                let at = [head[0], head[1] + PILE[0] + PILE[4], head[2]];
                word(&mut town.flats, host.paper, host.eye, (&h.said, CREAM), at, high * LONG, (8, false));
            }
        }
    }
}

/// So many of a battle fit on a page: every card, and two things of each round.
#[cfg(test)]
#[test]
fn a_battle_fits_on_its_page() {
    let most = crate::tables::tables().battle.rounds.iter().copied().max().unwrap();
    assert!(cell_of(most, 0) <= crate::world::paper::THINGS_ACROSS.pow(2));
}
