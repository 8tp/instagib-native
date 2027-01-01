//! `src/game/water/lens.ts`: what runs off the lens when one comes up, faint and short. The middle of
//! the picture stays clear. And how far the shafts of light are there while one is under water.

use crate::world::loops::Dice;

pub const DROPS: usize = 26;

#[derive(Clone, Copy, Default)]
struct Drop {
    at: [f32; 2],
    size: f32,
    speed: f32,
    age: f32,
    life: f32,
}

#[derive(Default)]
pub struct Lens {
    drops: [Drop; DROPS],
    /// 0 to 1.
    pub shafts: f32,
    /// Without a graphics card a drop costs as much as the whole picture: there are none.
    bare: bool,
    under: bool,
}

impl Lens {
    pub fn new(bare: bool) -> Lens {
        Lens { bare, ..Lens::default() }
    }

    pub fn step(&mut self, dt: f32, under: bool, calm: bool, dice: &mut Dice) {
        let want = f32::from(u8::from(under && !calm));
        self.shafts += (want - self.shafts) * (1.0 - (-6.0 * dt).exp());
        if under {
            self.drops = Default::default();
        } else if self.under && !calm && !self.bare {
            self.drops = std::array::from_fn(|_| Drop {
                life: 0.35 + dice.one() * 0.65,
                at: [dice.one() * 2.0 - 1.0, dice.one() * 2.0 - 0.8],
                size: 0.008 + dice.one().powi(3) * 0.05,
                speed: 0.15 + dice.one() * 0.9,
                age: 0.0,
            });
        }
        self.under = under;
        for d in self.drops.iter_mut().filter(|d| d.age < d.life) {
            d.age += dt;
            d.at[1] -= d.speed * dt * (0.3 + d.age * 2.0);
        }
    }

    /// Where, how large and how strong, with the height of the picture from -1 to 1. Nothing when
    /// the lens is dry.
    pub fn wet(&self, aspect: f32) -> Option<[[f32; 4]; DROPS]> {
        let drop = |d: &Drop| {
            let left = if d.age < d.life { ((d.life - d.age) / (d.life * 0.6)).clamp(0.0, 1.0) } else { 0.0 };
            [d.at[0] * aspect, d.at[1], d.size, left * 0.8]
        };
        self.drops.iter().any(|d| d.age < d.life).then(|| self.drops.each_ref().map(drop))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_wet_for_a_second_after_coming_up_and_never_when_calm() {
        for calm in [false, true] {
            let (mut lens, mut dice) = (Lens::default(), Dice(3));
            lens.step(0.01, true, calm, &mut dice);
            assert!(lens.wet(1.6).is_none());
            lens.step(0.01, false, calm, &mut dice);
            assert_eq!(lens.wet(1.6).is_some(), !calm);
            for _ in 0..101 {
                lens.step(0.01, false, calm, &mut dice);
            }
            assert!(lens.wet(1.6).is_none() && lens.shafts < 0.01);
        }
    }
}
