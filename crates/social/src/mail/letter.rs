//! One letter: its line in the list, and the sheet of paper it is when it is open. Its text is only
//! ever shown as text. `src/screens/live/Letter.tsx`, `mail.css`.

use aim_ui::prelude::*;
use ig_items::{Instance, Slot};
use ig_shell::kit::{self, CONTROL, CREAM, LABEL_L, MID, ROUND, SHADE, TEXT, Tone, slab, symbols};
use ig_shell::names;

use super::wire::{Granted, Letter};
use crate::known::known;
use crate::parts::{self, INK, LEFTS, TOPS, coin, dot, there};
use ig_shell::when;

pub const HIGH: f32 = 74.0;
const PICTURE: f32 = 118.0;
/// The picture on top of the sheet.
const TOP: f32 = 248.0;
pub const WIDE: f32 = 620.0;
const EDGE: f32 = 28.0;
const PLUM_HI: Color = Color::hex(0x5B4078);
const PAPER: Color = Color::hex(0xFBF0DC);
const PAPER_LIP: Color = Color::hex(0xC3A184);

/// What stands for a letter: one of our pictures, or what is in it.
enum Face<'a> {
    Picture(&'a str),
    Crate,
    Coin,
    Mark(kit::Symbol),
}

fn face(m: &Letter) -> Face<'_> {
    match m.pic.as_deref().and_then(|p| known().letter_picture(p)) {
        Some("ui/coin") => Face::Coin,
        Some(picture) => Face::Picture(picture),
        None if !m.reward.items.is_empty() => Face::Mark(symbols::GIFT),
        None if m.reward.rolls > 0 => Face::Crate,
        None if m.reward.credits > 0 => Face::Coin,
        None => Face::Mark(symbols::MAIL),
    }
}

/// A picture that fills `el`, with `foot` of it kept: 0 is its top, 1 its bottom.
pub fn filling(ui: &mut Ui, el: El, name: &str, corners: Corners, foot: f32) {
    let id = ui.res.images.get(name);
    let (w, h) = ui.res.images.size(id);
    if ui.res.images.state(id) != ImageState::Ready {
        return;
    }
    ui.canvas(el, |p, size| {
        let k = (size.x / w as f32).max(size.y / h as f32);
        let (wide, high) = (w as f32 * k, h as f32 * k);
        p.clipped(size.to_rect(), corners, |p| {
            let all = rect((size.x - wide) / 2.0, (size.y - high) * foot, wide, high);
            p.image(id, all, Corners::SQUARE, 1.0);
        });
    });
}

fn paint(ui: &mut Ui, m: &Letter, high: f32, corners: Corners, sheet: bool) {
    match face(m) {
        Face::Picture(name) => filling(ui, block().cover(), name, corners, if sheet { 0.22 } else { 0.5 }),
        other => {
            if sheet {
                filling(ui, block().cover(), "ui/street", corners, 0.62);
            }
            let edge = if sheet { 20.0 } else { 7.0 };
            row().cover().center().show(ui, |ui| match other {
                Face::Coin => coin(ui, (high - 2.0 * edge) / 1.12),
                Face::Crate if there(ui, "ui/crate") => {
                    let tall = high - 2.0 * edge;
                    let (w, h) = (parts::high_of(ui, "ui/crate", 100.0), 100.0);
                    parts::flat(ui, block().size(tall * h / w, tall), "ui/crate");
                }
                Face::Crate => kit::sym_on_picture(ui, symbols::CRATE, high * 0.46),
                Face::Mark(symbol) => kit::sym_on_picture(ui, symbol, high * 0.46),
                Face::Picture(_) => {}
            });
        }
    }
}

/// In the list. True: open it.
pub fn in_line(ui: &mut Ui, m: &Letter, clock: f64) -> bool {
    let holds = m.holds(clock);
    let tone = if m.waits(clock) { Tone::Paper } else { Tone::Plum };
    let one = slab("").key(("letter", m.id)).tone(tone).small().pads(0.0, 0.0, 20.0, 0.0).height(HIGH);
    let pressed = one.holding(ui, |ui, cloth| {
        row().size(PICTURE, HIGH).rigid().corners(LEFTS).fill(PLUM_HI).show(ui, |ui| paint(ui, m, HIGH, LEFTS, false));
        row().expand(1.0).min_width(0.0).margin_left(7.0).show(ui, |ui| {
            line(&m.title, MID).color(cloth.ink).show(ui);
        });
        line(&when::ago(m.created_at, clock), TEXT).color(cloth.ink.alpha(0.8)).show(ui);
        let mark = match (m.claimed_at > 0.0, holds) {
            (true, _) => Some(symbols::CHECK),
            (_, true) => Some(symbols::GIFT),
            _ => None,
        };
        if let Some(mark) = mark {
            row().margin_left(4.0).rigid().show(ui, |ui| kit::sym(ui, mark, 28.0, cloth));
        }
        if m.read_at == 0.0 {
            dot(ui);
        }
    });
    pressed.clicked
}

