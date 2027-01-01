//! Popcorn and Overcharge: three reels, and what every machine with three reels does. They run, they
//! stop one after the other, what pays is lifted and counted. The result is known before anything
//! turns.

mod board;
mod card;
pub mod layout;
mod overcharge;
mod popcorn;
mod window;

use std::f32::consts::{PI, TAU};

use aim_ui::prelude::*;
use ig_items::count;

use self::board::{Board, Lights};
use self::card::{Card, Kind};
use self::layout::{CELL, GLASS, REELS, cell_x, mid};
use self::overcharge::Overcharge;
use self::popcorn::Popcorn;
pub use self::window::Window;
use crate::book::tables;
use crate::pen::{Pen, hex, light, rgba};
use crate::reel::{Pops, Print, Reel};
use crate::roll::{self, Cell, Stop, Tier, cells, columns};
use crate::scene::{Base, Level, Scene};
use crate::spring::{clamp01, counted, lerp, soon};
use crate::wire::{Game, Round, Spin};

const FIRST: f32 = 0.5;
const GAP: f32 = 0.17;
/// So much longer is a picture that rushes past.
const SMEAR: f32 = 60.0;
const PIC: Vec2 = vec2(CELL.x - 26.0, CELL.y - 8.0);
/// Of each number before the jackpot.
pub const BEAT: f32 = 0.62;

pub struct Colors {
    pub ink: u32,
    pub red: u32,
    pub rim: u32,
    pub dim: u32,
    pub glow: u32,
    pub back: u32,
    pub rays: [u32; 3],
    pub big: &'static str,
    pub pot: &'static str,
}

/// The machine's own part: what a stop, a win, a loss look like around the reels.
trait Front {
    fn colors(&self) -> &'static Colors;
    fn starts(&mut self, base: &mut Base<Trio>);
    fn stops(&mut self, base: &mut Base<Trio>, reel: usize);
    /// The `i`-th column of a win.
    fn pays(&mut self, base: &mut Base<Trio>, cells: &[Cell], i: usize, tier: Tier);
    /// The reels stand.
    fn stand(&mut self, base: &mut Base<Trio>, tier: Tier);
    /// 3, 2, 1.
    fn counting(&mut self, base: &mut Base<Trio>, i: usize);
    /// Everywhere, or around a place.
    fn party(&mut self, base: &mut Base<Trio>, k: f32, at: Option<Vec2>);
    fn moved(&mut self, base: &mut Base<Trio>, dt: f32);
    /// Under the letters.
    fn draw(&self, base: &Base<Trio>, g: &mut Painter);
    /// Over the reels.
    fn over(&self, _base: &Base<Trio>, _g: &mut Painter) {}
    /// Goes quiet again a while after a win.
    fn rest(&mut self);
}

#[derive(Clone, Default)]
pub struct Roll {
    stop: Stop,
    tier: Tier,
    /// Whole coins without the jackpot, and the jackpot.
    won: i64,
    jackpot: Option<i64>,
}

impl Roll {
    /// `got`: the whole coins the round brought.
    pub fn of(game: Game, round: &Round, got: i64) -> Roll {
        let none = Spin::default();
        let spin = round.view.spins.as_ref().and_then(|s| s.first()).unwrap_or(&none);
        let won = got - round.view.jackpot.unwrap_or(0);
        let tier = roll::tier(spin.pays * round.bet, round.staked * 100, won);
        Roll { tier, won, jackpot: round.view.jackpot, ..Roll::rest(game, spin) }
    }

    pub fn rest(game: Game, spin: &Spin) -> Roll {
        let stop = tables().machine(game).map(|m| roll::stop(m, None, spin)).unwrap_or_default();
        Roll { stop, ..Roll::default() }
    }
}

pub struct Trio {
    base: Base<Trio>,
    game: Game,
    front: Option<Box<dyn Front>>,
    prints: Vec<Print>,
    /// The lifted ones, in the same order.
    pics: Vec<String>,
    reels: Vec<Reel>,
    roll: Roll,
    pops: Pops,
    board: Board,
    dim_to: f32,
    began: f32,
    /// What is counted on the letter board: to how many, since when, for how long, and how many are seen.
    tally: Option<(i64, f32, f32, i64)>,
    /// When nothing else happens, one line after the other: until the next one, and which it is.
    cycle: Option<(f32, usize)>,
    /// Seconds since 3, 2, 1 began.
    lead: Option<f32>,
    dark: f32,
    card: Card,
}

