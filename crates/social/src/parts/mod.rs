//! What the web game's kit has and ours does not: sheets, fields with a word about what is wrong,
//! "Sure?", marks on slabs, coins. `src/kit/kit.css`, in the same measures.

mod field;
mod red;

use aim_ui::prelude::*;
use ig_shell::kit::{self, CREAM, SHADE, TEXT};

pub use field::{entry, forget_secrets};
pub use red::{red, sure, swatch};

const R: Corner = Corner::Round(5.0);
const S: Corner = Corner::Square;
/// Round at the top only, at the bottom, at the left.
pub const TOPS: Corners = Corners([R, R, S, S]);
pub const FEET: Corners = Corners([S, S, R, R]);
pub const LEFTS: Corners = Corners([R, S, S, R]);

pub const INK: Color = Color::hex(0x241630);
/// What went wrong, in words.
pub const WRONG: Color = Color::hex(0xFFB3A3);

pub const COIN: Icon = Icon::new(
    "people-coin",
    r##"<svg viewBox="0 0 286 300"><g transform="rotate(-12 143 150)"><path d="M11 150a131 139 0 1 0 262 0a131 139 0 1 0 -262 0z" fill="#cf8f0c" stroke="#241630" stroke-width="13"/><path d="M16 150a121 138.5 0 1 0 242 0a121 138.5 0 1 0 -242 0z" fill="#f5b91f"/><path d="M38 152a93 106 0 1 0 186 0a93 106 0 1 0 -186 0z" fill="#e09800"/></g><path d="M146 58 58 166l49 11-6 74 94-109-52-10Z" fill="#fbf0dc"/></svg>"##,
);

const STAFF: Icon = Icon::new(
    "people-staff",
    r##"<svg viewBox="0 0 24 24"><path d="M2.6 8.4l4 3.3L12 4.6l5.4 7.1 4-3.3-1.7 10H4.3z" fill="#ffcf3f" stroke="#7a5a10" stroke-width="1.1"/><circle cx="2.6" cy="8.4" r="1.4" fill="#ffe79a"/><circle cx="21.4" cy="8.4" r="1.4" fill="#ffe79a"/><circle cx="12" cy="4.6" r="1.5" fill="#ffe79a"/></svg>"##,
);
const VERIFIED: Icon = Icon::new(
    "people-verified",
    r##"<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="11" fill="#3b9eff"/><path d="M6.5 12.5l3.4 3.4L17.6 8.4" fill="none" stroke="#fff" stroke-width="2.5" stroke-linecap="round"/></svg>"##,
);

/// What the server says of a name, beside it. `src/ui/badges.tsx`.
pub fn badges(ui: &mut Ui, staff: bool, verified: bool, size: f32) {
    for (on, mark) in [(staff, STAFF), (verified, VERIFIED)] {
        if on {
            icon(mark, size.max(14.0)).key(mark.name).color(CREAM).show(ui);
        }
    }
}

/// A coin as high as the words beside it.
#[track_caller]
pub fn coin(ui: &mut Ui, size: f32) {
    icon(COIN, size * 1.12).color(CREAM).show(ui);
}

/// Words that stand on the street, with the dark edge names have in a match.
pub fn hard(s: &str, style: TextStyle) -> Text<'_> {
    let near = Shadow { offset: vec2(0.0, 0.05 * style.size), ..Shadow::glow(0.12 * style.size, INK) };
    line(s, style).color(CREAM).shadow(Shadow::glow(0.3 * style.size, INK.alpha(0.75))).shadow(near)
}

/// The coin and how many, on the picture.
pub fn coins(ui: &mut Ui, n: u64, style: TextStyle) {
    row().gap(style.size * 0.3).rigid().show(ui, |ui| {
        coin(ui, style.size);
        kit::on_picture(&ig_items::count(n), style).show(ui);
    });
}

/// How many wait behind a slab, on its corner. To be built on the slab.
pub fn ready(ui: &mut Ui, n: u32) {
    if n == 0 {
        return;
    }
    let at = row().inset(Len::Auto, -11.0, -9.0, Len::Auto).min_width(24.0).height(24.0).pad_x(5.0);
    at.center().round(5.0).fill(kit::YELLOW).show(ui, |ui| {
        line(&n.to_string(), TEXT).color(INK).show(ui);
    });
}

/// Something new behind a slab.
pub fn dot(ui: &mut Ui) {
    block().inset(Len::Auto, -5.0, -5.0, Len::Auto).size(13.0, 13.0).round(6.5).fill(kit::YELLOW).leaf(ui);
}

/// Three squares that hop one after the other while we wait.
#[track_caller]
pub fn dots(ui: &mut Ui, size: f32, color: Color) {
    let (one, gap) = (0.42 * size, 0.3 * size);
    let now = ui.now();
    let calm = ui.reduced_motion();
    ui.keep_animating();
    ui.canvas(block().size(3.0 * one + 2.0 * gap, size), |p, size| {
        for i in 0..3 {
            let t = ((now - f64::from(i) * 0.12) / 0.9).rem_euclid(1.0) as f32;
            // Up within the first third, down again in the second, and a rest.
            let up = if calm { 0.0 } else { (1.0 - (t / 0.3 - 1.0).abs()).max(0.0) };
            let up = up * up * (3.0 - 2.0 * up);
            let y = size.y - one - up * 0.45 * size.y;
            p.fill(rect(i as f32 * (one + gap), y, one, one), color);
        }
    });
}

