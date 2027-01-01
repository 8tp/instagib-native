//! What stands on each spot of the market, put together from what the server says: somebody's car with their
//! things on it, or a car of the house with one thing from the Market. And its signs: the one over the car,
//! the tags on its tail, and from afar a picture of what stands in it. `hub/booth.ts` and `hub/boards.ts`.

use std::rc::Rc;
use std::sync::OnceLock;

use aim_ui::prelude::*;
use ig_items::{Loadout, Slot, Tier};
use ig_render::Mat4;
use ig_render::plaza::{Flat, How, Sheet};
use ig_shell::kit::words;
use ig_shell::names;

use super::paper::{BOOTHS, Paper, What, cut, picture, written};
use super::space::{Cut, Pen, point};
use crate::cars::Cars;
use crate::here::Here;
use crate::pages::bits::COIN;
use crate::pages::card::emblem;
use crate::pages::known::{INK, TOMATO};
use crate::tables::{Market, tables};
use crate::wire::{ForSale, Who};
use crate::words::number;

/// Pixels of a spot: the board, three tags below it, three pictures below those.
const SIZE: [f32; 2] = [512.0, 426.0];
const BOARD: f32 = 157.0;
const TAG: f32 = 99.0;
/// Spots of a page, in two rows.
const OF_PAGE: usize = 4;
const PAGE: [f32; 2] = [SIZE[0] * 2.0, SIZE[1] * 2.0];
/// Held down a little, or paper shines at night.
const SHADE: [f32; 4] = [0.86, 0.86, 0.86, 1.0];

const PAPER: Color = Color::hex(0xFBF0DC);
const YELLOW: Color = Color::hex(0xFFC71F);

/// The sign over a car of the house, and the colours its robots would have.
const HOUSE: &str = "MARKET";
const QUIET: [&str; 4] = ["#8fa3b8", "#b59a78", "#8aa58c", "#a88f9f"];

/// A thing that stands in a trunk.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub uid: String,
    pub id: String,
    pub slot: Option<Slot>,
    pub look: ig_items::Look,
    pub tier: Tier,
    pub price: i64,
}

impl Shown {
    fn of(s: &ForSale) -> Shown {
        let i = &s.item;
        Shown { uid: i.uid.clone(), id: i.def.clone(), slot: i.slot(), look: i.look(), tier: s.tier, price: s.price }
    }
}

/// What a spot of the market shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Booth {
    /// None: nobody's, a car of the house.
    pub who: Option<Who>,
    /// By the server's clock: when it was parked.
    pub at: f64,
    pub car: String,
    /// On its sign.
    pub name: String,
    /// The robot's colour without a dye.
    pub plain: String,
    pub looks: Loadout,
    /// How many are for sale. 0: no number on the sign.
    pub sale: u32,
    /// Three at most. One alone stands in the middle.
    pub show: Vec<Shown>,
}

impl Booth {
    /// It looks the same, whenever it came.
    pub fn same(&self, b: &Booth) -> bool {
        (self.sale, &self.who, &self.car, &self.name) == (b.sale, &b.who, &b.car, &b.name)
            && (&self.plain, &self.show, &self.looks) == (&b.plain, &b.show, &b.looks)
    }
}

/// Somebody whose car is here: their name, the colour they have without a dye, and what they wear.
pub type Owner = (String, String, Loadout);

/// Of every spot, in their order. A car whose owner is not known yet waits.
pub fn booths_of(cars: &Cars, here: &Here, owner: impl Fn(&str) -> Option<Owner>) -> Vec<Booth> {
    let t = tables();
    let booth = |place: usize| {
        let most = t.cars.show;
        if let Some(car) = cars.cars.get(&place)
            && let Some((name, plain, looks)) = owner(&car.who)
        {
            let show = car.show.iter().take(most).map(Shown::of).collect();
            let (who, car, sale, at) = (Some(car.who.clone()), car.car.clone(), car.sale, car.at);
            return Booth { who, at, car, name, plain, looks, sale, show };
        }
        let stall = here.stalls.iter().find(|s| s.place == place);
        Booth {
            who: None,
            at: f64::NEG_INFINITY,
            car: t.first_car.clone(),
            name: HOUSE.into(),
            plain: QUIET[place % QUIET.len()].into(),
            looks: Loadout::default(),
            sale: 0,
            show: stall.iter().map(|s| Shown::of(&s.thing)).collect(),
        }
    };
    (0..t.market.spots.len()).map(booth).collect()
}

