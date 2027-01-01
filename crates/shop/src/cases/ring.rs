//! A ring of cards that turns around the robot: `Reel` of `src/screens/case/reel.ts`. The card in
//! front is the one at the mark. Where the ring stands comes from `spin.rs`; this only says where
//! that puts each card, and `card.rs` draws them.
//!
//! What was won is on one of them: until it has stopped, nothing marks it out.

use std::f32::consts::{PI, TAU};

use ig_items::Tier;

use super::deck::{Card, give_way};
use super::eye::{ROBOT, V3, add, mix, times};
use super::spring::{Dice, Spring, lerp, out3, part};

/// Cards on it, how far out they stand, and how wide one is, of its place.
pub const COUNT: usize = 16;
pub const RADIUS: f32 = 2.42;
const STEP: f32 = TAU / COUNT as f32;
pub const WIDE: f32 = RADIUS * STEP * 0.87;
pub const THICK: f32 = 0.06;
/// The middle of it.
const MIDDLE: V3 = [ROBOT[0], 2.05, ROBOT[2]];
/// The picture is so far over the middle of its card: the strip is under it.
pub const RISE: f32 = 0.045;
/// The card at the mark comes out of the ring so far, of the radius.
const LIFT: f32 = 0.066;
/// Of a picture's time: nearly all of it, so that nothing flickers.
const SHUTTER: f32 = 0.9;

/// Flies on its own.
#[derive(Clone, Copy, Debug)]
struct Loose {
    v: V3,
    spin: V3,
}

/// One card, as it is to be drawn.
#[derive(Clone, Copy, Debug)]
pub struct Slot {
    pub at: V3,
    /// Around its own side-to-side, its height, and its front.
    pub turn: V3,
    pub size: f32,
    /// How near to who looks on, to draw them over each other.
    pub deep: f32,
    /// How lit it is.
    pub shade: f32,
    /// What is on it. None: the thing has just left it.
    pub card: Option<Card>,
    /// The tier of what is or was on it.
    pub tier: Tier,
    /// So much has the whole board taken on the colour of the tier.
    pub tint: f32,
    index: i32,
    loose: Option<Loose>,
}

/// A card that is somebody's: so many places from where the ring lands.
#[derive(Clone, Copy, Debug)]
struct Won {
    at: i32,
    card: Card,
    /// Which of the sixteen it is, once the ring has landed.
    slot: Option<usize>,
    /// Seconds since the thing has left it.
    bare: Option<f32>,
    tint: Spring,
}

pub struct Ring {
    deck: Vec<Card>,
    wins: Vec<Won>,
    /// The ones beside it that give way: which card shows which.
    gives: Vec<(i32, usize)>,
    land: i32,
    /// Seconds since the others were blown away.
    free: Option<f32>,
    /// How far each is smeared along the ring, in metres.
    pub blur: f32,
    pub slots: [Slot; COUNT],
}

impl Ring {
    /// `deck`: what turns. `wins`: what was won, and how far from the landing it is.
    pub fn new(deck: Vec<Card>, wins: &[(i32, Card)], land: i32) -> Option<Ring> {
        let first = *deck.first()?;
        let none = Slot {
            at: MIDDLE,
            turn: [0.0; 3],
            size: 0.0,
            deep: 0.0,
            shade: 1.0,
            card: None,
            tier: first.tier,
            tint: 0.0,
            index: 0,
            loose: None,
        };
        let won =
            |&(at, card): &(i32, Card)| Won { at, card, slot: None, bare: None, tint: Spring::new(0.0, 3.2, 0.9) };
        let mut ring = Ring {
            deck,
            wins: wins.iter().map(won).collect(),
            gives: Vec::new(),
            land,
            free: None,
            blur: 0.0,
            slots: [none; COUNT],
        };
        for w in ring.wins.clone() {
            for s in [-1, 1] {
                let i = land + w.at + s;
                let at = ring.place(i);
                let other = give_way(&ring.deck, &w.card.id, at, ring.place(i + s));
                ring.gives.retain(|(had, _)| *had != i);
                ring.gives.push((i, other));
            }
        }
        Some(ring)
    }

