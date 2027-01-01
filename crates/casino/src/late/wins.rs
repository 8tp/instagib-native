//! What a roll that was bet on brought, shown on the lot: nothing, the bet back, a win, the jackpot.

use ig_items::count;

use super::layout::{REELS, mid};
use super::plan::First;
use super::title::{BEAT, Kind, corn, spark};
use super::{INK, LateShow, Lights, Print, RED, Tally};
use crate::pen::NIGHT;
use crate::reel::Reel;
use crate::roll::{Cell, Tier, cells, columns};

impl LateShow {
    /// Between the end of the reels and the next press.
    pub(super) fn after(&mut self) {
        let First { tier, won, jackpot, opens, .. } = self.spin;
        let places = cells(&self.spin.roll.stop.lines);
        let more = opens.is_some() || jackpot.is_some();
        match tier {
            Tier::None => {
                // Short and friendly: the lights blink once, everybody sits down again.
                if !more {
                    self.lit(Lights::Out);
                    self.base.cue("nothing");
                    for i in 0..REELS {
                        let v = if i % 2 == 1 { 7.0 } else { -7.0 };
                        self.base.later(0.05 * i as f32, move |m| m.cars[i].look.kick(v));
                    }
                    self.base.later(0.45, |m| m.lit(Lights::Idle));
                }
                self.base.later(if more { 0.35 } else { 0.2 }, LateShow::go_on);
            }
            Tier::Back => {
                // Something, but no more than was bet: said, not celebrated.
                self.lit(Lights::Idle);
                self.pops.light(&places, 0.45);
                self.say([("BACK".into(), INK), (count(won as u64), INK)]);
                self.base.cue("back");
                self.base.paid += won;
                self.base.later(if more { 0.9 } else { 0.3 }, LateShow::go_on);
            }
            _ => self.win(tier, won, places),
        }
    }

    /// The roll that was bet on is shown. What else came with it?
    fn go_on(&mut self) {
        if let Some(rolls) = self.spin.opens {
            self.open(self.spin.roll.film.clone(), rolls);
        } else if let Some(coins) = self.spin.jackpot {
            self.jackpot(coins);
        } else {
            if self.spin.roll.stop.lines.len() > 1 {
                self.cycle = Some((0.0, usize::MAX));
            }
            self.base.done = true;
        }
    }

    pub(super) fn win(&mut self, tier: Tier, won: i64, places: Vec<Cell>) {
        let (big, good) = (tier == Tier::Big, tier == Tier::Good);
        self.base.cue_at("win", if big { 3.0 } else { f32::from(u8::from(good)) + 1.0 });
        self.lit(Lights::Win);
        self.dim_to = 0.66;
        // What came last is seen first.
        let best = self.spin.roll.stop.lines.first().and_then(|l| l.last()).copied().unwrap_or((2, 1));
        if big {
            self.base.hold(0.09);
            self.pops.pop(best, 1.25, 1.0);
            spark(&mut self.base, mid(best), 26.0);
            self.base.cue("hit");
        }
        let from = if big { 0.2 } else { 0.05 };
        let sparks = if tier == Tier::Small { 5.0 } else { 12.0 };
        let cols = self.spread(places, sparks, from, if big { -330.0 } else { -190.0 });
        let then = from + cols as f32 * 0.07;
        if big {
            self.next = Some(LateShow::big_is_counted);
            self.base.later(then + 0.14, move |m| {
                m.say([("NOW SHOWING".into(), INK), ("BIG WIN".into(), RED)]);
                let pic = m.films.pic(m.spin.roll.stop.grid[best.0][best.1]).unwrap_or_default().to_owned();
                m.title_up(Kind::Big, won, Some((mid(best), pic)), true);
            });
            return;
        }
        self.say([("YOU WIN".into(), INK), ("+1".into(), RED)]);
        self.next = Some(LateShow::is_counted);
        self.base.later(then, move |m| {
            m.tally = Some(Tally { to: won, t: 0.0, dur: if good { 0.7 } else { 0.35 }, seen: 0 });
            if good {
                corn(&mut m.base, 26.0, 0.0);
            }
        });
    }

