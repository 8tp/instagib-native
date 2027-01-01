//! The case battles in the lot, for everybody who is there: two cases fall between the two, rattle and burst
//! at the same moment, and what could have been in them turns around each of the two, in step, slower and
//! slower. One ring stops a moment before the other. What each has stopped on floats before its owner and
//! then over their head, and at the end all of it flies to the winner. Everything follows from the server's
//! clock and the number of the battle. With reduced effects nothing turns: each case bursts when its ring
//! would have stopped. `hub/battle-show.ts`.

mod case;
mod half;
mod ring;
mod stage;

use std::sync::OnceLock;

use ig_items::Tier;
use ig_render::plaza::{Files, Town};

use super::dust::Dust;
use super::paper::{BATTLES, MOST_BATTLES, Paper};
use super::space::{Chance, Eye, V3, light_of, long, small};
use crate::battle::Fight;
use crate::inside::Inside;
use crate::seam::{Drawn, Frame};
use crate::wire::{End, Seen, SeenDrop, SeenRound, SeenWon, Side, Won};
use stage::Stage;

/// Further away nobody sees what it is.
const FAR: f32 = 34.0;
/// Of others at the same time, and on a slow machine.
const MOST: usize = MOST_BATTLES - 1;
const LOW: usize = 1;

/// By tier: its colour as it is written, and as light.
fn tiers() -> &'static [(u32, V3); 7] {
    static ALL: OnceLock<[(u32, V3); 7]> = OnceLock::new();
    ALL.get_or_init(|| {
        let hex =
            |i: usize| ig_items::all().tiers().get(i).and_then(|t| u32::from_str_radix(t.color.get(1..)?, 16).ok());
        std::array::from_fn(|i| {
            let hex = hex(i).unwrap_or(0xff_ffff);
            (hex, light_of(hex))
        })
    })
}

fn tier_hex(tier: Tier) -> u32 {
    tiers()[tier as usize].0
}

fn tier_light(tier: Tier) -> V3 {
    tiers()[tier as usize].1
}

/// Our own: everything is known from the start, and it may be ahead of everybody else's.
struct Own {
    battle: i64,
    start: f64,
    drops: Vec<SeenRound>,
    won: SeenWon,
}

impl Own {
    fn of(f: &Fight, seen: &Seen) -> Own {
        let sides = if seen.a.id == f.with.id { [Side::They, Side::You] } else { [Side::You, Side::They] };
        let drop = |d: &crate::wire::Drop| SeenDrop {
            look: d.item.look(),
            quality: d.item.quality.clone(),
            tier: d.tier,
            value: d.value,
        };
        let round = |r: &crate::wire::Round| SeenRound { a: drop(r.of(sides[0])), b: drop(r.of(sides[1])) };
        let won = match (f.show.won, sides[0]) {
            (Won::Both, _) => SeenWon::Both,
            (Won::You, Side::You) | (Won::They, Side::They) => SeenWon::A,
            _ => SeenWon::B,
        };
        Own { battle: f.show.battle, start: f.show.start_at, drops: f.show.rounds.iter().map(round).collect(), won }
    }
}

/// What a stage hears itself making: what, how much later than it should be (in milliseconds), and how.
type Said = (&'static str, f64, f32);
/// Later than this a sound says nothing any more.
const HEARD: f64 = 400.0;

/// What a stage needs of everything else, each frame.
struct Host<'a> {
    eye: &'a Eye,
    files: &'a Files,
    paper: &'a mut Paper,
    dust: &'a mut Dust,
    chance: &'a mut Chance,
    said: Vec<Said>,
    /// Of the two of it, as drawn.
    feet: [Option<V3>; 2],
    /// Seconds, and where its show is, in milliseconds.
    dt: f32,
    now: f32,
    clock: f64,
    calm: bool,
    fine: bool,
}

pub struct Shows {
    /// By their page.
    stages: [Option<Stage>; MOST_BATTLES],
    own: Option<Own>,
    dust: Dust,
    chance: Chance,
}

impl Shows {
    pub fn new(files: &Files, fine: bool) -> Shows {
        Shows {
            stages: std::array::from_fn(|_| None),
            own: None,
            dust: Dust::new(files, fine),
            chance: Chance::default(),
        }
    }

    /// The battles that go on, and a stage for each that is near enough.
    fn open(&mut self, inside: &mut Inside, f: &Frame, eye: &Eye, files: &Files, paper: &mut Paper) {
        match inside.battle.fight.as_deref() {
            None => self.own = None,
            Some(fight) if self.own.as_ref().is_some_and(|o| o.battle == fight.show.battle) => {}
            // (It outlasts the one in the lot.)
            Some(fight) => {
                self.own = inside.battle.seen.get(&fight.show.battle).map(|seen| Own::of(fight, seen));
            }
        }
        let own = self.own.as_ref();
        let mut new = Vec::new();
        for b in inside.battle.seen.values() {
            let ours = own.is_some_and(|o| o.battle == b.id);
            if let Some(stage) = self.stages.iter_mut().flatten().find(|s| s.seen.id == b.id) {
                stage.tell(b, own.filter(|_| ours));
                continue;
            }
            let many = self.stages.iter().flatten().count() + new.len();
            let at = small(b.at.into());
            if ours || many < if f.fine { MOST } else { LOW } && eye.far(at) < FAR {
                new.push(b.clone());
            }
        }
        for b in new {
            let Some(page) = self.stages.iter().position(Option::is_none) else { return };
            let own = own.filter(|o| o.battle == b.id);
            let ground = inside.ground_of(&b);
            let stage = Stage::new(BATTLES + page as u8, b, own, ground, f.calm, files, paper);
            self.stages[page] = Some(stage);
        }
    }

    /// Once a frame, after everybody is where they are drawn.
    pub fn step(
        &mut self,
        inside: &mut Inside,
        (f, drawn): (&Frame, &Drawn),
        eye: &Eye,
        files: &Files,
        paper: &mut Paper,
        town: &mut Town,
    ) {
        if !inside.battle.seen.is_empty() || inside.battle.fight.is_some() || self.own.is_some() {
            self.open(inside, f, eye, files, paper);
        }
        for place in &mut self.stages {
            let Some(stage) = place else { continue };
            let id = stage.seen.id;
            let ours = self.own.as_ref().is_some_and(|o| o.battle == id);
            let here = ours || inside.battle.seen.contains_key(&id);
            let feet = End::BOTH.map(|end| inside.feet_of(&stage.seen.of(end).id, f, drawn).map(small));
            let mut host = Host {
                eye,
                files,
                paper,
                dust: &mut self.dust,
                chance: &mut self.chance,
                said: Vec::new(),
                feet,
                dt: f.dt as f32,
                now: f.now as f32,
                clock: if ours { inside.battle.time() } else { f.clock },
                calm: f.calm,
                fine: f.fine,
            };
            let goes = stage.step(&mut host, here, town);
            let from = (!ours).then(|| stage.seen.at.into());
            for (name, late, detail) in host.said {
                // (Who won is heard from our own page.)
                if late < HEARD && !(ours && name == "battleWon") {
                    inside.sounds(name, from, detail);
                }
            }
            if !goes {
                *place = None;
            }
        }
        self.dust.step(&mut town.small, f.dt as f32);
    }
}

/// On the ground, from one to the other.
fn apart(a: V3, b: V3) -> f32 {
    long([a[0] - b[0], 0.0, a[2] - b[2]])
}
