//! The ring of cards that turns around somebody, and the sight up to the one at its mark: that is always
//! before us. Where it stands comes from the battle's [`crate::battle::spin`]; this only shows it. The card
//! with the thing that comes out of the case is one of them: until it has stopped, nothing marks it out.
//! `screens/case/reel.ts`.

use std::f32::consts::TAU;
use std::rc::Rc;

use ig_items::Tier;
use ig_render::plaza::{Card, Flat, How, Kind};
use ig_render::{Mat4, joined, placed};

use super::tier_light;
use crate::world::paper::Paper;
use crate::world::space::{Chance, Eye, Pen, Spring, V3, add, cross, mixed, smooth, times, unit};

const COUNT: usize = 12;
const STEP: f32 = TAU / COUNT as f32;
/// Of a card, as part of its place on the ring, and how thick it is.
const SIDE: f32 = 0.87;
const THICK: f32 = 0.06;
/// Of a picture's time: nearly all of it, so that nothing flickers.
const SHUTTER: f32 = 0.9;
/// The picture, of the card, and so far over its middle.
const FACE: f32 = 0.86;
const RISE: f32 = 0.045;
/// Of the radius: so far the card at the mark comes out of the ring.
const LIFT: f32 = 0.066;

/// What is on a card, and where on its page.
#[derive(Clone, Debug)]
pub struct Face {
    pub id: Rc<str>,
    pub tier: Tier,
    pub cell: usize,
}

#[derive(Clone, Copy, Debug, Default)]
struct Slot {
    at: V3,
    /// Around y, then x, then z.
    turn: V3,
    size: f32,
    index: i32,
    /// On its page; None: nothing yet.
    cell: Option<usize>,
    strip: V3,
    /// How far it is before the middle, for the order they are drawn in.
    deep: f32,
    shade: f32,
    tint: f32,
    /// Blown away: how fast it goes and turns.
    loose: Option<(V3, V3)>,
}

#[derive(Debug)]
pub struct Reel {
    pub at: V3,
    /// Which way the mark is: 0 = towards +z.
    pub yaw: f32,
    pub radius: f32,
    board: V3,
    frame: V3,
    slots: [Slot; COUNT],
    /// What was won, once it is told, and since when the thing has left its card.
    won: Option<Face>,
    bare: Option<f32>,
    tint: Spring,
    deck: Rc<[Face]>,
    /// The place in the deck of card 0.
    from: usize,
    land: i32,
    /// The two beside it may be others, if they were the same.
    gives: [usize; 2],
    smear: f32,
    /// Since the others were blown away.
    free: Option<f32>,
    on: bool,
}

fn eased(k: f32) -> f32 {
    1.0 - (1.0 - k).powi(3)
}

impl Reel {
    pub fn new(kind: &Kind, radius: f32) -> Reel {
        Reel {
            at: [0.0; 3],
            yaw: 0.0,
            radius,
            board: kind.board,
            frame: kind.frame,
            slots: [Slot::default(); COUNT],
            won: None,
            bare: None,
            tint: Spring::new(0.0, 3.2, 0.9),
            deck: Rc::new([]),
            from: 0,
            land: 0,
            gives: [0; 2],
            smear: 0.0,
            free: None,
            on: false,
        }
    }

    /// Of a card, in metres.
    pub fn size(&self) -> f32 {
        self.radius * STEP * SIDE
    }

    pub fn hide(&mut self) {
        self.on = false;
    }

    /// It starts, with these cards from its place `from` on. `land`: the card that is the one that was won.
    pub fn begin(&mut self, deck: &Rc<[Face]>, from: usize, land: i32, won: Option<Face>) {
        (self.deck, self.from, self.land) = (deck.clone(), from, land);
        (self.won, self.bare, self.free, self.on) = (None, None, None, true);
        self.tint = Spring::new(0.0, 3.2, 0.9);
        self.slots.iter_mut().for_each(|s| s.loose = None);
        self.gives = [-1, 1].map(|side| self.place_of(land + side));
        if let Some(won) = won {
            self.tell(won);
        }
    }

    /// What was won has arrived.
    pub fn tell(&mut self, won: Face) {
        for (i, side) in [-1, 1].into_iter().enumerate() {
            self.gives[i] = give_way(&self.deck, &won.id, self.gives[i], self.place_of(self.land + 2 * side));
        }
        self.won = Some(won);
    }

    fn place_of(&self, i: i32) -> usize {
        (i + self.from as i32).rem_euclid(self.deck.len().max(1) as i32) as usize
    }

    /// Card `i`: where its picture is, and its strip.
    fn face(&self, i: i32) -> (Option<usize>, V3) {
        let face = match i - self.land {
            0 => self.won.as_ref(),
            -1 => self.deck.get(self.gives[0]),
            1 => self.deck.get(self.gives[1]),
            _ => self.deck.get(self.place_of(i)),
        };
        face.map_or((None, self.board), |f| (Some(f.cell), tier_light(f.tier)))
    }