    fn big_is_counted(&mut self) {
        if self.spin.opens.is_some() || self.spin.jackpot.is_some() {
            self.base.later(1.2, |m| {
                m.title.leave();
                m.base.later(0.4, LateShow::go_on);
            });
        } else {
            self.base.done = true;
        }
    }

    fn is_counted(&mut self) {
        let more = self.spin.opens.is_some() || self.spin.jackpot.is_some();
        self.base.later(if more { 0.6 } else { 0.35 }, |m| {
            m.dim_to = 0.25;
            m.go_on();
        });
    }

    /// Drawn beside the reels, so nothing on them says it: they stand still, the screen goes black, a
    /// film begins.
    pub(super) fn jackpot(&mut self, coins: i64) {
        self.pops.light(&[], 0.0);
        self.lit(Lights::Out);
        self.dim_to = 1.0;
        self.gloom(0.42, NIGHT);
        self.say([]);
        let base = &mut self.base;
        base.cue("dark");
        base.later(0.7, |m| m.lead = Some(0.0));
        for i in 0..3 {
            base.later(0.7 + i as f32 * BEAT, move |m| {
                m.base.cue_at("leader", i as f32);
                m.base.shove(0.0, 30.0);
            });
        }
        base.later(0.7 + 3.0 * BEAT, move |m| {
            m.lead = None;
            m.base.later(0.4, |m| m.dim_to = 0.0);
            m.to.1 = 0.0;
            m.lit(Lights::Win);
            m.next = Some(|m| m.base.done = true);
            m.say([("EVERYBODY OUT".into(), INK), ("JACKPOT".into(), RED)]);
            m.title_up(Kind::Jackpot, coins, None, true);
        });
    }

    /// Column by column. Returns how many there are.
    pub(super) fn spread(&mut self, places: Vec<Cell>, sparks: f32, from: f32, nod: f32) -> usize {
        let cols = columns(&places);
        let n = cols.len();
        for (i, c) in cols.into_iter().enumerate() {
            let here: Vec<Cell> = places.iter().copied().filter(|p| p.0 == c).collect();
            self.base.later(from + i as f32 * 0.065, move |m| {
                for at in here {
                    m.pops.pop(at, 1.0, 1.0);
                    spark(&mut m.base, mid(at), sparks);
                }
                m.cars[c].head.kick(nod);
                m.cars[c].drop.kick(-46.0);
                m.base.cue_at("note", i as f32);
            });
        }
        n
    }

    // --- everybody on the lot

    /// The ground shakes: everybody is in the air for a moment.
    pub(super) fn jump(&mut self, hard: f32) {
        for i in 0..REELS {
            let off = i as f32 - 2.0;
            self.base.later(0.02 * off.abs(), move |m| {
                let c = &mut m.cars[i];
                c.drop.kick(-200.0 * hard);
                c.head.kick(-420.0 * hard);
                c.look.kick(off * 5.0 * hard);
            });
        }
    }

    pub(super) fn cheer(&mut self, k: f32) {
        for i in 0..REELS {
            if k < 1.0 {
                self.base.later((i % 2) as f32 * 0.21, move |m| {
                    m.cars[i].head.kick(-190.0);
                    m.cars[i].drop.kick(24.0);
                });
                continue;
            }
            self.cars[i].beam_to = if k > 1.0 { 1.5 } else { 1.0 };
            self.base.later(i as f32 * 0.045, move |m| {
                m.cars[i].head.kick(if k > 1.0 { -480.0 } else { -420.0 });
                if k > 1.0 {
                    m.cars[i].drop.kick(-120.0);
                }
            });
        }
    }

    /// Back to the evening on the lot, with what stood there before the show.
    pub(super) fn evening(&mut self) {
        self.to = (0.0, 0.0);
        self.sign(true);
        self.print = Print::Color;
        self.stays.clear();
        self.pops.0.clear();
        self.claps.clear();
        self.roll = self.spin.roll.clone();
        self.reels = self.roll.stop.grid.iter().map(|col| Reel::still(col)).collect();
        self.lit(Lights::Idle);
        for c in &mut self.cars {
            c.beam_to = 0.0;
        }
        self.say_pot();
    }
}