impl Trio {
    pub fn new(game: Game) -> Trio {
        let (front, stops): (Box<dyn Front>, _) = match game {
            Game::Overcharge => (Box::new(Overcharge::default()), [3, 7, 26]),
            _ => (Box::new(Popcorn::default()), [0, 5, 9]),
        };
        let roll = Roll::rest(game, &Spin { stops: stops.into(), ..Spin::default() });
        let name = if game == Game::Overcharge { "overcharge" } else { "popcorn" };
        let letters = || tables().machine(game).into_iter().flat_map(|m| m.pays.keys());
        let print = |letter: &char| Print {
            letter: *letter,
            cell: format!("reel-{name}-{letter}"),
            rush: format!("rush-{name}-{letter}"),
        };
        Trio {
            base: Base::default(),
            game,
            board: Board::new(front.colors()),
            front: Some(front),
            prints: letters().map(print).collect(),
            pics: letters().map(|letter| format!("pic-{name}-{letter}")).collect(),
            reels: roll.stop.grid.iter().map(|col| Reel::still(col)).collect(),
            roll,
            pops: Pops::default(),
            dim_to: 0.0,
            began: 0.0,
            tally: None,
            cycle: None,
            lead: None,
            dark: 0.0,
            card: Card::default(),
        }
    }

    /// The front and what it moves, one beside the other.
    fn with(&mut self, f: impl FnOnce(&mut dyn Front, &mut Base<Trio>)) {
        if let Some(mut front) = self.front.take() {
            f(front.as_mut(), &mut self.base);
            self.front = Some(front);
        }
    }

