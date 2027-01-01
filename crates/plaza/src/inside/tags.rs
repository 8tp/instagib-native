//! The names over people. In a match one may hide them or see only those near by; here everybody has one,
//! our own robots, too, and we while we stand there with somebody.

use aim_ui::prelude::*;
use ig_items::{Loadout, Slot};
use ig_shell::names::{NameFont, font_of};
use ig_sim::constants::PLAYER_HEIGHT;
use ig_sim::{Aabb, Vec3, body_in_sight};

use super::Inside;
use super::signs::Lens;
use crate::cars::Cars;
use crate::lot::Lot;
use crate::pages::known::color_of;
use crate::seam::{Body, Drawn, Frame};
use crate::tables::{Market, tables};
use crate::view::cover::Cover;

/// Seconds between two looks who is behind a wall, and at what they wear.
const LOOK: f64 = 0.1;
/// Metres from the head to the tip of the pointer, and how high the letters are.
const ABOVE: f64 = 0.24;
const LETTER: f64 = 0.22;
/// Close by it stops growing, so that it never covers what stands before us: of the page's height.
const MOST: f64 = 19.0 / 810.0;
/// Half as wide, from and to which height: what of somebody who stands there hides a name behind them.
const BODY: [[f64; 3]; 2] = [[0.24, 0.0, 1.42], [0.14, 1.42, 1.74]];
/// The pointer of one of ours without a dye.
const PLAIN: u32 = 0xC9_CED6;

/// Who it is, among those who are drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Whose {
    Me,
    Other(usize),
    Left(usize),
    Ours(usize),
}

#[derive(Clone, Debug)]
pub struct Tag {
    from: Whose,
    id: String,
    pub name: String,
    pub bot: bool,
    pub ink: Option<Color>,
    pub pointer: Color,
    pub font: Option<&'static NameFont>,
}

/// One that is to be seen now: whose, where its pointer ends on the page, and the height of its letters.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub tag: usize,
    pub at: Vec2,
    pub letter: f32,
    /// Metres ahead.
    pub far: f64,
}

/// Of this picture.
#[derive(Clone, Debug, Default)]
pub struct Tags {
    pub all: Vec<Tag>,
    /// The nearest first.
    pub spots: Vec<Spot>,
    /// Everybody who may stand before a name.
    bodies: Vec<(Whose, Aabb)>,
    /// The signs over the cars of the market.
    signs: Vec<Aabb>,
    pub lens: Lens,
    cover: Cover,
    wait: f64,
}

/// `name`: with "BOT " before it, it is one of the server's.
fn tag(from: Whose, id: &str, name: &str, looks: &Loadout) -> Tag {
    let color = |slot, key| {
        let item = ig_items::item(&looks.get(slot)?.id).filter(|i| i.slot == slot && !i.free)?;
        Color::parse(item.look.get(key)?.as_str()?)
    };
    let short = name.strip_prefix("BOT ");
    Tag {
        from,
        id: id.into(),
        name: short.unwrap_or(name).into(),
        bot: short.is_some(),
        ink: color(Slot::NameColor, "color"),
        pointer: color(Slot::Dye, "a").unwrap_or_else(|| color_of(name, looks)),
        font: font_of(looks),
    }
}

fn ours(i: usize) -> Option<Tag> {
    use serde::Deserialize;
    let r = tables().places.residents.get(i)?;
    let looks = Loadout::deserialize(&r.looks).unwrap_or_default();
    let dyed = looks.get(Slot::Dye).is_some();
    let tag = tag(Whose::Ours(i), &r.name, &r.name, &looks);
    Some(Tag { bot: true, pointer: if dyed { tag.pointer } else { Color::hex(PLAIN) }, ..tag })
}

/// The sign over the car on each spot of the market, which is no wall.
fn signs(cars: &Cars) -> impl Iterator<Item = Aabb> {
    let Market { spots, show, signs, .. } = &tables().market;
    let sign = &show.sign;
    let (w, h) = (f64::from(sign.w) / 2.0, f64::from(sign.h) / 2.0);
    spots.iter().enumerate().map(move |(i, s)| {
        let behind = cars.cars.get(&i).and_then(|c| signs.get(&c.car)).copied().unwrap_or(1.0);
        let (y, z) = (f64::from(sign.y), s.z - s.nose * f64::from(behind));
        Aabb::from_six([s.x - w, y - h, z - 0.045, s.x + w, y + h, z + 0.045])
    })
}

