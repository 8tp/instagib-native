//! The Double Feature: three film reels, the curtain, two posters, a show of free rolls, The End.
//! What every roll brings was drawn before the first one turns.

use super::curtain::Curtain;
use super::desk::{FLY, HIT, NOTE, TOTAL};
use super::layout::mid;
use super::monster::{self, Monster};
use super::plan::{Plan, Roll, Totals};
use super::posters::{self, Posters};
use super::title::{Kind, spark};
use super::western::{self, Western};
use super::{INK, LateShow, Lights, Pace, Print, RED};
use crate::book::tables;
use crate::pen::NIGHT;
use crate::roll::{Cell, cells};
use crate::scene::Base;
use crate::spring::{Spring, clamp01, lerp, soon};
use crate::wire::Film;

/// 'Pick' is the only one that waits, and only a press on a poster ends it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Off,
    Opening,
    Pick,
    Starting,
    Rolling,
    Ending,
}

const PACE: Pace = Pace { first: 0.4, gap: 0.115, wait: 0.95 };
/// What one roll brought, before it is with the rest.
pub struct Note {
    pub base: i64,
    pub coins: i64,
    pub times: i64,
    pub t: f32,
    /// When it flies.
    pub go: f32,
    pub hit: bool,
    pub s: Spring,
}

pub enum Stage {
    Western(Western),
    Monster(Monster),
}

pub struct Feature {
    pub phase: Phase,
    pub curtain: Curtain,
    pub posters: Posters,
    pub stage: Option<Stage>,
    plan: Option<Plan>,
    picked: Option<Film>,
    picked_at: f32,
    i: usize,
    /// Left, as shown.
    pub rolls: u32,
    pub rolls_s: Spring,
    pub reel_turn: Spring,
    pub total: i64,
    /// From, to, since.
    tally: Option<(i64, i64, f32)>,
    pub total_s: Spring,
    /// 0: under the desk.
    pub desk: Spring,
    pub note: Option<Note>,
    /// Rolls that are added, and since when.
    pub plus: Option<(u32, f32)>,
    cars: [f32; 5],
}

impl Default for Feature {
    fn default() -> Feature {
        Feature {
            phase: Phase::Off,
            curtain: Curtain::default(),
            posters: Posters::default(),
            stage: None,
            plan: None,
            picked: None,
            picked_at: 0.0,
            i: 0,
            rolls: 0,
            rolls_s: Spring::new(0.0, 5.0, 0.36),
            reel_turn: Spring::new(0.0, 1.6, 0.8),
            total: 0,
            tally: None,
            total_s: Spring::new(0.0, 5.0, 0.36),
            desk: Spring::new(0.0, 3.4, 0.6),
            note: None,
            plus: None,
            cars: [0.0; 5],
        }
    }
}

/// How long the coins stand there before they fly: longer when it is a lot.
fn go_at(roll: &Roll, bet: i64) -> f32 {
    let stands = if roll.times > 1 { HIT + 0.1 } else { 0.3 };
    stands + (roll.coins as f32 / bet.max(1) as f32 * 0.05).min(0.36)
}

impl LateShow {
    /// The film and what it moves, one beside the other.
    fn stage(&mut self, f: impl FnOnce(&mut Stage, &mut Base<LateShow>)) {
        if let Some(stage) = &mut self.feature.stage {
            f(stage, &mut self.base);
        }
    }

    fn roll_now(&self) -> Option<&Roll> {
        let f = &self.feature;
        f.plan.as_ref()?.list.get(f.i)
    }

    fn totals(&self) -> Option<Totals> {
        self.feature.plan.as_ref().map(|p| p.is.clone())
    }

