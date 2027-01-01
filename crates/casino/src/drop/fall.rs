//! One head on its way down, and its hat behind it.

use std::f32::consts::TAU;

use aim_ui::prelude::*;

use super::layout::{FLOOR, MID, PARK, pin_x, pin_y, pocket_x};
use super::{BIG, Drop, Note, Pose};
use crate::bits::{Burst, UP};
use crate::spring::{Spring, clamp01, lerp, soon};

/// So many places behind it are lit.
const TRAIL: usize = 9;

pub(super) struct Hat {
    pub on: bool,
    pub at: Vec2,
    v: Vec2,
    pub rot: f32,
    t: f32,
    /// It found its way back.
    pub home: bool,
}

pub(super) struct Head {
    /// To the right, string by string.
    way: Vec<bool>,
    got: i64,
    /// How far it is on this jump, and how long that takes.
    pub t: f32,
    dur: f32,
    /// The string it stands on. None: it has met none yet.
    pub leg: Option<usize>,
    /// The lamp there.
    pub k: usize,
    from: Vec2,
    to: Vec2,
    hop: f32,
    pub at: Vec2,
    pub rot: f32,
    spin: f32,
    pub squash: Spring,
    pub trail: Vec<Vec2>,
    pub hat: Hat,
    /// The pickup that caught it, and since when.
    pub pocket: Option<usize>,
    pub inside: f32,
    bounce: Spring,
}

impl Head {
    pub fn new(d: &mut Drop, way: Vec<bool>, got: i64) -> Head {
        let from = vec2(MID, Drop::neck_y() - 14.0);
        let to = vec2(MID + d.base.bits.rnd(-3.0, 3.0), pin_y(d.rows, 0) - d.chin());
        Head {
            way,
            got,
            t: 0.0,
            dur: 0.36,
            leg: None,
            k: 1,
            from,
            to,
            hop: 34.0,
            at: from,
            rot: 0.0,
            spin: d.base.bits.rnd(-3.0, 3.0),
            squash: Spring::new(0.0, 7.0, 0.3),
            trail: Vec::with_capacity(TRAIL + 1),
            hat: Hat { on: true, at: Vec2::ZERO, v: Vec2::ZERO, rot: 0.0, t: 0.0, home: false },
            pocket: None,
            inside: 0.0,
            bounce: Spring::new(0.0, 3.4, 0.35),
        }
    }

    /// How many it has left behind, the one it stands on not counted.
    pub fn strings(&self) -> usize {
        self.leg.unwrap_or(0)
    }
}

impl Drop {
    /// From a head's middle to its chin.
    fn chin(&self) -> f32 {
        17.0 * self.size()
    }

    /// On string `r`, or under the last one.
    fn hit(&mut self, h: &mut Head, r: usize) {
        let n = self.rows;
        if r >= n {
            return self.land(h);
        }
        let k = h.k;
        self.lit[r][k] = 1.0;
        for (i, kick) in [(k, 150.0), (k - 1, 64.0), (k + 1, 64.0)] {
            if let Some(s) = self.dip[r].get_mut(i) {
                s.kick(kick);
            }
        }
        // To the right so often, less to the left.
        self.base.cue_at("ping", 2.0 * (k as f32 - 1.0) - r as f32);
        h.squash.kick(-5.5);
        let right = h.way.get(r).copied().unwrap_or_default();
        let dir = if right { 1.0 } else { -1.0 };
        h.spin = dir * self.base.bits.rnd(3.5, 8.0);
        self.base.bits.burst(Burst {
            n: 3.0,
            x: h.at.x,
            y: h.at.y + self.chin(),
            speed: (40.0, 130.0),
            angle: UP,
            cone: 1.3,
            colors: &[0xFFE9B8, 0xFFC56B],
            size: (1.6, 3.0),
            life: (0.18, 0.4),
            g: 300.0,
            glow: 3.0,
            ..Burst::default()
        });
        if h.hat.on && r == 0 {
            let (at, v) = (h.at - vec2(0.0, 18.0), vec2(-dir * 46.0, -210.0));
            h.hat = Hat { on: false, at, v, t: 0.0, ..h.hat };
        }
        h.from = h.to;
        h.t = 0.0;
        h.k = k + usize::from(right);
        // Faster and faster, as things that fall are.
        let last = r == n - 1;
        let long = lerp(0.19, 0.138, r as f32 / n as f32) * (12.0 / n as f32).powf(0.35);
        h.dur = long * if last { 1.15 } else { 1.0 };
        let size = self.size();
        h.hop = self.base.bits.rnd(8.0, 15.0) * size;
        h.to = if last {
            vec2(pocket_x(n, h.k - 1), PARK - 34.0)
        } else {
            let x = pin_x(n, r + 1, h.k) + self.base.bits.rnd(-3.5, 3.5) * size;
            vec2(x, pin_y(n, r + 1) - self.chin())
        };
    }