impl Tags {
    fn body<'a>(tag: &Tag, f: &Frame, out: &'a Drawn) -> Option<&'a Body> {
        match tag.from {
            Whose::Me => out.me.as_ref(),
            Whose::Other(i) => out.others.get(i).filter(|_| f.others.get(i).is_some_and(|o| o.id == tag.id)),
            Whose::Left(i) => out.left.get(i).filter(|l| l.id == tag.id).map(|l| &l.body),
            Whose::Ours(_) => None,
        }
    }

    /// Where each is on this picture.
    fn place(&mut self, f: &Frame, out: &Drawn) {
        let lens = Lens { shot: out.shot, size: f.size };
        self.lens = lens;
        self.spots.clear();
        for (i, tag) in self.all.iter().enumerate() {
            let feet = match tag.from {
                Whose::Ours(i) => out.residents.get(i).filter(|r| r.shown).map(|r| r.feet),
                _ => Tags::body(tag, f, out).filter(|b| b.shown && b.plate).map(|b| b.feet),
            };
            let Some(feet) = feet else { continue };
            let Some((at, far, metre)) = lens.size_at(feet, PLAYER_HEIGHT + ABOVE) else { continue };
            let letter = (LETTER * metre).min(MOST * f.size[1]);
            let letter = if letter < 7.0 { letter } else { letter.round() };
            if at[0] >= 0.0 && f64::from(at[0]) <= f.size[0] {
                self.spots.push(Spot { tag: i, at: vec2(at[0], at[1]), letter: letter as f32, far });
            }
        }
        self.spots.sort_unstable_by(|a, b| a.far.total_cmp(&b.far));
        self.bodies.clear();
        if self.spots.is_empty() {
            return;
        }
        let mut stands = |who, [x, y, z]: Vec3| {
            let part = |[r, from, to]: [f64; 3]| Aabb::from_six([x - r, y + from, z - r, x + r, y + to, z + r]);
            self.bodies.extend(BODY.map(|b| (who, part(b))));
        };
        let mut body = |who, b: &Body| {
            if b.shown && !b.pose.is_some_and(|(p, _)| p.sits()) {
                stands(who, b.feet);
            }
        };
        out.me.iter().for_each(|b| body(Whose::Me, b));
        out.others.iter().enumerate().for_each(|(i, b)| body(Whose::Other(i), b));
        out.left.iter().enumerate().for_each(|(i, l)| body(Whose::Left(i), &l.body));
        let ours = out.residents.iter().enumerate().filter(|(_, r)| r.shown);
        ours.for_each(|(i, r)| stands(Whose::Ours(i), r.feet));
    }

    /// The parts of that of somebody's name which nothing hides.
    pub fn open(&mut self, spot: &Spot, whole: Rect, lot: &Lot) -> &[Rect] {
        let from = self.all[spot.tag].from;
        let others = self.bodies.iter().filter(|b| b.0 != from).map(|b| &b.1);
        self.cover.open(&self.lens, (whole, spot.far), lot.shown().chain(&self.signs).chain(others))
    }
}

impl Inside {
    /// After everybody's place is known.
    pub(super) fn tags(&mut self, f: &Frame, out: &Drawn) {
        self.tags.wait -= f.dt;
        if self.tags.wait <= 0.0 {
            self.tags.wait = LOOK;
            let all = self.named(f, out);
            self.tags.all = all;
            self.tags.signs.clear();
            self.tags.signs.extend(signs(&self.cars));
        }
        self.tags.place(f, out);
    }

    fn named(&self, f: &Frame, out: &Drawn) -> Vec<Tag> {
        let Some(boxes) = self.ground.as_ref().map(|g| &g.lot.boxes) else { return Vec::new() };
        let eye = out.shot.at;
        let seen = |feet: Vec3| body_in_sight(eye, feet, boxes);
        let person = |from, id: &str, feet| {
            let p = self.talk.people.get(id).filter(|_| seen(feet))?;
            Some(tag(from, id, &p.name, p.looks.as_ref().unwrap_or(&Loadout::default())))
        };
        let me = out.me.filter(|m| m.plate).and_then(|_| {
            let p = self.talk.people.get(&self.me)?;
            Some(tag(Whose::Me, &self.me, &p.name, p.looks.as_ref().unwrap_or(&Loadout::default())))
        });
        let others = f.others.iter().zip(&out.others).enumerate();
        let others = others.filter_map(|(i, (o, b))| person(Whose::Other(i), o.id, b.feet));
        let left = out.left.iter().enumerate().filter(|(_, l)| seen(l.body.feet));
        let left =
            left.map(|(i, l)| tag(Whose::Left(i), &l.id, &l.name, l.looks.as_ref().unwrap_or(&Loadout::default())));
        let locals = out.residents.iter().enumerate().filter(|(_, r)| r.shown && seen(r.feet));
        me.into_iter().chain(others).chain(left).chain(locals.filter_map(|(i, _)| ours(i))).collect()
    }
}