    fn colors(&self) -> &'static Colors {
        self.board.colors
    }

    fn party(&mut self, k: f32, at: Option<Vec2>) {
        self.with(|f, base| f.party(base, k, at));
    }

    pub fn set_pot(&mut self, coins: i64) {
        self.board.set_pot(coins);
    }

    // --- one roll

    pub fn begin(&mut self, roll: Roll) {
        let base = &mut self.base;
        base.forget();
        (base.shade, base.done, self.dark) = (0.0, false, 0.0);
        self.card.clear();
        (self.tally, self.cycle, self.lead) = (None, None, None);
        self.pops.0.clear();
        self.dim_to = 0.0;
        self.began = base.t;
        self.board.pot(false);
        self.board.lit(Lights::Run);
        base.shove(0.0, 26.0);
        for (i, (r, reel)) in self.reels.iter_mut().zip(&roll.stop.reels).enumerate() {
            r.start(reel, i, FIRST + i as f32 * GAP);
        }
        self.roll = roll;
        self.with(|f, base| f.starts(base));
        self.base.cue("run");
    }

    fn land(&mut self, i: usize) {
        self.base.cue_at("stop", i as f32);
        self.base.shove(0.0, if i == REELS - 1 { 42.0 } else { 24.0 });
        self.with(|f, base| f.stops(base, i));
        if self.game == Game::Overcharge && self.roll.stop.grid[i][1] == 'Z' {
            self.base.cue("clap");
            self.pops.pop((i, 1), 0.4, 0.4);
        }
        if i == REELS - 1 {
            self.after();
        }
    }

    /// Everything of a roll has been shown but its jackpot.
    fn shown(&mut self) {
        if let Some(coins) = self.roll.jackpot {
            return self.jackpot(coins);
        }
        if self.roll.stop.lines.len() > 1 {
            self.cycle = Some((0.0, usize::MAX));
        }
        self.base.done = true;
    }

    fn after(&mut self) {
        let Roll { tier, won, jackpot, .. } = self.roll;
        let colors = self.colors();
        let places = cells(&self.roll.stop.lines);
        self.with(|f, base| f.stand(base, tier));
        match tier {
            Tier::None => {
                // Short and friendly: the lights blink once.
                if jackpot.is_none() {
                    self.board.lit(Lights::Out);
                    self.base.cue("nothing");
                    self.base.later(0.45, |m| m.board.lit(Lights::Idle));
                }
                self.pops.light(&[], 0.0);
                self.base.later(if jackpot.is_some() { 0.35 } else { 0.2 }, Trio::shown);
            }
            Tier::Back => {
                // Something, but no more than was bet: said, not celebrated.
                self.board.lit(Lights::Idle);
                for c in places {
                    self.pops.pop(c, 0.45, 0.0);
                }
                self.board.say([("BACK".into(), colors.ink), (count(won as u64), colors.ink)]);
                self.base.cue("back");
                self.base.paid += won;
                self.base.later(if jackpot.is_some() { 0.9 } else { 0.3 }, Trio::shown);
            }
            _ => self.win(tier, won, places),
        }
    }

    fn win(&mut self, tier: Tier, won: i64, places: Vec<Cell>) {
        let (big, good, jackpot) = (tier == Tier::Big, tier == Tier::Good, self.roll.jackpot.is_some());
        let step = if big { 3.0 } else { f32::from(u8::from(good)) + 1.0 };
        self.base.cue_at("win", step);
        self.board.lit(Lights::Win);
        self.dim_to = 0.6;
        if big {
            self.base.hold(0.09);
        }
        let cols = columns(&places);
        let from = if big { 0.2 } else { 0.05 };
        let then = from + cols.len() as f32 * 0.07;
        for (i, c) in cols.into_iter().enumerate() {
            let here: Vec<Cell> = places.iter().copied().filter(|p| p.0 == c).collect();
            self.base.later(from + i as f32 * 0.065, move |m| {
                for c in &here {
                    m.pops.pop(*c, 1.0, 1.0);
                }
                m.with(|f, base| f.pays(base, &here, i, tier));
                m.base.cue_at("special", i as f32);
            });
        }
        let colors = self.colors();
        if big {
            self.base.later(then + 0.34, move |m| {
                m.board.say([(colors.big.into(), colors.ink), ("BIG WIN".into(), colors.red)]);
                m.card.show(&mut m.base, Kind::Big, won);
            });
            return;
        }
        self.board.say([("YOU WIN".into(), colors.ink), ("+1".into(), colors.red)]);
        let dur = if good { 0.7 } else { 0.35 };
        self.base.later(then, move |m| {
            m.tally = Some((won, 0.0, dur, 0));
            if good {
                m.party(0.35, None);
            }
        });
        self.base.later(then + dur + if jackpot { 0.6 } else { 0.35 }, |m| {
            m.dim_to = 0.22;
            m.shown();
        });
    }

    /// Drawn beside the reels, so nothing on them says it: the light goes, 3, 2, 1.
    fn jackpot(&mut self, coins: i64) {
        self.pops.light(&[], 0.0);
        self.board.lit(Lights::Out);
        self.dim_to = 1.0;
        self.dark = 0.42;
        self.board.say([]);
        self.base.cue("dark");
        self.base.later(0.7, |m| m.lead = Some(0.0));
        for i in 0..3 {
            self.base.later(0.7 + i as f32 * BEAT, move |m| {
                m.base.cue_at("leader", i as f32);
                m.base.shove(0.0, 30.0);
                m.with(|f, base| f.counting(base, i));
            });
        }
        self.base.later(0.7 + 3.0 * BEAT, move |m| {
            (m.lead, m.dark) = (None, 0.0);
            m.board.lit(Lights::Win);
            m.with(|f, base| f.stand(base, Tier::Big));
            let colors = m.colors();
            m.board.say([(colors.pot.into(), colors.ink), ("JACKPOT".into(), colors.red)]);
            m.card.show(&mut m.base, Kind::Jackpot, coins);
        });
    }

    fn count_on(&mut self, dt: f32) {
        let Some((to, t, dur, seen)) = self.tally.as_mut() else { return };
        *t += dt;
        let k = clamp01(*t / *dur);
        let v = counted(*to, k).max(1);
        self.base.paid += v - *seen;
        *seen = v;
        self.board.won(v);
        if k >= 1.0 {
            self.tally = None;
            self.base.cue("paid");
        }
    }

    fn next_line(&mut self, dt: f32) {
        let Some((left, i)) = self.cycle.as_mut() else { return };
        *left -= dt;
        if *left > 0.0 {
            return;
        }
        let lines = &self.roll.stop.lines;
        *i = i.wrapping_add(1) % lines.len();
        *left = 1.15;
        self.pops.light(&lines[*i], 0.8);
    }

    // --- drawing

    fn pic(&self, (reel, row): Cell) -> Option<&str> {
        let letter = self.roll.stop.grid.get(reel)?[row];
        let i = self.prints.iter().position(|p| p.letter == letter)?;
        Some(&self.pics[i])
    }

    fn draw_reel(&self, g: &mut Painter, i: usize) {
        let r = &self.reels[i];
        r.draw(g, cell_x(i), GLASS.y, CELL, SMEAR, &self.prints);
        if r.glow > 0.02 {
            let all = rect(cell_x(i), GLASS.y, CELL.x, GLASS.h);
            g.fill(all, light(hex(self.colors().glow), r.glow * 0.3));
        }
    }

    /// The pictures lifted off their reels.
    fn draw_pops(&self, g: &mut Painter) {
        for p in self.pops.0.iter().filter(|p| p.s.x >= 0.02) {
            let (Some(pic), reel) = (self.pic(p.cell), p.cell.0) else { continue };
            let at = mid(p.cell);
            let sway = if p.s.to == 1.0 { (self.base.t * 9.0 - reel as f32 * 0.7).sin() * 1.6 } else { 0.0 };
            lifted(g, pic, PIC, at + vec2(0.0, sway), p.s.x, p.flash, self.colors().rim);
        }
    }

    /// 3, 2, 1 on the machine's own glass.
    fn draw_lead(&self, g: &mut Painter, lead: f32) {
        let n = 3 - (lead / BEAT) as i32;
        let k = lead % BEAT / BEAT;
        let at = GLASS.center();
        g.shine(self.colors().glow, at.x, at.y, 260.0 * (1.0 - k * 0.3), 0.85 * (1.0 - k * 0.6));
        let figure = match n {
            1 => "1",
            2 => "2",
            3 => "3",
            _ => return,
        };
        let rim = hex(self.colors().rim);
        g.arc(at, 146.0 + 4.5, 9.0, 0.0, 1.0 - k, rim);
        // Its ends are round.
        for turn in [0.0, 1.0 - k] {
            let (s, c) = (turn * TAU - PI / 2.0).sin_cos();
            g.disc(at.x + c * 146.0, at.y + s * 146.0, 4.5, rim);
        }
        g.figures(figure, at.x, at.y, 190.0 * (1.0 + (-k * 14.0).exp() * 0.3), &[]);
    }
}