    /// The film reels light up one after the other, the curtain closes, the cars turn their lamps on.
    pub(super) fn open(&mut self, film: Vec<Cell>, rolls: u32) {
        self.feature.phase = Phase::Opening;
        self.feature.rolls = rolls;
        self.pops.light(&[], 0.0);
        self.dim_to = 0.7;
        let at = 0.12 + film.len() as f32 * 0.34;
        for (i, c) in film.into_iter().enumerate() {
            self.base.later(0.12 + i as f32 * 0.34, move |m| {
                m.pops.pop(c, 1.35, 1.0);
                spark(&mut m.base, mid(c), 18.0);
                m.base.shove(0.0, 46.0 + i as f32 * 16.0);
                m.base.cue_at("reel", i as f32);
                m.cars[c.0].head.kick(-300.0);
            });
        }
        let base = &mut self.base;
        base.later(at, move |m| {
            m.say([("DOUBLE FEATURE".into(), INK), (format!("{rolls} ROLLS"), RED)]);
            m.lit(Lights::Win);
            m.base.cue("double-feature");
        });
        base.later(at + 0.75, |m| {
            m.feature.curtain.draws(1.0, 0.95);
            m.gloom(0.6, NIGHT);
            m.base.cue("curtain");
        });
        base.later(at + 1.7, |m| {
            m.pops.light(&[], 0.0);
            m.dim_to = 0.0;
            m.lit(Lights::Out);
        });
        for i in 0..5 {
            base.later(at + 1.45 + i as f32 * 0.09, move |m| {
                m.lamp(i, 1.0, 0.55);
                m.cars[i].head.kick(-70.0);
                m.base.cue_at("lamp", i as f32);
            });
        }
        let ask = at + 2.1;
        base.later(ask, |m| {
            m.say([("PICK TONIGHT\u{2019}S FILM".into(), INK)]);
            m.lit(Lights::Idle);
        });
        for (i, f) in Film::ALL.into_iter().enumerate() {
            base.later(ask + 0.1 + i as f32 * 0.16, move |m| {
                m.feature.posters.drop(f);
                m.base.cue_at("poster", i as f32);
                m.base.later(0.24, move |m| {
                    m.base.shove(0.0, 26.0);
                    posters::dust(&mut m.base.bits, posters::x_of(f));
                });
            });
        }
        base.later(ask + 0.6, |m| {
            m.base.rush = 1;
            m.feature.phase = Phase::Pick;
        });
    }

    /// One lamp of the lot: on the curtain, and into the sky.
    fn lamp(&mut self, i: usize, on: f32, beam: f32) {
        self.feature.cars[i] = on;
        self.cars[i].beam_to = beam;
    }

    pub fn look(&mut self, f: Option<Film>) {
        if self.feature.phase == Phase::Pick && self.feature.posters.look(f) {
            self.base.cue("look");
        }
    }

    /// Pressed. The server draws the show; `start` brings it.
    pub fn pick(&mut self, f: Film) -> bool {
        if self.feature.phase != Phase::Pick {
            return false;
        }
        let base = &mut self.base;
        let show = &mut self.feature;
        (show.picked, show.picked_at, show.phase) = (Some(f), base.t, Phase::Starting);
        show.posters.take(f);
        base.cue("pick");
        base.shove(0.0, 60.0);
        base.punch(12.0);
        base.later(0.16, |m| m.feature.posters.center());
        base.later(0.2, |m| m.say([]));
        let print = if f == Film::Western { Print::Western } else { Print::Monster };
        base.later(1.2, move |m| m.print = print);
        show.stage = Some(match f {
            Film::Western => Stage::Western(Western::default()),
            Film::Monster => Stage::Monster(Monster::new(base)),
        });
        true
    }

    pub fn start(&mut self, plan: Plan) {
        // Nobody picked, and the server did.
        if self.feature.phase == Phase::Pick || Some(plan.is.film) != self.feature.picked {
            self.feature.phase = Phase::Pick;
            self.pick(plan.is.film);
        }
        let show = &mut self.feature;
        (show.i, show.rolls, show.total, show.tally) = (0, plan.is.rolls, plan.is.first, None);
        show.plan = Some(plan);
        // The poster hangs in the light for a moment.
        let wait = (0.85 - (self.base.t - show.picked_at)).max(0.0);
        self.base.later(wait, LateShow::film_begins);
    }

    fn film_begins(&mut self) {
        let rolls = self.feature.rolls;
        self.stage(|stage, base| match stage {
            Stage::Western(w) => w.enter(base),
            Stage::Monster(m) => m.enter(base),
        });
        self.left(rolls, rolls);
        let western = matches!(self.feature.stage, Some(Stage::Western(_)));
        self.sign(false);
        let (shade, color) = if western { western::SHADE } else { monster::SHADE };
        self.to = (1.0, shade);
        let base = &mut self.base;
        base.shade_color = color;
        base.cue(if western { "film-western" } else { "film-monster" });
        base.later(0.25, |m| {
            m.feature.posters.away();
            m.base.cue("rope");
        });
        base.later(0.55, |m| {
            m.feature.curtain.draws(0.0, 0.9);
            m.base.cue("curtain");
            m.feature.desk.to = 1.0;
        });
        for i in 0..5 {
            base.later(0.8 + i as f32 * 0.05, move |m| m.lamp(i, 0.0, 0.0));
        }
        base.later(1.7, |m| {
            m.base.rush = 1;
            m.feature.phase = Phase::Rolling;
            m.next_roll();
        });
    }

