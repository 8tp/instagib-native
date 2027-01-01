//! What flies over the page itself and not in the street: sparks, and coins on their way to a case.
//! `src/juice/canvas.ts`, `coins.ts`.

use std::f32::consts::TAU;

use aim_ui::draw::Painter;
use aim_ui::prelude::*;
use ig_shell::kit::COIN;

use super::spring::Dice;

struct Spark {
    at: Vec2,
    v: Vec2,
    age: f32,
    life: f32,
    size: f32,
    color: Color,
}

/// Coins on their way: out of the counter in a fan, over, and into the case one by one.
struct Coins {
    from: Vec2,
    to: Vec2,
    /// To which side each goes, and how far up.
    ways: Vec<(f32, f32, f32)>,
    t: f32,
    landed: usize,
}

#[derive(Default)]
pub struct Sparks {
    all: Vec<Spark>,
    coins: Option<Coins>,
}

/// 3 to 12 coins: 100 are 7, 400 are 9.
fn count(amount: u64) -> usize {
    (3.0 + 2.2 * (amount.max(1) as f64 / 10.0).ln() * 0.78).round().clamp(3.0, 12.0) as usize
}

impl Coins {
    /// How long one flies, and how long after the one before it.
    fn pace(&self) -> (f32, f32) {
        let fly = (0.4 + (self.to - self.from).length() / 5200.0).min(0.56);
        (fly, 0.055_f32.min((0.88 - fly) / (self.ways.len().max(2) - 1) as f32))
    }

    fn at(&self, i: usize, t: f32) -> Vec2 {
        let (a, b, (side, out, up)) = (self.from, self.to, self.ways[i]);
        let k = t * (0.62 + 0.38 * t * t);
        let u = 1.0 - k;
        let c = vec2(a.x + side * out, (a.y - up).max(a.y.min(30.0)));
        let d = vec2(b.x + (a.x - b.x) * 0.16 + side * 24.0, b.y + if b.y < a.y { 70.0 } else { -110.0 });
        a * (u * u * u) + c * (3.0 * u * u * k) + d * (3.0 * u * k * k) + b * (k * k * k)
    }
}

impl Sparks {
    pub fn emit(&mut self, n: usize, at: Vec2, power: f32, colors: &[Color], dice: &mut Dice) {
        for _ in 0..n {
            let (s, c) = (dice.one() * TAU).sin_cos();
            self.all.push(Spark {
                at,
                v: vec2(c, s) * ((160.0 + 460.0 * dice.one()) * power),
                age: 0.0,
                life: 0.2 + 0.3 * dice.one(),
                size: 2.0 + 1.8 * dice.one(),
                color: dice.pick(colors),
            });
        }
    }

    pub fn pay(&mut self, amount: u64, from: Vec2, to: Vec2, dice: &mut Dice) {
        let way = |i| {
            let side = if i % 2 == 1 { 1.0 } else { -1.0 } * (0.35 + 0.65 * dice.one());
            (side, 50.0 + dice.one() * 70.0, 60.0 + dice.one() * 80.0 + ((to - from).length() * 0.12).min(120.0))
        };
        let ways = (0..count(amount.min(260))).map(way).collect();
        self.coins = Some(Coins { from, to, ways, t: 0.0, landed: 0 });
    }

    pub fn paying(&self) -> bool {
        self.coins.is_some()
    }

    pub fn clear(&mut self) {
        *self = Sparks::default();
    }

    /// Which coins arrived: each is called with its number, and with whether it is the last.
    pub fn step(&mut self, dt: f32, dice: &mut Dice, mut landed: impl FnMut(usize, bool)) {
        let slower = (-3.6 * dt).exp();
        for s in &mut self.all {
            s.age += dt;
            s.v = s.v * slower;
            s.at += s.v * dt;
        }
        self.all.retain(|s| s.age < s.life);
        let Some(c) = &mut self.coins else { return };
        c.t += dt;
        let (fly, gap) = c.pace();
        let mut came = Vec::new();
        while c.landed < c.ways.len() && c.t >= fly + gap * c.landed as f32 {
            c.landed += 1;
            landed(c.landed - 1, c.landed == c.ways.len());
            came.push(c.to);
        }
        if c.landed == c.ways.len() {
            self.coins = None;
        }
        for at in came {
            self.emit(3, at, 0.35, &[Color::hex(0xFFD95C), Color::hex(0xFFF3D6), Color::hex(0xFFC71F)], dice);
        }
    }

    pub fn show(&self, p: &mut Painter) {
        for s in &self.all {
            let k = s.age / s.life;
            let speed = s.v.length().max(1.0);
            let long = (speed * 0.045).min(34.0) * (1.0 - k);
            p.line(s.at, s.at - s.v * (long / speed), s.size, s.color.fade(1.0 - k * k));
        }
        let Some(c) = &self.coins else { return };
        let (fly, gap) = c.pace();
        for i in c.landed..c.ways.len() {
            let k = (c.t - i as f32 * gap) / fly;
            if !(0.0..1.0).contains(&k) {
                continue;
            }
            let size = 29.0 * (0.35 + k * 5.0).min(1.0) * if k > 0.86 { 1.0 - (k - 0.86) * 2.0 } else { 1.0 };
            let at = c.at(i, k);
            p.icon(COIN, rect(at.x - size * 0.6, at.y - size * 0.6, size * 1.2, size * 1.2), Color::WHITE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_coin_arrives_once() {
        let mut dice = Dice::from(4);
        let mut s = Sparks::default();
        s.pay(400, vec2(1300.0, 50.0), vec2(1080.0, 560.0), &mut dice);
        let mut came = Vec::new();
        for _ in 0..80 {
            s.step(1.0 / 60.0, &mut dice, |i, last| came.push((i, last)));
        }
        assert_eq!(came.len(), count(260));
        assert!(came.iter().enumerate().all(|(n, (i, last))| n == *i && *last == (n + 1 == came.len())));
        assert!(!s.paying());
    }
}