    fn ahead(&self, far: f32) -> V3 {
        [self.at[0] + self.yaw.sin() * far, self.at[1], self.at[2] + self.yaw.cos() * far]
    }

    /// The front of the card at the mark, where its picture is.
    pub fn mark(&self) -> V3 {
        let p = self.ahead(self.radius * (1.0 + LIFT) + THICK * self.size());
        [p[0], p[1] + RISE * 1.1 * self.size(), p[2]]
    }

    /// How high a picture is there, one that is so much wider than high.
    pub fn picture(&self, wide: f32) -> f32 {
        self.size() * 1.1 * FACE * 0.96 / wide.max(1.0)
    }

    /// `t`: since it began; `p`: where it stands now, in cards; `went`: since the last picture; `from`:
    /// where the cards come from; `focus`: how much the others step back for the one at the mark.
    pub fn turn(&mut self, (t, dt): (f32, f32), p: f32, went: f32, from: V3, focus: f32) {
        self.smear = (COUNT as f32 * 0.15).min(went.abs() * SHUTTER) * self.radius * STEP;
        let calm = 1.0 / (1.0 + if dt > 0.0 { went.abs() / dt } else { 0.0 } / 2.5);
        for j in 0..COUNT {
            let i = j as i32 + COUNT as i32 * ((p - j as f32) / COUNT as f32).round() as i32;
            let (cell, strip) = self.face(i);
            let off = i as f32 - p;
            let a = off * STEP;
            let near = (-(off / 0.62).powi(2)).exp();
            let r = self.radius * (1.0 + LIFT * near * calm);
            let k = eased(((t - 0.13 * (0.5 - a.sin() * 0.5)) / 0.5).clamp(0.0, 1.0));
            let (sin, cos) = (a + self.yaw).sin_cos();
            let there = [self.at[0] + sin * r, self.at[1] + (k * TAU / 2.0).sin() * 0.35, self.at[2] + cos * r];
            self.slots[j] = Slot {
                at: mixed(from, there, k),
                turn: [(1.0 - k) * 2.4, a + self.yaw, (1.0 - k) * -3.4],
                size: (0.25 + 0.75 * k) * (1.0 + 0.1 * near * calm),
                index: i,
                cell,
                strip,
                deep: a.cos() * r,
                shade: 1.0 - focus * 0.5 * (1.0 - near),
                tint: 0.0,
                loose: None,
            };
        }
    }

    /// It has landed: everything but what was won is blown away.
    pub fn blow(&mut self, p: f32, power: f32, chance: &mut Chance) {
        self.free = Some(0.0);
        let (land, yaw) = (self.land, self.yaw);
        for s in self.slots.iter_mut().filter(|s| s.index != land) {
            let (sin, cos) = ((s.index as f32 - p) * STEP + yaw).sin_cos();
            // Away to the sides, and not at whoever looks on.
            let near = ((s.index as f32 - p) * STEP).cos();
            let out = chance.between(2.6, 4.8) * power;
            let up = chance.between(1.2, 3.8) * power;
            let vel = add([sin * out * 1.5, up, cos * out * 1.5], [yaw.sin(), 0.0, yaw.cos()], -near * out * 0.8);
            s.loose = Some((vel, [11.0, 9.0, 11.0].map(|v| (chance.next() - 0.5) * v)));
        }
    }

    /// The thing comes out of its card, which takes on the colour of its tier and is gone.
    pub fn release(&mut self) {
        if self.won.is_some() {
            self.bare = Some(0.0);
            self.tint.to = 1.0;
        }
    }

    /// From the landing on.
    pub fn after(&mut self, dt: f32) {
        let Some(free) = &mut self.free else { return };
        *free += dt;
        let free = *free;
        self.smear = 0.0;
        self.tint.step(dt);
        if let Some(bare) = &mut self.bare {
            *bare += dt;
        }
        let gone = |sec: f32, at: f32, lasts: f32| 1.0 - ((sec - at) / lasts).clamp(0.0, 1.0).powi(2);
        let (mark, yaw, at) = (self.ahead(self.radius * (1.0 + LIFT)), self.yaw, self.at);
        for s in &mut self.slots {
            if let Some((vel, spin)) = &mut s.loose {
                vel[1] -= 9.0 * dt;
                s.at = add(s.at, *vel, dt);
                s.turn = add(s.turn, *spin, dt);
                s.deep = (s.at[0] - at[0]) * yaw.sin() + (s.at[2] - at[2]) * yaw.cos();
                s.size = gone(free, 0.35, 0.45);
                continue;
            }
            // To its place, whatever is left of its way.
            let k = 1.0 - (-14.0 * dt).exp();
            s.at = mixed(s.at, mark, k);
            s.turn[1] += (yaw - s.turn[1]) * k;
            s.deep = self.radius;
            s.shade += (1.0 - s.shade) * k;
            s.tint = self.tint.x;
            let shakes = 1.0 + 0.16 * (-9.0 * free).exp() * (free * 26.0).sin();
            s.size = 1.1 * shakes * gone(self.bare.unwrap_or(-1.0), 0.26, 0.26);
        }
    }