    /// So many rolls are left: the sun goes down with them.
    fn left(&mut self, n: u32, of: u32) {
        if let Some(Stage::Western(w)) = &mut self.feature.stage {
            w.left(n, of);
        }
    }

    fn next_roll(&mut self) {
        let Some(roll) = self.roll_now().cloned() else { return self.show_ends() };
        let show = &mut self.feature;
        show.rolls = show.rolls.saturating_sub(1);
        show.rolls_s.kick(9.0);
        show.reel_turn.to += 1.0;
        let rolls = show.rolls;
        let of = show.plan.as_ref().map_or(0, |p| p.is.rolls).max(rolls);
        self.left(rolls, of);
        self.pops.light(&[], 0.0);
        self.dim_to = 0.0;
        self.spin_to(roll, PACE, LateShow::show_landed);
    }

    fn show_landed(&mut self) {
        let (Some(roll), Some(is)) = (self.roll_now().cloned(), self.totals()) else { return };
        let mut at = 0.05;
        let fresh: Vec<Cell> = roll.stay.iter().copied().filter(|c| !self.stands(*c)).collect();
        if !fresh.is_empty() {
            at = 0.3 + fresh.len() as f32 * 0.15;
        }
        for (j, c) in fresh.into_iter().enumerate() {
            self.base.later(0.26 + j as f32 * 0.15, move |m| {
                m.nail(c);
                if let Some(Stage::Western(w)) = &mut m.feature.stage {
                    w.nailed();
                }
            });
        }
        if roll.coins > 0 {
            self.base.later(at, LateShow::show_wins);
            at += go_at(&roll, is.bet) + 0.3;
            let most = tables().times_most;
            let next = most.min(roll.times + 1);
            let last = self.feature.plan.as_ref().is_none_or(|p| self.feature.i + 1 >= p.list.len());
            if matches!(self.feature.stage, Some(Stage::Monster(_))) && !last {
                self.base.later(at - 0.3, move |m| {
                    m.stage(|stage, base| {
                        if let Stage::Monster(one) = stage {
                            one.step_to(base, next);
                        }
                    });
                });
                at += if next == roll.times {
                    0.15
                } else if next == most {
                    1.0
                } else {
                    0.24
                };
            }
        } else {
            at += 0.2;
        }
        if roll.more > 0 {
            self.base.later(at, LateShow::more_rolls);
            at += 1.75;
        }
        self.base.later(at, |m| {
            m.base.rush = 1;
            m.feature.i += 1;
            m.next_roll();
        });
    }

    fn show_wins(&mut self) {
        let (Some(roll), Some(is)) = (self.roll_now().cloned(), self.totals()) else { return };
        let strong = roll.coins >= is.bet;
        self.dim_to = 0.62;
        self.spread(cells(&roll.stop.lines), if strong { 12.0 } else { 5.0 }, 0.02, -190.0);
        match &mut self.feature.stage {
            Some(Stage::Western(w)) => w.won(),
            Some(Stage::Monster(m)) => m.won(),
            None => {}
        }
        let times = roll.times.max(1);
        let (go, s) = (go_at(&roll, is.bet), Spring::on(0.0, 1.0, 4.6, 0.42));
        self.feature.note =
            Some(Note { base: roll.coins / times, coins: roll.coins, times, t: 0.0, go, hit: times == 1, s });
        let share = (roll.coins as f32 / is.bet as f32 / 20.0).min(1.0);
        self.base.cue_at(if strong { "show-win" } else { "show-small" }, share);
    }

    /// Film reels in a show: more rolls.
    fn more_rolls(&mut self) {
        let Some(roll) = self.roll_now().cloned() else { return };
        self.dim_to = 0.7;
        self.pops.light(&[], 0.0);
        for (i, c) in roll.film.into_iter().enumerate() {
            self.base.later(i as f32 * 0.17, move |m| {
                m.pops.pop(c, 1.3, 1.0);
                spark(&mut m.base, mid(c), 14.0);
                m.base.shove(0.0, 50.0);
                m.base.cue_at("reel", i as f32);
            });
        }
        let more = roll.more;
        self.base.later(0.55, move |m| {
            m.feature.plus = Some((more, 0.0));
            m.stage(|stage, base| match stage {
                Stage::Western(w) => w.more(),
                Stage::Monster(one) => one.more(base),
            });
            m.base.cue("more");
            m.base.punch(10.0);
        });
        for j in 0..more {
            self.base.later(1.3 + j as f32 * 0.07, move |m| {
                let show = &mut m.feature;
                show.rolls += 1;
                show.rolls_s.kick(7.0);
                show.reel_turn.to -= 1.0;
                m.base.cue_at("tick", j as f32 / more as f32);
                let rolls = show.rolls;
                let of = show.plan.as_ref().map_or(0, |p| p.is.rolls).max(rolls);
                m.left(rolls, of);
            });
        }
    }