    /// Where in the deck card `i` of the spin is.
    fn place(&self, i: i32) -> usize {
        let given = self.gives.iter().find(|(at, _)| *at == i);
        given.map_or_else(|| i.rem_euclid(self.deck.len() as i32) as usize, |(_, place)| *place)
    }

    /// What is on card `i` of the spin.
    fn card(&self, i: i32) -> Card {
        let won = self.wins.iter().find(|w| self.land + w.at == i);
        won.map_or_else(|| self.deck[self.place(i)], |w| w.card)
    }

    /// The front of the card at the mark, or so many places from it, where its picture is.
    pub fn mark(at: i32) -> V3 {
        let far = RADIUS * if at == 0 { 1.0 + LIFT } else { 1.0 } + THICK * WIDE;
        let (sin, cos) = (at as f32 * STEP).sin_cos();
        add(MIDDLE, [sin * far, RISE * 1.1 * WIDE, cos * far])
    }

    /// `t`: seconds since it began. `p`: where it stands now, in cards, and `went`: how far since
    /// the last picture, which took `dt`. `from`: where the cards come from. `focus`: how much the
    /// others step back for the one at the mark.
    pub fn turn(&mut self, (t, dt): (f32, f32), p: f32, went: f32, from: V3, focus: f32) {
        self.blur = (COUNT as f32 * 0.15).min(went.abs() * SHUTTER) * RADIUS * STEP;
        let calm = 1.0 / (1.0 + if dt > 0.0 { went.abs() / dt } else { 0.0 } / 2.5);
        for j in 0..COUNT {
            let i = j as i32 + COUNT as i32 * ((p - j as f32) / COUNT as f32).round() as i32;
            let off = i as f32 - p;
            let a = off * STEP;
            let near = (-(off / 0.62).powi(2)).exp();
            let r = RADIUS * (1.0 + LIFT * near * calm);
            let k = out3(part(t, 0.13 * (0.5 - a.sin() * 0.5), 0.5));
            let card = self.card(i);
            let place = add(MIDDLE, [a.sin() * r, (k * PI).sin() * 0.35, a.cos() * r]);
            self.slots[j] = Slot {
                at: mix(from, place, k),
                turn: [(1.0 - k) * 2.4, a, (1.0 - k) * -3.4],
                size: (0.25 + 0.75 * k) * (1.0 + 0.1 * near * calm),
                deep: a.cos() * r,
                shade: 1.0 - focus * 0.5 * (1.0 - near),
                card: Some(card),
                tier: card.tier,
                tint: 0.0,
                index: i,
                loose: None,
            };
        }
    }

    /// It has landed: everything but what was won is blown away.
    pub fn blow(&mut self, p: f32, dice: &mut Dice) {
        self.free = Some(0.0);
        for w in &mut self.wins {
            w.slot = self.slots.iter().position(|s| s.index == self.land + w.at);
        }
        for (j, s) in self.slots.iter_mut().enumerate() {
            if self.wins.iter().any(|w| w.slot == Some(j)) {
                continue;
            }
            let a = (s.index as f32 - p) * STEP;
            // Away to the sides, and not at whoever looks on.
            let out = 2.6 + dice.one() * 2.2;
            let z = a.cos() * out * 1.5 - a.cos() * out * 0.8;
            s.loose = Some(Loose {
                v: [a.sin() * out * 1.5, 1.2 + dice.one() * 2.6, z],
                spin: [dice.off() * 11.0, dice.off() * 9.0, dice.off() * 11.0],
            });
        }
    }

    /// What was won comes out of its card, which takes on the colour of the tier and is gone.
    pub fn release(&mut self, at: i32) {
        for w in self.wins.iter_mut().filter(|w| w.at == at) {
            w.bare = Some(0.0);
            w.tint.to = 1.0;
        }
    }

