//! What runs on the screen: the film of each reel, the pictures lifted off it, the clapper of the
//! Wilds, and those that are nailed on with a star.

use aim_ui::prelude::*;

use super::feature::Stage;
use super::layout::{BULBS, CELL, GLASS, PIC, bulbs, cell_x, mid};
use super::title::leader;
use super::{LateShow, Lights};
use crate::bits::Burst;
use crate::book::tables;
use crate::pen::{Pen, Put, hex, light, light_between, rgba};
use crate::reel;
use crate::roll::Cell;
use crate::spring::{Spring, clamp01, ease};
use crate::wire::Game;

/// The stick of the clapper hits after so long.
pub const CLAP_AT: f32 = 0.24;
/// So much longer is a picture that rushes past.
const SMEAR: f32 = 64.0;

/// The two films of a Double Feature are printed differently: old and brown, or a wet night.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Print {
    Color,
    Western,
    Monster,
}

/// The names of everything that is printed on film, by the letter on the reels.
pub struct Films {
    prints: [Vec<reel::Print>; 3],
    pics: Vec<(char, String)>,
    wild: char,
}

impl Films {
    pub fn new() -> Films {
        let names = &tables().pictures;
        let print = |film: &str| {
            let one = |(letter, name): (&char, &String)| reel::Print {
                letter: *letter,
                cell: format!("reel-{film}-{name}"),
                rush: format!("rush-{film}-{name}"),
            };
            names.iter().map(one).collect()
        };
        Films {
            prints: ["color", "western", "monster"].map(print),
            pics: names.iter().map(|(letter, name)| (*letter, format!("pic-{name}"))).collect(),
            wild: tables().machine(Game::Double).and_then(|m| m.wild.as_ref()).map_or(' ', |w| w.is),
        }
    }

    pub fn wild(&self, letter: char) -> bool {
        letter == self.wild
    }

    pub fn pic(&self, letter: char) -> Option<&str> {
        self.pics.iter().find(|p| p.0 == letter).map(|p| p.1.as_str())
    }
}

/// A Wild that is nailed on.
pub struct Stay {
    pub cell: Cell,
    s: Spring,
    t: f32,
}

impl Stay {
    pub fn step(&mut self, dt: f32) {
        self.t += dt;
        self.s.step(dt);
    }
}

fn around(at: Vec2, k: f32) -> Rect {
    rect(at.x - PIC.x * k / 2.0, at.y - PIC.y * k / 2.0, PIC.x * k, PIC.y * k)
}

/// A picture with round corners, white for a moment.
fn picture(g: &mut Painter, pic: &str, r: Rect, round: f32, clap: impl FnOnce(&mut Painter), white: f32) {
    g.clipped(r, Corners::round(round), |g| g.sheet(pic, r, 1.0));
    clap(g);
    if white > 0.02 {
        g.slab(r, round, rgba(0xFFF8E2, white));
    }
}

impl LateShow {
    pub(super) fn draw_bulbs(&self, g: &mut Painter) {
        let (t, since) = (self.base.t, self.lights_t);
        let half = (BULBS - 1) as f32 / 2.0;
        for (i, at) in bulbs().enumerate() {
            let n = i as f32;
            let on = match self.lights {
                _ if self.base.calm() => 0.8,
                Lights::Idle => 0.55 + 0.45 * (t * 1.7 + (i % 2) as f32 * std::f32::consts::PI).sin(),
                Lights::Run => 0.2 + 0.8 * (1.0 - (n - t * 34.0).rem_euclid(6.0) / 3.0).max(0.0),
                Lights::Tense => {
                    let m = (n - half).abs() / half;
                    clamp01(1.25 - (m - (1.0 - self.tense * 2.1 % 1.0)).abs() * 4.0)
                }
                Lights::Out => {
                    if since < 0.24 {
                        0.05
                    } else {
                        0.6
                    }
                }
                Lights::Win if self.title.up() => {
                    if (n - (t * 15.0).floor()).rem_euclid(3.0) == 0.0 {
                        0.25
                    } else {
                        1.0
                    }
                }
                Lights::Win => {
                    if (since * 11.0) as i32 % 2 == 1 {
                        0.35
                    } else {
                        1.0
                    }
                }
            };
            if on < 0.03 {
                continue;
            }
            g.shine(0xFFB45C, at.x, at.y - 1.0, 26.0, on * 0.75);
            g.shine(0xFFF3CF, at.x, at.y - 1.0, 11.0, on);
            g.disc(at.x, at.y - 1.0, 5.4, rgba(0xFFF8E0, on * 0.95));
        }
    }

    pub(super) fn draw_glass(&self, g: &mut Painter) {
        if let Some(lead) = self.lead {
            leader(g, lead);
        } else {
            self.draw_reels(g);
            match &self.feature.stage {
                Some(Stage::Western(w)) => w.film(g, self.base.level),
                Some(Stage::Monster(m)) => m.film(g),
                None => {}
            }
        }
        // The frame's shadow lies on the film.
        let shade = |a: f32| rgba(0x140622, a);
        g.down(rect(GLASS.x, GLASS.y, GLASS.w, 54.0), &[(0.0, shade(0.62)), (1.0, shade(0.0))]);
        g.across(rect(GLASS.x, GLASS.y, 34.0, GLASS.h), &[(0.0, shade(0.45)), (1.0, shade(0.0))]);
    }

    pub(super) fn stands(&self, c: Cell) -> bool {
        self.stays.iter().any(|s| s.cell == c)
    }