    fn land(&mut self, h: &mut Head) {
        let i = h.k - 1;
        h.pocket = Some(i);
        h.inside = 0.0;
        h.bounce.snap(0.0);
        h.bounce.v = -150.0;
        let (pays, got, x) = (self.pays[i], h.got, h.at.x);
        let big = pays >= BIG;
        let t = &mut self.trucks[i];
        t.y.kick(if big { 230.0 } else { 120.0 });
        t.lit = 1.0;
        t.tag.kick(9.0);
        let cue = match pays {
            BIG.. => "jackpot-pocket",
            100.. => "land-win",
            _ => "land",
        };
        self.base.cue_at(cue, i as f32);
        self.base.shove(0.0, if big { 95.0 } else { 22.0 });
        self.base.bits.burst(Burst {
            n: 8.0,
            x,
            y: FLOOR - 4.0,
            spread: 26.0,
            speed: (30.0, 120.0),
            angle: UP,
            cone: 1.5,
            colors: &[0xD9C3D8, 0xB59CC0],
            size: (2.0, 5.0),
            life: (0.25, 0.5),
            g: 200.0,
            ..Burst::default()
        });
        if big {
            return self.win(x, i, got);
        }
        self.notes.push(Note { text: format!("+{got}"), at: vec2(x, PARK - 84.0), t: 0.0, big: pays >= 100 });
        if pays >= 200 {
            self.stand(Pose::Cheer, 0.8);
        } else {
            self.stand(Pose::Shrug, 0.45);
        }
        if pays > 100 {
            self.base.later(0.1, move |d| d.base.cue_at("win", if pays >= 500 { 2.0 } else { 1.0 }));
        }
        self.base.paid += got;
        self.landed += 1;
    }

    pub(super) fn fall(&mut self, h: &mut Head, dt: f32) {
        if h.pocket.is_none() {
            h.t += dt / h.dur;
            while h.t >= 1.0 && h.pocket.is_none() {
                let over = (h.t - 1.0) * h.dur;
                h.at = h.to;
                let r = h.leg.map_or(0, |r| r + 1);
                h.leg = Some(r);
                self.hit(h, r);
                h.t = over / h.dur;
            }
        }
        if let Some(i) = h.pocket {
            h.inside += dt;
            h.bounce.step(dt);
            if h.bounce.x > 0.0 {
                (h.bounce.x, h.bounce.v) = (0.0, -h.bounce.v.abs() * 0.42);
            }
            h.at = vec2(pocket_x(self.rows, i), PARK - 34.0 + h.bounce.x + self.trucks[i].y.x * 0.3);
            h.rot = lerp(h.rot, (h.rot / TAU).round() * TAU, soon(13.0, dt));
            h.trail.clear();
        } else {
            let q = clamp01(h.t);
            // Up a little, then down: the same curve a thrown thing has.
            let (d, up) = (h.to.y - h.from.y, h.hop);
            let v = 2.0 * (up + (up * (up + d)).sqrt());
            h.at = vec2(lerp(h.from.x, h.to.x, q), h.from.y - v * q + (d + v) * q * q);
            h.rot += h.spin * dt;
            if h.trail.len() == TRAIL {
                h.trail.remove(0);
            }
            h.trail.push(h.at);
        }
        h.squash.step(dt);
        self.sail(h, dt);
    }

    /// The hat sails after it and finds its way home.
    fn sail(&mut self, h: &mut Head, dt: f32) {
        let hat = &mut h.hat;
        if hat.on {
            return;
        }
        hat.t += dt;
        if hat.home {
            return;
        }
        let down = h.pocket.is_some();
        hat.v.y = (hat.v.y + 620.0 * dt).min(if down { 420.0 } else { 215.0 });
        let pull = (h.at.x - hat.at.x) * if down { 7.0 } else { 1.6 };
        hat.v.x = lerp(hat.v.x, pull + (hat.t * 7.0).sin() * 60.0, soon(5.0, dt));
        hat.at += hat.v * dt;
        hat.rot = (hat.t * 7.0 + 0.6).sin() * 0.42;
        let top = h.at.y - self.chin();
        if hat.at.y < top {
            return;
        }
        if down {
            hat.home = true;
            h.squash.kick(-4.0);
            self.base.cue("hat");
        } else {
            (hat.at.y, hat.v.y) = (top, 0.0);
        }
    }
}
