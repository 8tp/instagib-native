//! Players one under the other with their place and numbers, and the best three on the podium:
//! `src/screens/Ladder.tsx` and `Podium.tsx`. The number the list is sorted by is the big one.

use aim_ui::prelude::*;
use ig_items::Loadout;
use ig_shell::kit::{self, CONTROL, CREAM, LABEL, MID, Tone, big, slab, words};

use crate::You;
use crate::art::week_medal;
use crate::known::{known, paint, slab_color};
use crate::parts::{INK, ROW, badges, coins_in, count_on_picture, fit, place, robot, scroller, standing, tag};

const CELL: TextStyle = words(22.0);
const HEAD: TextStyle = words(16.5);
const HIGH: f32 = 52.0;
const MARK: f32 = 34.0;
const GAP: f32 = 6.0;

/// Somebody in the list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    /// 0: none.
    pub place: usize,
    pub name: String,
    /// Instead of the name: "You’d be 5th".
    pub label: Option<String>,
    /// The picture of their head.
    head: String,
    staff: bool,
    verified: bool,
    /// Our own, in the colour of our robot.
    me: Option<Color>,
    /// Beside the name.
    pub note: Option<String>,
    pub cells: Vec<String>,
}

impl Line {
    /// With our own clothes if it is ours: the list may be older than they are.
    pub fn new(place: usize, name: &str, looks: &Loadout, you: &You, mine: bool) -> Line {
        let looks = if mine { &you.looks } else { looks };
        let me = mine.then(|| slab_color(paint(name, looks)));
        Line { place, name: name.into(), head: robot("head", name, looks), me, ..Line::default() }
    }

    pub fn marked(mut self, staff: bool, verified: bool) -> Line {
        (self.staff, self.verified) = (staff, verified);
        self
    }

    pub fn cells(mut self, cells: Vec<String>) -> Line {
        self.cells = cells;
        self
    }
}

/// Nobody, but something to reach: what a medal takes, or (medal 0) what we did last time.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub medal: usize,
    pub words: String,
    /// Still to be had.
    pub coins: u64,
    pub score: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    One(Line),
    Mark(Mark),
}

/// Over the numbers.
#[derive(Clone, Copy)]
pub struct Head<'a> {
    pub label: &'a str,
    pub wide: f32,
    /// It can be sorted by this, and is.
    pub sort: Option<bool>,
}

pub const fn head(label: &str, wide: f32) -> Head<'_> {
    Head { label, wide, sort: None }
}

/// How a table is laid out: what stands over its numbers, how wide the last column is, which has
/// buttons and no head, and the whole of it.
#[derive(Clone, Copy)]
pub struct Cols<'a> {
    pub heads: &'a [Head<'a>],
    pub act: f32,
    pub wide: f32,
}

/// The head that was pressed.
pub fn heads(ui: &mut Ui, cols: Cols) -> Option<usize> {
    let (all, act) = (cols.heads, cols.act);
    let sorted = all.iter().any(|h| h.sort.is_some());
    let mut pressed = None;
    let el =
        row().height(if sorted { 50.0 } else { 28.0 }).rigid().justify(Justify::End).pads(0.0, 0.0, 12.0 + act, 0.0);
    el.show(ui, |ui| {
        for (i, h) in all.iter().enumerate() {
            row().key(i).width(h.wide).rigid().justify(Justify::End).show(ui, |ui| {
                let Some(on) = h.sort else {
                    kit::on_picture(h.label, HEAD).show(ui);
                    return;
                };
                // The words on it stand over the numbers.
                let s = slab(h.label).small().style(CONTROL).pad(12.0).chosen(on).min_height(36.0);
                if s.margin_x(-12.0).show(ui).clicked {
                    pressed = Some(i);
                }
            });
        }
    });
    pressed
}

/// The rows, at most `room` high; what does not fit scrolls. Only those in view are built.
pub fn rows(ui: &mut Ui, id: Id, all: &[Row], cols: Cols, room: f32) {
    let high = |r: &Row| if matches!(r, Row::Mark(_)) { MARK } else { HIGH };
    let whole = all.iter().map(|r| high(r) + GAP).sum::<f32>() - GAP + 10.0;
    let state = ui.scroll_state(id);
    let view = if state.view.y > 0.0 { state.view.y } else { room };
    let (from, to) = (state.offset.y - 60.0, state.offset.y + view + 60.0);
    // Its bar stands in the margin: the rows end where the page does.
    let el = block().size(cols.wide + 16.0, whole.min(room)).rigid();
    scroller(ui, id, el, |ui| {
        block().height(whole).width(1.0).rigid().leaf(ui);
        let mut top = 5.0;
        for (i, r) in all.iter().enumerate() {
            let h = high(r);
            if top + h > from && top < to {
                let el = row().key(i).inset(0.0, top, 16.0, Len::Auto).height(h);
                match r {
                    Row::One(line) => one(ui, el, line, cols, |_| ()),
                    Row::Mark(m) => mark(ui, el, m, cols),
                }
            }
            top += h + GAP;
        }
    });
}

/// Our own row under the others, when we are further down than they go. `more` is
/// what stands in the last column.
pub fn mine(ui: &mut Ui, line: &Line, cols: Cols, more: impl FnOnce(&mut Ui)) {
    let el = row().height(HIGH).rigid().margin_top(8.0).margin_bottom(30.0);
    one(ui, el, line, cols, more);
}

/// What our own row takes at the foot of a table.
pub const MINE: f32 = HIGH + 38.0;