/// A picture lifted off its reel: `k` is how far, 0 to 1, `white` how much it flashes.
fn lifted(g: &mut Painter, pic: &str, size: Vec2, at: Vec2, k: f32, white: f32, rim: u32) {
    let s = 1.0 + k * 0.13;
    let b = 5.0 * clamp01(k);
    g.at(at.x, at.y, 0.0, (1.0, 1.0), |g| {
        let r = rect(-size.x * s / 2.0, -size.y * s / 2.0, size.x * s, size.y * s);
        g.slab(rect(r.x - 3.0, r.y + 5.0, r.w + 6.0, r.h + 9.0), 13.0, rgba(0x140622, 0.42));
        g.slab(r.inset(-b), 13.0, hex(rim));
        g.clipped(r, Corners::round(9.0), |g| {
            g.sheet(pic, r, 1.0);
            if white > 0.02 {
                g.fill(r, rgba(0xFFFAE8, white.min(0.85)));
            }
        });
    });
}

impl Scene for Trio {
    fn base(&mut self) -> &mut Base<Trio> {
        &mut self.base
    }

    fn now(&self) -> &Base<Trio> {
        &self.base
    }

    fn moved(&mut self, dt: f32) {
        self.board.step(dt);
        self.base.shade = lerp(self.base.shade, self.dark, soon(3.6, dt));
        if let Some(t) = &mut self.lead {
            *t += dt;
        }
        let since = self.base.t - self.began;
        for i in 0..self.reels.len() {
            if self.reels[i].step(dt, since, self.dim_to, false) {
                self.land(i);
            }
        }
        self.pops.step(dt);
        self.count_on(dt);
        self.next_line(dt);
        let mut card = std::mem::take(&mut self.card);
        let counted = card.step(dt, self);
        self.card = card;
        match counted {
            Some(Kind::Big) if self.roll.jackpot.is_some() => self.base.later(1.2, |m| {
                m.card.clear();
                m.shown();
            }),
            Some(_) => self.base.done = true,
            None => {}
        }
        self.with(|f, base| f.moved(base, dt));
    }

    fn draw(&self, g: &mut Painter) {
        let (colors, base) = (self.colors(), &self.base);
        let Some(front) = &self.front else { return };
        front.draw(base, g);
        self.board.draw(g);
        self.board.draw_bulbs(g, base.t, base.level == Level::Off, self.dark > 0.0, self.card.up());
        g.clipped(GLASS, Corners::SQUARE, |g| {
            g.fill(GLASS, hex(colors.back));
            if let Some(lead) = self.lead {
                self.draw_lead(g, lead);
            } else {
                for i in 0..self.reels.len() {
                    self.draw_reel(g, i);
                }
                // A reel is round: it goes away from the light above and below.
                let away = [(0.0, 0.72), (0.12, 0.26), (0.3, 0.0), (0.7, 0.0), (0.88, 0.22), (1.0, 0.62)];
                g.down(GLASS, &away.map(|(at, a)| (at, rgba(0x180824, a))));
                for (i, r) in self.reels.iter().enumerate().filter(|(_, r)| r.dim > 0.01) {
                    let all = rect(cell_x(i) - 4.0, GLASS.y, CELL.x + 8.0, GLASS.h);
                    g.fill(all, rgba(colors.dim, r.dim));
                }
            }
            self.card.behind(g, colors.rays);
        });
        if !self.card.full() && self.lead.is_none() {
            self.draw_pops(g);
        }
        front.over(base, g);
        self.card.draw(g);
        base.bits.draw(g);
        self.card.draw_amount(g);
    }
}