/// A sheet of paper over the page, with `body` under its picture. True when it is to be closed.
pub fn paper(ui: &mut Ui, m: &Letter, body: impl FnOnce(&mut Ui)) -> bool {
    let most = ui.window().y - 88.0;
    let mut closed = false;
    ui.float(("letter", m.id), Level::Dialog, Place::Window, true, |ui| {
        closed = ui.shortcut(NamedKey::Escape);
        let fade = Transition::fade(120.0);
        let shade = block().cover().fill(SHADE.alpha(0.84)).block_pointer().clickable_only();
        closed |= shade.cursor(Cursor::Arrow).enter(fade).exit(fade).leaf(ui).clicked;
        row().cover().center().show(ui, |ui| {
            let way = Transition { scale: 0.92, ..Transition::slide(0.0, 40.0, 300.0) };
            col().width(WIDE).block_pointer().enter(way).show(ui, |ui| {
                ui.canvas(block().cover(), |p, size| {
                    let r = size.to_rect();
                    let shade = Color::hex(0x1E0E2A).alpha(0.45);
                    p.shadow(r, ROUND, Shadow { offset: vec2(0.0, 16.0), ..Shadow::glow(34.0, shade) });
                    p.shape(r.translate(vec2(0.0, 7.0)), ROUND, PAPER_LIP, None);
                    p.shape(r, ROUND, PAPER, None);
                });
                parts::scroller(ui, "letter", col().max_height(most), |ui| {
                    row().height(TOP).rigid().corners(TOPS).fill(PLUM_HI).show(ui, |ui| paint(ui, m, TOP, TOPS, true));
                    col().gap(20.0).pads(EDGE, 24.0, EDGE, EDGE).show(ui, |ui| {
                        let (title, style) = kit::name_big(&m.title, 52.0);
                        line(&title, style).color(INK).max_lines(3).show(ui);
                        body(ui);
                    });
                });
            });
        });
    });
    if closed {
        ui.cue(Cue::Back);
        ui.again();
    }
    closed
}

/// Whoever reads it: what is in it is shown on them.
#[derive(Clone, Copy)]
pub struct Reader<'a> {
    pub name: &'a str,
    pub level: u32,
}

/// What the letter says, and what is in it.
pub fn inside(ui: &mut Ui, m: &Letter, who: Reader, clock: f64) {
    if !m.body.is_empty() {
        text(&m.body, TextStyle { line_height: 1.4, ..LABEL_L }).color(INK).show(ui);
    }
    if m.reward.is_empty() {
        return;
    }
    let holds = m.holds(clock);
    let note = match m {
        _ if m.claimed_at > 0.0 => "Collected".into(),
        _ if m.over(clock) => "Ran out".into(),
        _ if m.expires_at > 0.0 => format!("Until {}", when::long_day(m.expires_at)),
        _ => String::new(),
    };
    // First it is ours, then it is past.
    let seen = ui.animate(Id::global(("letter-in", m.id)), if holds { 1.0 } else { 0.6 }, Motion::linear(400.0));
    let sum = Granted { credits: m.reward.credits, rolls: m.reward.rolls, items: m.reward.things() };
    let room = WIDE - 2.0 * EDGE;
    let beside = sum.wide(26.0) < room - 180.0;
    let el = if beside { row().align(Align::End).justify(Justify::Between) } else { col() };
    el.gap(16.0).pads(0.0, 6.0, 0.0, 6.0).show(ui, |ui| {
        col().gap(16.0).opacity(seen).show(ui, |ui| bits(ui, &sum, who, INK, 26.0, room));
        if !note.is_empty() {
            row().gap(9.0).rigid().show(ui, |ui| {
                if m.claimed_at > 0.0 {
                    icon(symbols::CHECK.0[0], 20.0).color(INK).show(ui);
                }
                line(&note, CONTROL).color(INK).show(ui);
            });
        }
    });
}

const THING: f32 = 104.0;

/// What stands in one place of the row.
#[derive(Clone, Copy)]
enum Bit<'a> {
    Thing(usize, &'a Instance),
    Cases(u32),
    Coins(u64),
}

impl Bit<'_> {
    /// About as wide as it gets.
    fn wide(self) -> f32 {
        match self {
            Bit::Thing(..) => THING,
            Bit::Cases(_) => 80.0,
            Bit::Coins(n) => 60.0 + 14.0 * ig_items::count(n).len() as f32,
        }
    }
}