fn one(ui: &mut Ui, el: El, line: &Line, cols: Cols, more: impl FnOnce(&mut Ui)) {
    let heads = cols.heads;
    let (ground, ink) = line.me.map_or((ROW, CREAM), |c| (c, INK));
    el.fill(ground).round(4.0).pads(0.0, 0.0, 12.0, 0.0).show(ui, |ui| {
        place_cell(ui, line.place, ink);
        row().gap(10.0).expand(1.0).height(HIGH).show(ui, |ui| {
            block().size(58.0, HIGH).rigid().show(ui, |ui| {
                standing(ui, block().inset(0.0, -8.0, 0.0, 0.0), &line.head, 35.0);
            });
            let name = line.label.as_deref().unwrap_or(&line.name);
            let (marks, note) = (line.staff || line.verified, line.note.as_deref());
            let numbers: f32 = heads.iter().map(|h| h.wide).sum();
            let less = if marks { 28.0 } else { 0.0 } + if note.is_some() { 120.0 } else { 0.0 };
            let style = fit(ui, name, MID, cols.wide - cols.act - numbers - less - 164.0, 0.7);
            text(name, style).color(ink).max_lines(1).show(ui);
            badges(ui, line.staff, line.verified, false, MID.size);
            if let Some(note) = note {
                spring(ui);
                text(note, CONTROL).color(ink).max_lines(1).show(ui);
            }
        });
        let first = heads.iter().position(|h| h.sort == Some(true)).unwrap_or(0);
        for (i, (h, cell)) in heads.iter().zip(&line.cells).enumerate() {
            // The numbers and the name stand on one line, whatever their size.
            let (style, down) = if i == first { (big(32.0), -1.8) } else { (CELL, 2.9) };
            let el = row().key(i).width(h.wide).rigid().justify(Justify::End).offset(0.0, down);
            el.show(ui, |ui| number(cell.as_str(), style).color(ink).show(ui));
        }
        if cols.act > 0.0 {
            row().width(cols.act).rigid().justify(Justify::End).show(ui, more);
        }
    });
}

fn place_cell(ui: &mut Ui, nth: usize, ink: Color) {
    let cell = row().width(64.0).rigid().justify(Justify::Center);
    cell.show(ui, |ui| match nth {
        0 => drop(line("–", big(32.0)).color(ink).show(ui)),
        1..=3 => drop(ui.canvas(block().size(50.0, 50.0), |p, size| place(p, size.to_rect(), nth, true, false))),
        _ => drop(number(nth, big(32.0)).color(ink).show(ui)),
    });
}

fn mark(ui: &mut Ui, el: El, m: &Mark, cols: Cols) {
    el.pads(18.0, 0.0, 12.0, 0.0).gap(12.0).show(ui, |ui| {
        if let Some(medal) = week_medal(m.medal) {
            icon(medal, 26.0).show(ui);
        }
        kit::on_picture(&m.words, CELL).show(ui);
        if m.coins > 0 {
            row().margin_left(6.0).show(ui, |ui| coins_in(ui, m.coins, CELL, CREAM, true));
        }
        spring(ui);
        count_on_picture(&m.score, CELL).show(ui);
        // Under the first number, not under the kills of a race.
        let rest: f32 = cols.heads.iter().skip(1).map(|h| h.wide).sum();
        if rest + cols.act > 0.0 {
            block().width(rest + cols.act).margin_left(-12.0).leaf(ui);
        }
    });
}

// --- the podium

/// One of the best three.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Winner {
    picture: String,
    name: String,
    big: String,
}

impl Winner {
    /// `nth` counts from 0.
    pub fn new(nth: usize, name: &str, looks: &Loadout, big: String) -> Winner {
        Winner { picture: robot(&format!("career/winner-{}", nth + 1), name, looks), name: name.into(), big }
    }
}

/// The podium on the floor at `foot` (its left lower corner), `wide`, with whoever stands on it.
pub fn podium(ui: &mut Ui, foot: Vec2, wide: f32, top: &[Winner]) {
    let all = &known().pictures.winners;
    let el = block().at(foot.x, foot.y - wide).size(wide, wide);
    el.show(ui, |ui| {
        standing(ui, block().cover(), "career/podium", wide * 260.0 / 820.0);
        for (w, at) in top.iter().zip(all) {
            let [x, y, w1, h] = at.at.map(|v| v * wide);
            let el = block().key(&w.picture).at(x, wide - y - h).size(w1, h);
            standing(ui, el, &w.picture, h);
        }
        for (i, (w, at)) in top.iter().zip(all).enumerate() {
            let [x, y] = at.top.map(|v| v * wide);
            let room = wide * 0.273;
            let el = col().key(i).inset(x - room / 2.0, Len::Auto, Len::Auto, y + 5.0).width(room);
            el.align(Align::Center).show(ui, |ui| {
                tag(ui, &w.name, LABEL, CREAM, room);
                tag(ui, &w.big, MID, CREAM, room);
            });
        }
    });
}

// --- the yellow slab

pub const GO_WIDE: f32 = 380.0;

pub fn go_id() -> Id {
    Id::global("career-go")
}

/// What the page is for: one large slab at the bottom left. Empty: the page writes on it.
pub fn go<'a>(ui: &Ui, tone: Tone, high: f32) -> kit::Slab<'a> {
    let edge = kit::room(ui).edge;
    let s = slab("").id(go_id()).tone(tone).pad(0.0).size(GO_WIDE, high);
    s.with(|e| e.inset(edge, Len::Auto, Len::Auto, 44.0))
}

/// How a slab's things on top of it give way while it is pressed.
pub fn pressed(ui: &mut Ui, id: Id) -> f32 {
    let down = ui.peek(id).pressed;
    ui.animate(id.child("gives"), f32::from(u8::from(down)), Motion::curve(160.0, Curve::OUT))
}