/// Which of the three places a thing stands on.
pub fn place_of(i: usize, of: usize) -> usize {
    match of {
        1 => 1,
        2 => i * 2,
        _ => i,
    }
}

// --- where they hang

fn page_of(spot: usize) -> (u8, Rect) {
    let n = spot % OF_PAGE;
    let at = rect((n % 2) as f32 * SIZE[0], (n / 2) as f32 * SIZE[1], SIZE[0], SIZE[1]);
    (BOOTHS + (spot / OF_PAGE) as u8, at)
}

pub fn put(paper: &mut Paper, spot: usize, booth: &Rc<Booth>) {
    let (page, at) = page_of(spot);
    paper.put(page, spot % OF_PAGE, at, PAGE, What::Booth(booth.clone()));
}

/// The signs of a spot where its car is now. `flat`: which of the three places show a picture.
pub fn hang(out: &mut Vec<Flat>, spot: usize, booth: &Booth, car: &Mat4, flat: impl Fn(usize) -> bool) {
    let Market { show, signs, .. } = &tables().market;
    let (page, on) = page_of(spot);
    let pen = Pen { sheet: Sheet::Page(page), how: How::Cut, order: 0 };
    let part = |x: f32, y: f32, w: f32, h: f32| -> Cut { cut(rect(on.x + x, on.y + y, w, h), PAGE, 1.0) };
    let mut quad = |x: f32, y: f32, [w, h]: [f32; 2], z: f32, turned: f32, cut: Cut| {
        let corner = |a: f32, b: f32| point(car, [x + turned * a * w / 2.0, y + b * h / 2.0, z]);
        pen.quad(out, [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)], cut, SHADE);
    };
    let (sign, tag) = (&show.sign, &show.tag);
    let over = signs.get(&booth.car).copied().unwrap_or(1.0);
    let board = part(0.0, 0.0, SIZE[0], BOARD);
    quad(0.0, sign.y, [sign.w, sign.h], over + 0.045, 1.0, board);
    quad(0.0, sign.y, [sign.w, sign.h], over - 0.045, -1.0, board);
    let wide = SIZE[0] / 3.0;
    for i in 0..booth.show.len() {
        let n = place_of(i, booth.show.len());
        let (x, left) = (show.x[n], n as f32 * wide);
        quad(x, tag.y, [tag.w, tag.h], tag.z, 1.0, part(left, BOARD, wide, TAG));
        if flat(n) {
            let under = BOARD + TAG;
            quad(x, show.y + 0.48, [0.84; 2], show.z, 1.0, part(left, under, wide, SIZE[1] - under));
        }
    }
}

// --- what is on them

/// A star with so many points, its middle at 0, 0.
fn star(points: u32, [out, inner]: [f32; 2]) -> Path {
    Path::polygon((0..points * 2).map(|i| {
        let a = i as f32 / points as f32 * std::f32::consts::PI;
        vec2(a.cos(), a.sin()) * if i % 2 == 1 { inner } else { out }
    }))
}

