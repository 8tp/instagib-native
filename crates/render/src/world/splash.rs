//! `src/game/water/splash.ts`: drops and spray. So many at most, which fly, fall and are gone.

use bytemuck::{Pod, Zeroable};

use crate::world::loops::Dice;

/// Seconds from one end of its life to the other are in `fade`, turned over.
#[derive(Clone, Copy, Default)]
struct Drop {
    at: [f32; 3],
    size: f32,
    speed: [f32; 3],
    /// 1 to 0.
    life: f32,
    fade: f32,
    mist: bool,
}

/// As the card gets it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Spray {
    /// w: size.
    pub at: [f32; 4],
    /// w: what is left of its life, below 0 for mist.
    pub speed: [f32; 4],
}

pub struct Splashes {
    drops: Vec<Drop>,
    next: usize,
}

/// One burst out of the surface.
#[derive(Clone, Copy)]
pub struct Burst {
    pub count: usize,
    pub up: f32,
    pub out: f32,
    pub spread: f32,
    /// What it takes along of whoever made it, along x and z.
    pub with: [f32; 2],
}

impl Splashes {
    pub fn new(most: usize) -> Splashes {
        Splashes { drops: vec![Drop::default(); most], next: 0 }
    }

    pub fn add(&mut self, at: [f32; 3], speed: [f32; 3], size: f32, seconds: f32, mist: bool) {
        self.drops[self.next] = Drop { at, size, speed, life: 1.0, fade: 1.0 / seconds, mist };
        self.next = (self.next + 1) % self.drops.len();
    }

    pub fn burst(&mut self, dice: &mut Dice, [x, y, z]: [f32; 3], b: Burst) {
        for _ in 0..b.count {
            let (sin, cos) = (dice.one() * std::f32::consts::TAU).sin_cos();
            let r = dice.one().sqrt();
            let k = 0.35 + dice.one() * 0.65;
            let out = b.out * (0.3 + r);
            let size = 0.022 + dice.one() * dice.one() * 0.075;
            let seconds = 0.5 + b.up * 0.13 * k + dice.one() * 0.2;
            let at = [x + cos * r * b.spread, y + 0.04, z + sin * r * b.spread];
            self.add(at, [cos * out + b.with[0] * k, b.up * k, sin * out + b.with[1] * k], size, seconds, false);
        }
    }

    /// `drip` hears where a drop came back down on the water.
    pub fn step(&mut self, dt: f32, level: f32, mut drip: impl FnMut([f32; 2])) {
        let drag = [0.5, 2.6].map(|k: f32| (-k * dt).exp());
        for d in self.drops.iter_mut().filter(|d| d.life > 0.0) {
            d.life -= dt * d.fade;
            let drag = drag[usize::from(d.mist)];
            d.speed = d.speed.map(|v| v * drag);
            d.speed[1] -= if d.mist { 1.6 } else { 15.0 } * dt;
            d.at = std::array::from_fn(|i| d.at[i] + d.speed[i] * dt);
            if !d.mist && d.speed[1] < 0.0 && d.at[1] < level {
                d.life = 0.0;
                if d.size > 0.05 {
                    drip([d.at[0], d.at[2]]);
                }
            }
        }
    }

    /// Those in the air.
    pub fn flying(&self, to: &mut Vec<Spray>) {
        to.clear();
        to.extend(self.drops.iter().filter(|d| d.life > 0.0).map(|d| Spray {
            at: [d.at[0], d.at[1], d.at[2], d.size],
            speed: [d.speed[0], d.speed[1], d.speed[2], if d.mist { -d.life } else { d.life }],
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_thrown_up_comes_down_and_makes_rings() {
        let mut s = Splashes::new(90);
        let burst = Burst { count: 60, up: 8.0, out: 1.0, spread: 0.3, with: [0.0; 2] };
        s.burst(&mut Dice(1), [0.0, 3.0, 0.0], burst);
        let (mut list, mut rings) = (Vec::new(), 0);
        s.flying(&mut list);
        assert_eq!(list.len(), 60);
        for _ in 0..240 {
            s.step(1.0 / 120.0, 3.0, |_| rings += 1);
        }
        s.flying(&mut list);
        assert!(list.is_empty() && rings > 0 && rings < 60, "{} {rings}", list.len());
    }
}