/// A flat picture, or nothing where there is none (the kit's own offers to load it again).
#[track_caller]
pub fn flat(ui: &mut Ui, el: El, name: &str) {
    let id = ui.res.images.get(name);
    if ui.res.images.state(id) == ImageState::Ready {
        ui.canvas(el, |p, size| p.image(id, size.to_rect(), Corners::SQUARE, 1.0));
    }
}

/// How high a picture is at this width.
pub fn high_of(ui: &mut Ui, name: &str, wide: f32) -> f32 {
    let id = ui.res.images.get(name);
    let (w, h) = ui.res.images.size(id);
    wide * h as f32 / w.max(1) as f32
}

pub fn there(ui: &mut Ui, name: &str) -> bool {
    let id = ui.res.images.get(name);
    ui.res.images.state(id) == ImageState::Ready
}

/// What stands behind a page that is not over the street: the room, darker to the right.
pub fn behind(ui: &mut Ui) {
    if !crate::DOLLS {
        kit::image(ui, block().cover().fill(Color::hex(0x6B4A66)), "room");
    }
    ui.canvas(block().cover(), |p, size| {
        let stops = [(0.08, 0.0), (0.26, 0.28), (1.0, 0.46)].map(|(at, a)| (at, SHADE.alpha(a)));
        p.gradient(size.to_rect(), Corners::SQUARE, 90.0, &stops);
    });
}

/// A question over whatever is behind it: shade, words, slabs, no box. True when Escape or a press
/// beside it closes it.
pub fn sheet(ui: &mut Ui, key: &str, width: f32, gap: f32, body: impl FnOnce(&mut Ui)) -> bool {
    let mut closed = false;
    ui.float(key, Level::Dialog, Place::Window, true, |ui| {
        // Before the fields, for one that is being typed in takes Escape to itself.
        closed = ui.shortcut(NamedKey::Escape);
        let fade = Transition::fade(120.0);
        let shade = block().cover().fill(SHADE.alpha(0.95)).block_pointer().clickable_only();
        closed |= shade.cursor(Cursor::Arrow).enter(fade).exit(fade).leaf(ui).clicked;
        row().cover().center().pad(44.0).show(ui, |ui| {
            col().width(width).gap(gap).block_pointer().enter(Transition::slide(0.0, 14.0, 140.0)).show(ui, body);
        });
    });
    if closed {
        ui.cue(Cue::Back);
        ui.again();
    }
    closed
}

/// The same as a page of its own, with a slab to close it. True when it is to be closed.
pub fn cover(ui: &mut Ui, key: &str, body: impl FnOnce(&mut Ui)) -> bool {
    let at = kit::room(ui);
    let mut closed = ui.shortcut(NamedKey::Escape);
    let shade = block().cover().fill(SHADE.alpha(0.95)).clickable_only().cursor(Cursor::Arrow);
    closed |= shade.leaf(ui).clicked;
    row().cover().center().pad(44.0).show(ui, |ui| {
        col().key(key).width(480.0).gap(26.0).block_pointer().enter(Transition::slide(0.0, 14.0, 140.0)).show(ui, body);
    });
    row().inset(Len::Auto, 32.0, at.edge, Len::Auto).show(ui, |ui| {
        let one = kit::slab("").key("close").small().pad(0.0).center().size(48.0, 46.0);
        closed |= one.holding(ui, |ui, cloth| kit::sym(ui, kit::symbols::CLOSE, 20.0, cloth)).clicked;
    });
    if closed {
        ui.cue(Cue::Back);
    }
    closed
}

/// The big words over a sheet. Names may have letters the big face lacks.
pub fn title(ui: &mut Ui, s: &str, size: f32) {
    let (s, style) = kit::name_big(s, size);
    kit::on_picture(&s, style).max_lines(3).show(ui);
}

/// Nothing to show yet, or nothing came: dots, or the words and a way to try again. True: again.
pub fn nothing(ui: &mut Ui, busy: bool, why: &str) -> bool {
    let mut again = false;
    col().gap(20.0).align(Align::Start).show(ui, |ui| {
        if busy {
            dots(ui, 28.0, CREAM);
            return;
        }
        kit::on_picture(why, kit::LABEL).show(ui);
        again = kit::slab("Try again").sym(kit::symbols::REDO).show(ui).clicked;
    });
    again
}

/// A column that scrolls and fades out at the bottom while there is more.
#[track_caller]
pub fn scroller(ui: &mut Ui, key: &str, el: El, body: impl FnOnce(&mut Ui)) {
    let id = Id::global(("people-scroll", key));
    let s = ui.scroll_state(id);
    let fade = (s.max.y - s.offset.y).clamp(0.0, 96.0);
    el.id(id).scroll_y().fade_edges(0.0, 0.0, 0.0, fade).show(ui, body);
}

/// Words that lead somewhere, underlined.
#[track_caller]
pub fn link(ui: &mut Ui, s: &str, style: TextStyle) -> bool {
    let el = row().clickable().round(3.0).edge_bottom(2.0, CREAM.alpha(0.7)).rigid();
    el.show(ui, |ui| _ = kit::on_picture(s, style).show(ui)).clicked
}

/// Around a box that has the keyboard. Not `inert`: that would take the clicks of what lies under it.
pub fn ring(ui: &mut Ui) {
    ui.canvas(block().cover(), |p, size| {
        let edge = Border { width: 4.0, color: CREAM };
        p.shape(size.to_rect().inset(-9.0), Corners::round(14.0), Fill::None, Some(edge));
    });
}

/// "1 friend", "2 friends".
pub fn of(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}