    pub fn draw(&self, out: &mut Vec<Card>, paper: &Paper, page: u8) {
        if !self.on {
            return;
        }
        let mut order: [usize; COUNT] = std::array::from_fn(|i| i);
        order.sort_by(|a, b| self.slots[*a].deep.total_cmp(&self.slots[*b].deep));
        for s in order.map(|i| &self.slots[i]) {
            let own = self.free.is_some() && s.loose.is_none();
            let bare = own && self.bare.is_some();
            let cell = s.cell.filter(|c| !bare && paper.there(page, *c));
            let won = self.won.as_ref().filter(|_| own).map_or(self.board, |w| tier_light(w.tier));
            out.push(Card {
                at: standing(s.at, s.turn, s.size.max(1e-4)),
                page,
                picture: cell.map(Paper::whole),
                board: mixed(self.board, won, s.tint),
                light: s.shade,
                strip: s.strip,
                frame: self.frame,
                wide: self.size(),
                smear: self.smear,
                radius: self.radius,
            });
        }
    }
}

/// Turned around y first, then x, then z.
fn standing(at: V3, [x, y, z]: V3, size: f32) -> Mat4 {
    joined(
        &placed(at, [0.0, y, 0.0], 1.0),
        &joined(&placed([0.0; 3], [x, 0.0, 0.0], 1.0), &placed([0.0; 3], [0.0, 0.0, z], size)),
    )
}

/// What was won may stand beside its like: then that one gives way to another of the same tier, so that
/// what tiers stand there is still what was drawn. `at`: the place in the deck of the one beside it, `next`:
/// of the one after that. `giveWay` of `screens/case/deck.ts`.
fn give_way(deck: &[Face], won: &str, at: usize, next: usize) -> usize {
    let Some(here) = deck.get(at).filter(|c| *c.id == *won) else { return at };
    let other = |c: &Face| c.tier == here.tier && *c.id != *won && c.id != deck[next].id;
    let others: Vec<usize> = (0..deck.len()).filter(|i| other(&deck[*i])).collect();
    if others.is_empty() { at } else { others[at % others.len()] }
}

/// From the pieces of the case up to the foot of the card at the mark, and up over it.
#[derive(Debug)]
pub struct Sight {
    on: Spring,
}

impl Default for Sight {
    fn default() -> Sight {
        Sight { on: Spring::new(0.0, 3.0, 0.95) }
    }
}

impl Sight {
    pub fn show(&mut self, on: bool) {
        self.on.to = if on { 1.0 } else { 0.0 };
    }

    pub fn step(&mut self, out: &mut Vec<Flat>, eye: &Eye, (from, mark): (V3, V3), size: f32, color: V3, dt: f32) {
        let k = self.on.step(dt);
        if k <= 0.01 {
            return;
        }
        let color = times(color, 1.1 * k);
        let foot = [mark[0], mark[1] - size * 0.6, mark[2]];
        let top = [mark[0], mark[1] + size * (1.2 * k.clamp(0.0, 1.0) - 0.6), mark[2]];
        line(out, eye, [from, foot], 0.045, color);
        line(out, eye, [foot, top], 0.034, color);
    }
}

/// A line of light that faces us: brightest in its middle.
fn line(out: &mut Vec<Flat>, eye: &Eye, [a, b]: [V3; 2], half: f32, color: V3) {
    const ACROSS: [[f32; 2]; 8] =
        [[0.0, 0.0], [0.32, 0.1], [0.43, 0.35], [0.47, 1.0], [0.53, 1.0], [0.57, 0.35], [0.68, 0.1], [1.0, 0.0]];
    let side = times(unit(cross(add(b, a, -1.0), add(eye.at, a, -1.0))), half);
    let pen = Pen::plain(How::Light, 3);
    for two in ACROSS.windows(2) {
        let [(p, l), (q, m)] = [two[0], two[1]].map(|[x, light]| (times(side, x * 2.0 - 1.0), times(color, light)));
        let ends = [(add(a, p, 1.0), l), (add(a, q, 1.0), m), (add(b, q, 1.0), m), (add(b, p, 1.0), l)];
        pen.blend(out, ends);
    }
}

/// How much the others step back, this long after every card counts.
pub fn focus(sec: f32) -> f32 {
    smooth((sec / 0.5).clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_like_of_what_was_won_gives_way() {
        let face = |(cell, id): (usize, &str)| Face {
            id: id.into(),
            tier: if id == "x" { Tier::Rare } else { Tier::Common },
            cell,
        };
        let deck: Vec<Face> = ["a", "b", "x", "c", "a", "d"].into_iter().enumerate().map(face).collect();
        assert_eq!(give_way(&deck, "b", 0, 5), 0, "another one may stay");
        // Of a, b, c and d: not itself, and not the one after it.
        assert_eq!(give_way(&deck, "a", 4, 5), [1, 3][4 % 2]);
        assert_eq!(give_way(&deck, "x", 2, 3), 2, "the only one of its tier stays");
    }
}
