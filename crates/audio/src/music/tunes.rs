//! The tunes for winning and losing: `src/music/tunes.ts`. One of each is read during a match, by
//! chance, never the one that was heard last. They are short, so they are decoded whole: they have to
//! start at the moment the winner stands there.

use super::player::Now;
use super::rotation::Dice;
use super::songs::Tune;
use super::{Mode, Place};
use crate::speaker::Tag;

/// What a tune plays on.
pub(crate) trait Bell {
    /// How long it is, once it is here. The first time it is asked for it is sent for.
    fn get(&mut self, id: &str) -> Option<f32>;
    /// Nobody needs it any more.
    fn forget(&mut self, id: &str);
    fn start(&mut self, id: &str, from: f32, gain: f32) -> Option<Tag>;
    fn level(&mut self, tag: Tag, share: f32, tau: f32);
}

/// Which kind a result gets. `Bright`: second or third when everybody is for himself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Win,
    Bright,
    Lose,
}

/// A match's end, as we stand there.
#[derive(Clone, Copy, Debug)]
pub struct Result {
    pub won: bool,
    /// 1: first, 0: on no board.
    pub place: usize,
    /// How many there are on the last board.
    pub people: usize,
    /// It was teams.
    pub sides: bool,
    /// How long we were in it.
    pub seconds: f32,
}

const LONG_ENOUGH: f32 = 45.0;

/// None: the short sting says it, for we had just come, or everybody left.
pub fn tune_for(Result { won, place, people, sides, seconds }: Result) -> Option<Verdict> {
    match () {
        _ if seconds < LONG_ENOUGH || people < 2 => None,
        _ if won => Some(Verdict::Win),
        _ if !sides && people > 2 && (1..=3).contains(&place) => Some(Verdict::Bright),
        _ => Some(Verdict::Lose),
    }
}

/// As loud as the stings they stand in for: a win, a loss.
const GAIN: [f32; 2] = [0.7, 0.5];
const KINDS: [&str; 2] = ["win", "lose"];

pub(crate) struct Tunes {
    all: Vec<Tune>,
    next: [Option<usize>; 2],
    /// The ids of those heard last.
    pub last: Vec<String>,
    /// The one that rings, when it is over, and its level.
    on: Option<(Tag, f64, f32)>,
    place: Option<Place>,
    dice: Dice,
}

fn may(now: &Now) -> bool {
    now.mode == Mode::All && now.volume > 0.0 && now.tunes > 0.0
}

impl Tunes {
    pub fn new(all: Vec<Tune>, last: &[String], dice: Dice) -> Tunes {
        let last = last.iter().filter(|id| all.iter().any(|t| t.id == **id)).cloned().collect();
        Tunes { all, next: [None; 2], last, on: None, place: None, dice }
    }

    /// Is one ringing? The next song waits for it.
    pub fn busy(&self, time: f64) -> bool {
        self.on.is_some_and(|(_, ends, _)| time < ends)
    }

    /// One of each, for the end of this match.
    pub fn fetch(&mut self, bell: &mut impl Bell, now: &Now) {
        if !may(now) {
            return;
        }
        for (kind, next) in KINDS.iter().zip(&mut self.next) {
            if next.is_none() {
                let some = self.all.iter().enumerate().filter(|(_, t)| t.place == *kind && !self.last.contains(&t.id));
                let some: Vec<usize> = some.map(|(i, _)| i).collect();
                *next = some.get((self.dice.roll() * some.len() as f64) as usize).copied();
            }
            if let Some(i) = next {
                bell.get(&self.all[*i].id);
            }
        }
    }

    /// False: there is none to be had.
    pub fn play(&mut self, bell: &mut impl Bell, verdict: Verdict, now: &Now, time: f64) -> bool {
        let kind = usize::from(verdict == Verdict::Lose);
        let Some(tune) = self.next[kind].filter(|_| may(now)).map(|i| self.all[i].clone()) else { return false };
        let Some(long) = bell.get(&tune.id) else { return false };
        self.next[kind] = None;
        self.last.retain(|id| self.all.iter().any(|t| t.id == *id && t.place != KINDS[kind]));
        self.last.push(tune.id.clone());
        if let Some((old, ..)) = self.on.take() {
            bell.level(old, 0.0, 0.0125);
        }
        let from = if verdict == Verdict::Bright { tune.turn.unwrap_or(0.0) } else { 0.0 };
        if let Some(tag) = bell.start(&tune.id, from, GAIN[kind]) {
            let level = now.quiet;
            bell.level(tag, level, 0.0);
            self.on = Some((tag, time + f64::from(long - from), level));
            self.place = now.place;
        }
        bell.forget(&tune.id);
        true
    }

    /// Something changed: how loud it may be, or where we are. It stays behind with its match.
    pub fn level(&mut self, bell: &mut impl Bell, now: &Now) {
        let moved = now.place != self.place && !matches!(now.place, Some(Place::End | Place::After));
        self.place = now.place;
        let Some((tag, _, level)) = &mut self.on else { return };
        if moved || !may(now) {
            bell.level(*tag, 0.0, 0.15);
            self.on = None;
        } else if now.quiet != *level {
            bell.level(*tag, now.quiet, if now.quiet < *level { 0.06 } else { 0.35 });
            *level = now.quiet;
        }
    }
}