    /// From the landing on. `world`: the time of what flies.
    pub fn after(&mut self, dt: f32, world: f32) {
        let Some(free) = &mut self.free else { return };
        *free += world;
        let free = *free;
        self.blur = 0.0;
        for (j, s) in self.slots.iter_mut().enumerate() {
            if let Some(won) = self.wins.iter_mut().find(|w| w.slot == Some(j)) {
                won.tint.step(dt);
                if let Some(bare) = &mut won.bare {
                    *bare += dt;
                    s.card = None;
                }
                // To its place, whatever is left of its way.
                let k = 1.0 - (-14.0 * dt).exp();
                let a = won.at as f32 * STEP;
                let far = RADIUS * if won.at == 0 { 1.0 + LIFT } else { 1.0 };
                s.at = mix(s.at, add(MIDDLE, [a.sin() * far, 0.0, a.cos() * far]), k);
                s.turn[1] += (a - s.turn[1]) * k;
                s.deep = RADIUS * a.cos();
                s.shade = lerp(s.shade, 1.0, k);
                s.tint = won.tint.x;
                let shakes = 1.0 + 0.16 * (-9.0 * free).exp() * (free * 26.0).sin();
                let gone = part(won.bare.unwrap_or(0.0), 0.26, 0.26).powi(2);
                s.size = if won.at == 0 { 1.1 } else { 1.0 } * shakes * (1.0 - gone);
            } else if let Some(loose) = &mut s.loose {
                loose.v[1] -= 9.0 * world;
                s.at = add(s.at, times(loose.v, world));
                s.deep = s.at[2] - MIDDLE[2];
                s.turn = add(s.turn, times(loose.spin, world));
                s.size = 1.0 - part(free, 0.35, 0.45).powi(2);
            }
        }
    }

    /// The numbers of its cards, from the farthest to the nearest.
    pub fn order(&self) -> [usize; COUNT] {
        let mut all = std::array::from_fn(|i| i);
        all.sort_by(|a, b| self.slots[*a].deep.total_cmp(&self.slots[*b].deep));
        all
    }
}

/// Where the ones of "Open all" are on the ring, from the one at the mark: with others between them
/// as long as there is room in front, and from the left to the right as on the shelf.
pub fn place_in_ring(i: usize, n: usize) -> i32 {
    const RINGED: [i32; 15] = [0, -2, 2, 1, -1, 3, -3, 4, -4, 5, -5, 6, -6, 7, -7];
    let mut places = RINGED[..n.min(15)].to_vec();
    places.sort_unstable();
    places.get(i).copied().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cases::deck::{DECK, draw, tests::kind};
    use crate::cases::spin::{ALONE, Spin};

    fn hats(dice: &mut Dice) -> Vec<Card> {
        draw(&kind("hat"), DECK, dice)
    }

    #[test]
    fn what_was_won_stands_at_the_mark_when_it_stops() {
        let mut dice = Dice::from(11);
        for _ in 0..40 {
            let won = ig_items::item("hat.cap").unwrap();
            let spin = Spin::new(&ALONE, None, &mut || dice.roll());
            let mut ring = Ring::new(hats(&mut dice), &[(0, won)], spin.land).unwrap();
            let p = spin.at(spin.stop);
            ring.turn((spin.stop, 0.016), p, 0.0, MIDDLE, 1.0);
            let front = ring.order()[COUNT - 1];
            assert_eq!(ring.slots[front].card.unwrap().id, "hat.cap");
            // Nothing like it stands beside it, and no tier is moved for that.
            for side in [-1, 1] {
                assert_ne!(ring.card(spin.land + side).id, "hat.cap");
            }
            // Released, it goes, and its card with it.
            ring.blow(p, &mut dice);
            ring.release(0);
            (0..60).for_each(|_| ring.after(1.0 / 60.0, 1.0 / 60.0));
            assert!(ring.slots[front].card.is_none() && ring.slots.iter().all(|s| s.size < 0.01));
        }
    }

    #[test]
    fn all_that_were_opened_stand_in_order() {
        let at = |n| (0..n).map(|i| place_in_ring(i, n)).collect::<Vec<_>>();
        assert_eq!(at(3), [-2, 0, 2]);
        assert_eq!(at(5), [-2, -1, 0, 1, 2]);
        assert_eq!(at(12), [-5, -4, -3, -2, -1, 0, 1, 2, 3, 4, 5, 6]);
    }
}