    fn show_ends(&mut self) {
        let Some(is) = self.totals() else { return };
        self.pops.light(&[], 0.0);
        self.dim_to = 0.0;
        self.stage(|stage, base| match stage {
            Stage::Western(w) => w.end(base),
            Stage::Monster(m) => m.end(base),
        });
        self.base.later(0.95, move |m| {
            m.base.rush = 1;
            m.feature.phase = Phase::Ending;
            m.feature.desk.to = 0.0;
            let loud = is.won > is.bet;
            m.title_up(if is.sold_out { Kind::SoldOut } else { Kind::End }, is.won, None, loud);
            for i in (0..5).filter(|_| loud) {
                m.base.later(0.9 + i as f32 * 0.07, move |m| {
                    m.lamp(i, 1.0, 1.0);
                    m.base.cue_at("honk", i as f32);
                });
            }
        });
    }

    /// Counted: The End stays for a while, or until somebody presses.
    pub(super) fn ended(&mut self) {
        let Some(is) = self.totals() else { return };
        self.base.paid += is.won - is.first;
        self.base.rush = 1;
        self.base.later(3.2, LateShow::close_show);
    }

    fn close_show(&mut self) {
        if self.feature.phase != Phase::Ending {
            return;
        }
        let Some(plan) = self.feature.plan.take() else { return };
        self.feature.cars = [0.0; 5];
        self.title.leave();
        self.evening();
        (self.feature.stage, self.feature.phase) = (None, Phase::Off);
        match plan.is.jackpot {
            Some(coins) => self.base.later(0.9, move |m| m.jackpot(coins)),
            None => self.base.done = true,
        }
    }

    /// A press anywhere: this step goes by faster. Never over the pick, never two at once.
    pub fn hurry(&mut self) {
        match self.feature.phase {
            Phase::Off | Phase::Pick => {}
            Phase::Ending if self.title.counted() => self.close_show(),
            _ => self.base.rush = 5,
        }
    }

    pub(super) fn step_feature(&mut self, dt: f32) {
        let (show, base) = (&mut self.feature, &mut self.base);
        show.curtain.step(dt);
        show.posters.step(dt);
        match &mut show.stage {
            Some(Stage::Western(w)) => w.step(base, dt),
            Some(Stage::Monster(m)) => m.step(base, dt),
            None => {}
        }
        for (lamp, on) in show.curtain.lamps.iter_mut().zip(show.cars) {
            *lamp = lerp(*lamp, on, soon(9.0, dt));
        }
        for s in [&mut show.rolls_s, &mut show.reel_turn, &mut show.total_s, &mut show.desk] {
            s.step(dt);
        }
        if let Some((from, to, t)) = &mut show.tally {
            *t += dt;
            let k = clamp01(*t / 0.3);
            show.total = *from + ((*to - *from) as f64 * f64::from(k)).round() as i64;
            if k >= 1.0 {
                show.tally = None;
            }
        }
        if let Some(note) = &mut show.note {
            note.t += dt;
            note.s.step(dt);
            if !note.hit && note.t >= HIT {
                note.hit = true;
                note.s.kick(11.0);
                base.cue_at("times", note.times as f32);
                base.shove(-20.0, 70.0);
                spark(base, NOTE, 16.0);
            }
            if note.t >= note.go + FLY {
                let before = show.tally.map_or(show.total, |t| t.1);
                let most = show.plan.as_ref().map_or(0, |p| p.is.won);
                show.tally = Some((show.total, most.min(before + note.coins), 0.0));
                show.total_s.kick(12.0);
                base.cue("bank");
                spark(base, TOTAL, 8.0);
                show.note = None;
            }
        }
        if let Some((_, t)) = &mut show.plus {
            *t += dt;
            if *t > 1.3 {
                show.plus = None;
            }
        }
    }
}
