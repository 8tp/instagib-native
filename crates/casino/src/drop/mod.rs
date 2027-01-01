//! Drop: a robot throws its own head down through strings of lights; a pickup catches it. The way
//! down is known before it falls; this only shows it.

mod draw;
mod fall;
mod layout;
mod window;

use aim_ui::prelude::*;
use ig_items::count;

use self::fall::Head;
use self::layout::{FLOOR, MID, PLANK, pocket_x};
pub use self::window::Window;
use crate::bits::{Burst, UP};
use crate::scene::{Base, Scene};
use crate::spring::{Spring, clamp01, lerp, soon};

/// The body bends its knees first.
const HOLD: f32 = 0.1;
/// From here on, in hundredths of the bet, it is a big one.
const BIG: i64 = 2000;
const HATS: [&str; 8] = [
    "toss-beanie",
    "toss-cap",
    "toss-cone",
    "toss-cowboy",
    "toss-crown",
    "toss-party",
    "toss-propeller",
    "toss-wizard",
];

#[derive(Clone)]
struct Truck {
    y: Spring,
    lit: f32,
    tag: Spring,
    beam: f32,
    /// What it pays, as it is painted on.
    pays: String,
}

struct Note {
    text: String,
    at: Vec2,
    t: f32,
    big: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Pose {
    #[default]
    Stand,
    Cheer,
    Shrug,
}

struct Sum {
    t: f32,
    to: i64,
    now: i64,
    done: bool,
    /// The pickup it comes out of.
    x: f32,
    s: Spring,
}

pub struct Drop {
    base: Base<Drop>,
    rows: usize,
    /// In hundredths of the bet, from the left.
    pays: Vec<i64>,
    heads: Vec<Head>,
    /// By string and lamp: how bright, and how far it is pushed down.
    lit: Vec<Vec<f32>>,
    dip: Vec<Vec<Spring>>,
    trucks: Vec<Truck>,
    notes: Vec<Note>,
    /// Up is negative.
    body: Spring,
    /// The next head growing.
    neck: Spring,
    pose: (Pose, f32),
    /// Light that runs through all lamps, from here and since when.
    wave: Option<(f32, f32)>,
    sum: Option<Sum>,
    digits: [Spring; 8],
    /// How close it is to a big one, 0 to 1.
    near: f32,
    tense: bool,
    /// So many are down and paid since somebody asked.
    landed: usize,
}

/// As the web game writes a number: 24 is "0.24" and 150 "1.5".
fn plain(hundredths: i64) -> String {
    let text = format!("{}.{:02}", hundredths / 100, hundredths % 100);
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

impl Drop {
    pub fn new() -> Drop {
        Drop {
            base: Base::default(),
            rows: 0,
            pays: Vec::new(),
            heads: Vec::new(),
            lit: Vec::new(),
            dip: Vec::new(),
            trucks: Vec::new(),
            notes: Vec::new(),
            body: Spring::new(0.0, 4.6, 0.3),
            neck: Spring::new(1.0, 4.4, 0.34),
            pose: (Pose::Stand, 0.0),
            wave: None,
            sum: None,
            digits: [Spring::new(0.0, 7.0, 0.4); 8],
            near: 0.0,
            tense: false,
            landed: 0,
        }
    }

    fn set(&mut self, pays: &[i64]) {
        // One that lies in a pickup goes with it.
        self.heads.retain(|h| h.pocket.is_none());
        self.rows = pays.len().saturating_sub(1);
        self.pays = pays.to_vec();
        self.lit = (0..self.rows).map(|r| vec![0.0; r + 3]).collect();
        self.dip = (0..self.rows).map(|r| vec![Spring::new(0.0, 5.2, 0.2); r + 3]).collect();
        let truck = |pays: &i64| Truck {
            y: Spring::new(0.0, 4.8, 0.22),
            lit: 0.0,
            tag: Spring::new(0.0, 5.0, 0.35),
            beam: 0.0,
            pays: format!("x{}", plain(*pays)),
        };
        self.trucks = pays.iter().map(truck).collect();
    }

    /// How large a head is among these strings.
    fn size(&self) -> f32 {
        layout::gap_x(self.rows) / 62.0 * 0.88
    }

    /// `way`: true is to the right. `got`: the coins it brings.
    fn drop(&mut self, way: Vec<bool>, got: i64) {
        self.body.to = 9.0;
        self.neck.to = 1.0;
        if let Some(b) = self.sum.take_if(|b| !b.done) {
            self.base.paid += b.to - b.now;
            self.landed += 1;
        }
        self.sum = None;
        self.base.later(HOLD, move |d| {
            d.body.to = 0.0;
            d.body.kick(-230.0);
            d.base.cue("boing");
            let head = Head::new(d, way, got);
            d.heads.push(head);
            d.neck.snap(0.0);
            d.base.later(0.16, |d| {
                (d.neck.to, d.neck.v) = (1.0, 5.0);
                d.base.cue("pop");
            });
        });
    }

    fn stand(&mut self, is: Pose, left: f32) {
        if self.pose.0 == Pose::Cheer && self.pose.1 > 1.0 && is != Pose::Cheer {
            return;
        }
        self.pose = (is, left);
        self.body.kick(if is == Pose::Cheer { -170.0 } else { -40.0 });
    }

    /// Into the big one at `x`, the `i`th.
    fn win(&mut self, x: f32, i: usize, got: i64) {
        self.base.hold(0.1);
        self.base.lean_out();
        self.wave = Some((x, 0.0));
        self.stand(Pose::Cheer, 9.0);
        self.base.later(0.02, move |d| {
            d.base.punch(30.0);
            d.trucks[i].beam = 1.0;
            d.sparks(x, FLOOR - 50.0);
        });
        self.base.later(0.12, move |d| {
            d.sum = Some(Sum { t: 0.0, to: got, now: 0, done: false, x, s: Spring::on(0.0, 1.0, 3.6, 0.42) });
            d.base.cue_at("win", 3.0);
            d.base.cue("rise");
        });
        for j in 0..self.trucks.len() {
            self.base.later(0.1 + j.abs_diff(i) as f32 * 0.045, move |d| {
                let t = &mut d.trucks[j];
                t.y.kick(-120.0);
                (t.lit, t.beam) = (1.2, 1.0);
                d.base.cue_at("honk", j as f32);
                d.toss(j, 2.0);
            });
        }
        self.base.later(0.55, |d| (0..d.trucks.len()).for_each(|j| d.toss(j, 1.0)));
    }

    fn sparks(&mut self, x: f32, y: f32) {
        self.base.bits.burst(Burst {
            n: 34.0,
            x,
            y,
            spread: 12.0,
            speed: (140.0, 620.0),
            angle: UP,
            cone: 1.25,
            colors: &[0xFFF1C4, 0xFFC71F, 0xFF8A3C, 0xFF5A34],
            size: (2.6, 5.4),
            life: (0.4, 1.0),
            g: 620.0,
            drag: 1.4,
            glow: 4.0,
            ..Burst::default()
        });
    }

    /// Hats fly out of a pickup.
    fn toss(&mut self, truck: usize, n: f32) {
        self.base.bits.burst(Burst {
            n,
            x: pocket_x(self.rows, truck),
            y: FLOOR - 40.0,
            spread: 14.0,
            speed: (560.0, 1000.0),
            angle: UP,
            cone: 0.24,
            art: &HATS,
            size: (0.5, 0.8),
            grow: 0.25,
            life: (1.6, 2.3),
            g: 1000.0,
            drag: 0.3,
            ..Burst::default()
        });
    }

    /// Only while a big one is really still in reach, near the end.
    fn reach(&self, h: &Head) -> bool {
        let left = self.rows.saturating_sub(h.strings());
        if h.strings() < 1 || left > 3 || h.pocket.is_some() {
            return false;
        }
        let to = self.rows.min(h.k - 1 + left.saturating_sub(1));
        self.pays[h.k - 1..=to].iter().any(|pays| *pays >= BIG)
    }

    fn tension(&mut self, dt: f32) {
        let lead = self.heads.iter().find(|h| self.reach(h)).map(|h| (h.at, h.k));
        let (to, speed) = if lead.is_some() { (1.0, 9.0) } else { (0.0, 5.0) };
        self.near = lerp(self.near, to, soon(speed, dt));
        self.base.slow = lerp(1.0, 0.46, self.near);
        if lead.is_some() && !self.tense {
            self.base.cue("drumroll");
        }
        self.tense = lead.is_some();
        let Some((at, k)) = lead else { return self.base.lean_out() };
        self.base.lean_in(0.17, at.x, (at.y + 40.0).min(600.0));
        // The big ones hear it coming: they rev.
        let t = self.base.t;
        for (truck, _) in self.trucks.iter_mut().zip(&self.pays).skip(k - 1).filter(|(_, pays)| **pays >= BIG) {
            truck.lit = truck.lit.max(0.5 + 0.4 * (t * 40.0).sin());
            truck.y.x += (t * 90.0).sin() * 0.5;
        }
    }

    fn count(&mut self, dt: f32) {
        let Some(b) = &mut self.sum else { return };
        b.t += dt;
        b.s.step(dt);
        if b.done || b.t <= 0.06 {
            return;
        }
        let k = clamp01((b.t - 0.06) / 1.05);
        let v = if k < 1.0 { (b.to as f64 * f64::from(k * 0.22 + k * k * 0.78)).round() as i64 } else { b.to };
        if v != b.now {
            let said = |v: i64| format!("+{}", count(v.max(1) as u64));
            let (before, now) = (said(b.now), said(v));
            let old = before.bytes().map(Some).chain(std::iter::repeat(None));
            for ((new, old), d) in now.bytes().zip(old).zip(&mut self.digits).skip(1) {
                if Some(new) != old {
                    d.x = d.x.max(0.45);
                }
            }
            self.base.paid += v - b.now;
            b.now = v;
            if (b.t * 18.0).floor() != ((b.t - dt) * 18.0).floor() {
                self.base.cue_at("tick", k);
            }
        }
        if k < 1.0 {
            return;
        }
        b.done = true;
        b.s.kick(8.0);
        self.landed += 1;
        self.base.cue("final");
        self.base.punch(26.0);
        self.base.shove(0.0, 70.0);
        for d in &mut self.digits {
            d.x = 1.0;
        }
        self.wave = Some((MID, 0.0));
        for j in 0..self.trucks.len() {
            self.trucks[j].y.kick(-140.0);
            self.trucks[j].lit = 1.4;
            self.toss(j, 2.0);
        }
    }

    /// Where its neck ends.
    fn neck_y() -> f32 {
        PLANK - 62.0
    }
}

impl Scene for Drop {
    fn base(&mut self) -> &mut Base<Drop> {
        &mut self.base
    }

    fn now(&self) -> &Base<Drop> {
        &self.base
    }

    fn moved(&mut self, dt: f32) {
        self.tension(dt);
        self.body.step(dt);
        self.neck.step(dt);
        if self.pose.1 > 0.0 {
            self.pose.1 -= dt;
            if self.pose.1 <= 0.0 {
                self.pose = (Pose::Stand, 0.0);
            }
        }
        let rests = self.body.x.abs() < 2.0 && self.body.v.abs() < 25.0;
        if self.pose.0 == Pose::Cheer && self.pose.1 > 1.0 && rests {
            self.body.kick(-170.0);
        }
        let fade = (-1.15 * dt).exp();
        for l in self.lit.iter_mut().flatten() {
            *l *= fade;
        }
        for s in self.dip.iter_mut().flatten() {
            s.step(dt);
        }
        let fade = (-(if self.sum.is_some() { 1.4 } else { 4.0 }) * dt).exp();
        for t in &mut self.trucks {
            t.y.step(dt);
            t.tag.step(dt);
            t.lit *= fade;
        }
        if let Some((_, t)) = &mut self.wave {
            *t += dt;
        }
        // What a head hits is not one of them.
        let mut heads = std::mem::take(&mut self.heads);
        for h in &mut heads {
            self.fall(h, dt);
        }
        heads.retain(|h| h.pocket.is_none_or(|i| h.inside < if self.pays[i] >= BIG { 30.0 } else { 0.95 }));
        self.heads = heads;
        self.notes.retain_mut(|n| {
            n.t += dt;
            n.t < if n.big { 1.1 } else { 0.75 }
        });
        for d in &mut self.digits {
            d.step(dt);
        }
        self.count(dt);
    }

    fn draw(&self, g: &mut Painter) {
        self.paint(g);
    }
}

#[cfg(test)]
impl Drop {
    fn shows(&self, round: &crate::wire::Round) {
        let last = self.heads.last().expect("the last one still lies there");
        assert_eq!(last.pocket, round.view.pocket);
        assert_eq!(self.pays.get(last.pocket.unwrap()).map(|p| p * round.bet), Some(round.won));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pickup_says_what_it_pays() {
        assert_eq!([24, 150, 100, 17000, 1000].map(plain), ["0.24", "1.5", "1", "170", "10"]);
    }
}