impl Granted {
    fn bits(&self) -> impl Iterator<Item = Bit<'_>> {
        let things = self.items.iter().enumerate().map(|(i, t)| Bit::Thing(i, t));
        let cases = (self.rolls > 0).then_some(Bit::Cases(self.rolls));
        things.chain(cases).chain((self.credits > 0).then_some(Bit::Coins(self.credits)))
    }

    fn wide(&self, gap: f32) -> f32 {
        self.bits().map(|b| b.wide() + gap).sum::<f32>() - gap
    }
}

/// Things, free cases, coins, next to each other, and in more rows if there are many.
pub fn bits(ui: &mut Ui, all: &Granted, who: Reader, ink: Color, gap: f32, room: f32) {
    let mut left = all.bits().peekable();
    while left.peek().is_some() {
        let mut free = room;
        row().gap(gap).align(Align::End).show(ui, |ui| {
            while let Some(b) = left.next_if(|b| free == room || b.wide() <= free) {
                free -= b.wide() + gap;
                one(ui, b, who, ink);
            }
        });
    }
}

fn one(ui: &mut Ui, b: Bit, who: Reader, ink: Color) {
    match b {
        Bit::Thing(i, thing) => {
            col().key(i).rigid().align(Align::Center).gap(5.0).show(ui, |ui| bit(ui, thing, who, ink));
        }
        Bit::Cases(n) => {
            col().key("cases").rigid().align(Align::Center).gap(5.0).show(ui, |ui| {
                if there(ui, "ui/crate") {
                    let k = parts::high_of(ui, "ui/crate", 1.0);
                    parts::flat(ui, block().size(62.0 / k, 62.0), "ui/crate");
                } else {
                    icon(symbols::CRATE.0[0], 52.0).color(ink).show(ui);
                }
                if n > 1 {
                    line(&format!("x{n}"), MID).color(ink).show(ui);
                }
            });
        }
        Bit::Coins(n) => {
            row().rigid().gap(8.0).id(Id::global("letter-coins")).show(ui, |ui| {
                line(&format!("+{}", ig_items::count(n)), MID).color(ink).show(ui);
                coin(ui, MID.size * 1.16);
            });
        }
    }
}

/// A small picture, and its name on a line in the colour of how rare it is.
fn bit(ui: &mut Ui, thing: &Instance, who: Reader, ink: Color) {
    const TALL: f32 = 62.0;
    let item = ig_items::item(&thing.def);
    if thing.slot() == Some(Slot::Title) {
        return title(ui, thing, who, ink);
    }
    row().size(THING, TALL).align(Align::End).justify(Justify::Center).show(ui, |ui| {
        let picture = format!("items/{}", thing.def);
        match thing.slot() {
            // A name in this colour, or one in this face.
            Some(slot @ (Slot::NameColor | Slot::NameFont)) => {
                let color =
                    item.filter(|_| slot == Slot::NameColor).and_then(|i| Color::parse(i.look["color"].as_str()?));
                let font = names::font(&thing.def).filter(|_| slot == Slot::NameFont);
                let style = names::style(&mut ui.res.text, who.name, font, kit::words(22.0));
                line(who.name, style).color(color.unwrap_or(ink)).show(ui);
            }
            _ if there(ui, &picture) => {
                let k = parts::high_of(ui, &picture, 1.0);
                let wide = THING.min(TALL / k);
                parts::flat(ui, block().size(wide, wide * k), &picture);
            }
            _ => _ = icon(symbols::GIFT.0[0], 44.0).color(ink).show(ui),
        }
    });
    let lip = known().lip(thing.tier()).unwrap_or(Color::TRANSPARENT);
    row().max_width(THING).pads(0.0, 0.0, 0.0, 4.0).edge_bottom(4.0, lip).show(ui, |ui| {
        text(thing.base_name(), TEXT).color(ink).center().max_lines(2).show(ui);
    });
}

/// A title as everybody will see it: under the name, on the plate the matches use.
fn title(ui: &mut Ui, thing: &Instance, who: Reader, ink: Color) {
    let item = ig_items::item(&thing.def);
    let words = item.and_then(|i| i.look["text"].as_str()).unwrap_or(thing.base_name());
    let plate = row().align_self(Align::Start).rigid().gap(17.0).pads(18.0, 7.0, 22.0, 9.0);
    plate.fill(kit::cloth(Tone::Plum).face).show(ui, |ui| {
        block().inset(0.0, 0.0, Len::Auto, 0.0).width(4.0).fill(kit::YELLOW).leaf(ui);
        line(&who.level.to_string(), kit::words(42.0)).color(CREAM).show(ui);
        col().gap(2.0).show(ui, |ui| {
            line(who.name, kit::words(36.0)).color(CREAM).show(ui);
            line(words, TEXT).color(Color::hex(0xCDBFD2)).show(ui);
        });
    });
    // It came in one letter, and never again.
    if thing.def == "title.firstwave" {
        line("Only for players from before 2.0", TEXT).color(ink).show(ui);
    }
}
