//! Coins on their way from what was collected to the others, up in the corner: out in a fan, over,
//! and in one by one, each a step higher. `flyCoins` in `src/juice/coins.ts`. The amount is the
//! server's: the number in the corner is asked for when the first one lands.

use aim_ui::prelude::*;
use ig_shell::Cx;
use ig_shell::kit::Room;

use super::letters::paid;
use crate::parts::COIN;

/// From the first one out to the last one in, in seconds.
const ALL: f32 = 0.88;

pub struct Flight {
    begun: f64,
    coins: u32,
    landed: u32,
    calm: bool,
}

/// 3 to 12 coins: 10 are 3, 50 are 5, 180 are 8, 1000 and more are 12.
fn count(amount: u64) -> u32 {
    (3.0 + 2.2 * (amount.max(1) as f64 / 10.0).ln() * 0.78).round().clamp(3.0, 12.0) as u32
}

/// How long one flies, and how long after the one before it.
fn pace(coins: u32, far: f32) -> (f32, f32) {
    let fly = (0.4 + far / 5200.0).min(0.56);
    (fly, 0.055_f32.min((ALL - fly) / (coins.max(2) - 1) as f32))
}

/// Something like chance, always the same for the same coin.
fn chance(n: u32) -> f32 {
    ((n as f32 * 12.9898).sin() * 43_758.547).rem_euclid(1.0)
}

impl Flight {
    pub fn new(cx: &Cx, amount: u64) -> Flight {
        Flight { begun: cx.now, coins: count(amount), landed: 0, calm: cx.calm }
    }

    pub fn step(&mut self, cx: &mut Cx) {
        if self.calm {
            if self.landed == 0 {
                self.landed = self.coins;
                paid(cx);
            }
            return;
        }
        // Near enough to the way each one really takes.
        let (fly, gap) = pace(self.coins, 700.0);
        while self.landed < self.coins && cx.now >= self.begun + f64::from(fly + gap * self.landed as f32) {
            if self.landed == 0 {
                paid(cx);
            }
            cx.sound_of("coinIn", self.landed as f32);
            self.landed += 1;
        }
    }

    /// False when all have landed.
    pub fn show(&self, ui: &mut Ui, at: Room, now: f64) -> bool {
        if self.landed >= self.coins {
            return false;
        }
        let Some(from) = ui.rect_of(Id::global("letter-coins")) else { return true };
        let a = vec2(from.x + from.w / 2.0, from.y + from.h / 2.0);
        let b = vec2(at.w - at.edge - 130.0, 51.0);
        let (fly, gap) = pace(self.coins, 700.0);
        let gone = (now - self.begun) as f32;
        ui.keep_animating();
        ui.float("coins-fly", Level::Toast, Place::Window, false, |ui| {
            for i in 0..self.coins {
                let t = (gone - i as f32 * gap) / fly;
                if !(0.0..1.0).contains(&t) {
                    continue;
                }
                let p = way(a, b, i, t);
                let size = 29.0;
                row().key(i).at(p.x - size / 2.0, p.y - size / 2.0).show(ui, |ui| {
                    icon(COIN, size).color(Color::WHITE).show(ui);
                });
            }
        });
        true
    }
}

fn way(a: Vec2, b: Vec2, i: u32, t: f32) -> Vec2 {
    let k = t * (0.62 + 0.38 * t * t);
    let side = if i % 2 == 1 { 1.0 } else { -1.0 } * (0.35 + 0.65 * chance(i));
    let far = vec2(b.x - a.x, b.y - a.y).length();
    let up = 60.0 + chance(i + 40) * 80.0 + (far * 0.12).min(120.0);
    let c = vec2(a.x + side * (50.0 + chance(i + 80) * 70.0), (a.y - up).max(a.y.min(30.0)));
    let d = vec2(b.x + (a.x - b.x) * 0.16 + side * 24.0, b.y + if b.y < a.y { 70.0 } else { -110.0 });
    let u = 1.0 - k;
    a * (u * u * u) + c * (3.0 * u * u * k) + d * (3.0 * u * k * k) + b * (k * k * k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn more_coins_for_more() {
        assert_eq!([10, 50, 180, 1000, 1_000_000].map(count), [3, 6, 8, 11, 12]);
        let (fly, gap) = pace(12, 700.0);
        assert!(fly + gap * 11.0 <= ALL + 1e-4);
        let (a, b) = (vec2(500.0, 500.0), vec2(1300.0, 50.0));
        assert_eq!((way(a, b, 3, 0.0), way(a, b, 3, 1.0)), (a, b));
    }
}