    pub(super) fn nail(&mut self, cell: Cell) {
        self.stays.push(Stay { cell, s: Spring::on(1.0, 0.0, 5.0, 0.34), t: 0.0 });
        self.base.cue_at("nail", (self.stays.len() - 1) as f32);
        self.base.shove(0.0, 58.0);
        self.base.later(0.07, move |m| {
            let at = mid(cell);
            m.base.bits.burst(Burst {
                n: 14.0,
                x: at.x - 62.0,
                y: at.y - 44.0,
                spread: 8.0,
                speed: (80.0, 330.0),
                colors: &[0xFFF3C8, 0xFFC71F, 0xD9853C],
                size: (2.0, 5.0),
                life: (0.2, 0.5),
                g: 380.0,
                drag: 2.0,
                glow: 3.0,
                ..Burst::default()
            });
        });
    }

    /// The stick of the clapper: up, waits, falls.
    fn draw_clap(&self, g: &mut Painter, at: Vec2, s: f32) {
        let t = self.clap;
        let up = if t < CLAP_AT {
            ease::out3(clamp01(t / 0.1)) * (1.0 - ease::cube(clamp01((t - 0.14) / (CLAP_AT - 0.14))))
        } else {
            let since = t - CLAP_AT;
            (since * 26.0).sin().max(0.0) * 0.16 * (-since * 9.0).exp()
        };
        let how = Put { s, rot: -0.62 * up, ..Put::default() };
        g.put_as("clapstick", at.x - 50.0 * s, at.y - 27.4 * s, how);
    }

    pub(super) fn draw_reels(&self, g: &mut Painter) {
        g.fill(GLASS, hex(0x170C22));
        let prints = &self.films.prints[self.print as usize];
        for (i, r) in self.reels.iter().enumerate() {
            r.draw(g, cell_x(i), GLASS.y, CELL, SMEAR, prints);
            if let Some(swings) = r.stands() {
                for c in self.claps.iter().filter(|c| c.0 == i) {
                    self.draw_clap(g, mid(*c) + vec2(0.0, swings * CELL.y), 1.0);
                }
            }
            if r.glow > 0.02 {
                g.fill(reel_rect(i, 0.0), light(hex(0xFFD696), r.glow * 0.34));
            }
        }
        for (i, r) in self.reels.iter().enumerate().filter(|(_, r)| r.dim > 0.01) {
            g.fill(reel_rect(i, 3.0), rgba(0x1B0C2A, r.dim));
        }
        if let Some(i) = self.wait_on {
            let beat = 0.5 + 0.5 * (self.tense * 17.0).sin();
            let c = |a: f32| rgba(0xFFBE6E, a * (0.18 + beat * 0.16));
            let all = rect(cell_x(i) - 30.0, GLASS.y, CELL.x + 33.0, GLASS.h);
            let end = vec2((CELL.x + 30.0) / all.w, 0.0);
            g.fill(all, light_between(Vec2::ZERO, end, &[(0.0, c(0.0)), (0.16, c(1.0)), (1.0, c(1.0))]));
        }
    }

    /// The pictures lifted off the film.
    pub(super) fn draw_pops(&self, g: &mut Painter) {
        for p in self.pops.0.iter().filter(|p| p.s.x >= 0.004 || p.s.to != 0.0) {
            let (reel, row) = p.cell;
            let Some(letter) = self.roll.stop.grid.get(reel).map(|col| col[row]) else { continue };
            let Some(pic) = self.films.pic(letter) else { continue };
            let (lift, k) = (p.s.x, 1.0 + p.s.x * 0.13);
            let sway = if p.s.to == 1.0 { (self.base.t * 9.0 - reel as f32 * 0.7).sin() * 1.6 } else { 0.0 };
            let at = mid(p.cell) + vec2(0.0, sway);
            g.at(at.x, at.y, 0.0, (1.0, 1.0), |g| {
                let r = around(Vec2::ZERO, k);
                if lift > 0.02 {
                    g.slab(rect(r.x - 3.0, r.y + 4.0, r.w + 6.0, r.h + 9.0), 11.0, rgba(0x140622, 0.45));
                    g.slab(r.inset(-4.5 * clamp01(lift)), 10.0, hex(0xFFF3D6));
                }
                let clap = |g: &mut Painter| {
                    if self.films.wild(letter) {
                        self.draw_clap(g, Vec2::ZERO, k);
                    }
                };
                picture(g, pic, r, 7.0, clap, p.flash.min(0.9));
                if self.stands(p.cell) {
                    g.put_as("star-badge", r.x + 11.0, r.y + 10.0, Put { s: 0.95, rot: -0.12, ..Put::default() });
                }
            });
        }
    }

    /// The Wilds that stay: in color, whatever runs behind them.
    pub(super) fn draw_stays(&self, g: &mut Painter) {
        for Stay { cell, s, t } in &self.stays {
            let at = mid(*cell);
            let r = around(at, 1.03);
            g.slab(rect(r.x - 2.0, r.y + 4.0, r.w + 5.0, r.h + 6.0), 9.0, rgba(0x1E080E, 0.5));
            g.slab(r.inset(-3.5), 9.0, hex(0xFFDF8E));
            let white = (-t * 7.0).exp();
            let clap = |g: &mut Painter| self.draw_clap(g, at, 1.03);
            picture(g, "pic-wild", r, 6.0, clap, if white > 0.03 { white * 0.8 } else { 0.0 });
            let star = Put {
                s: 0.95 * (1.0 + s.x.max(-0.1) * 2.4),
                rot: -0.12 - s.x * 2.2,
                a: clamp01(1.3 - s.x),
                ..Put::default()
            };
            g.put_as("star-badge", r.x + 9.0, r.y + 8.0, star);
        }
    }
}

/// So many pictures high is the strip of a reel that lights up.
fn reel_rect(i: usize, more: f32) -> Rect {
    rect(cell_x(i) - more, GLASS.y, CELL.x + 2.0 * more, GLASS.h)
}