/// True: a picture is missing.
pub fn paint(p: &mut Painter, b: &Booth, at: Vec2, k: f32) -> bool {
    static STARS: OnceLock<[Path; 2]> = OnceLock::new();
    let burst = &STARS.get_or_init(|| [star(14, [45.0, 37.0]), star(14, [22.5, 18.5])])[usize::from(k < 1.0)];
    let on = |x: f32, y: f32, w: f32, h: f32| rect(at.x + x * k, at.y + y * k, w * k, h * k);
    p.fill(on(0.0, 0.0, SIZE[0], BOARD), PAPER);
    p.fill(on(0.0, 0.0, SIZE[0], 8.0), TOMATO);
    p.fill(on(0.0, BOARD - 8.0, SIZE[0], 8.0), TOMATO);
    // The emblem at one end, how many at the other, the name between.
    let sign = b.looks.get(Slot::Emblem).and_then(|l| emblem(&l.id));
    if let Some(sign) = sign {
        p.icon(sign, on(20.0, 30.0, 97.0, 97.0), INK);
    }
    if b.sale > 0 {
        let middle = on(SIZE[0] - 59.0, BOARD / 2.0, 0.0, 0.0);
        p.path(burst, vec2(middle.x, middle.y), Ink::Fill, YELLOW);
        let size = if b.sale > 99 {
            42.0
        } else if b.sale > 9 {
            54.0
        } else {
            64.0
        };
        written(p, &b.sale.to_string(), words(size * k), [middle.x, middle.y + 4.0 * k, 0.0], 90.0 * k, 0.5, INK);
    }
    let left = if sign.is_some() { 126.0 } else { 22.0 };
    let right = SIZE[0] - if b.sale > 0 { 107.0 } else { 22.0 };
    let style = names::style(&mut p.res.text, &b.name, names::font_of(&b.looks), words(95.0 * k));
    let to = on((left + right) / 2.0, BOARD / 2.0, 0.0, 0.0);
    // Its ink is in the middle, not its line.
    let line = style.line_height(1.0);
    let low = inked(&b.name) / 2.0 - (p.res.text.baseline(line) / style.size - 0.5);
    written(p, &b.name, style, [to.x, to.y, low], (right - left) * k, 0.5, INK);
    let mut waits = false;
    let wide = SIZE[0] / 3.0;
    for (i, t) in b.show.iter().enumerate() {
        let x = place_of(i, b.show.len()) as f32 * wide;
        tag(p, on(x, BOARD, wide, TAG), t, k);
        let under = BOARD + TAG;
        if !t.slot.is_some_and(only_words) {
            let name = format!("plaza/things/{}", t.id);
            waits |= picture(p, &name, on(x + 1.0, under, wide - 2.0, SIZE[1] - under));
        }
    }
    waits
}

/// Nothing of it can be seen from afar: there is no picture of it, here as in the web game.
fn only_words(slot: Slot) -> bool {
    use Slot::*;
    matches!(slot, Title | Card | Emblem | CardBorder | NameFont | CardFx | NameColor | Car | Trail | Mark)
}

/// How high the ink of a name stands over its line, and how far it hangs below it, one less the other: a
/// name without a tail stands a little lower.
fn inked(name: &str) -> f32 {
    let has = |set: &str| name.chars().any(|c| set.contains(c));
    let high = name.chars().any(|c| c.is_uppercase() || c.is_ascii_digit()) || has("bdfhklit");
    let up = if high { 0.67 } else { 0.5 };
    up - if has("gjpqy") { 0.18 } else { 0.0 }
}

/// A tag of card, its lower edge in the colour of how rare the thing is.
fn tag(p: &mut Painter, r: Rect, t: &Shown, k: f32) {
    let (edge, cut) = (3.0 * k, 17.0 * k);
    let inner = rect(r.x + edge, r.y + edge, r.w - 2.0 * edge, r.h - 2.0 * edge);
    let (w, h) = (inner.w, inner.h);
    let card =
        Path::polygon([vec2(cut, 0.0), vec2(w - cut, 0.0), vec2(w, cut), vec2(w, h), vec2(0.0, h), vec2(0.0, cut)]);
    p.path(&card, inner.origin(), Ink::Fill, PAPER);
    let color = Color::parse(&ig_items::all().tier(t.tier).color).unwrap_or(INK);
    let low = r.y + r.h - 21.0 * k;
    p.fill(rect(inner.x, low, inner.w, inner.y + inner.h - low), color);
    let (text, coin) = (number(t.price), 37.0 * k);
    let most = r.w - 2.0 * edge - 15.0 * k - coin;
    let style = words(64.0 * k);
    let line = TextStyle { tabular: false, ..style.line_height(1.0) };
    let id = p.res.text.shape(&[(&text, line)]);
    let wide = p.res.text.measure(id, f32::INFINITY, 1).x.min(most);
    let x = r.x + (r.w - wide - coin - 4.0 * k) / 2.0;
    written(p, &text, style, [x + coin + 4.0 * k, r.y + 41.0 * k, 0.0], most, 0.0, INK);
    p.icon(COIN, rect(x, r.y + 39.0 * k - coin / 2.0, coin, coin), Color::WHITE);
}
