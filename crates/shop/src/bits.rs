//! Small parts the shop's pages share: coins, questions, waiting, and what lies behind a page.

use aim_ui::prelude::*;
use ig_desk::Trouble;
use ig_items::count;
use ig_shell::kit::{self, Symbol, Tone, slab, symbols};

use crate::tile::Feel;

/// `public/ui/coin.svg`, its ellipses written as curves.
pub const COIN: Icon = Icon::new(
    "coin",
    r##"<svg viewBox="0 0 286 300"><path fill="#241630" d="M276.5 121.6C293.2 200.2 246.6 276.7 172.3 292.5C98.0 308.3 24.2 257.4 7.5 178.8C-9.2 100.2 37.5 23.7 111.8 7.9C186.1 -7.9 259.8 43.0 276.5 121.6Z"></path><path fill="#cf8f0c" d="M263.8 124.3C279.0 195.9 236.8 265.5 169.6 279.8C102.3 294.1 35.5 247.7 20.2 176.1C5.0 104.5 47.2 34.9 114.5 20.6C181.7 6.3 248.6 52.7 263.8 124.3Z"></path><path fill="#f5b91f" d="M255.5 126.1C271.4 200.9 231.3 272.8 165.9 286.7C100.6 300.6 34.7 251.2 18.8 176.4C2.9 101.6 43.0 29.7 108.3 15.8C173.7 1.9 239.6 51.3 255.5 126.1Z"></path><path fill="#e09800" d="M222.6 135.1C234.8 192.4 204.0 247.5 153.7 258.1C103.5 268.8 52.9 231.0 40.7 173.8C28.5 116.5 59.4 61.4 109.6 50.8C159.9 40.1 210.5 77.9 222.6 135.1Z"></path><path fill="#fbf0dc" d="M146 58 58 166l49 11-6 74 94-109-52-10Z"></path></svg>"##,
);
/// "Sure?" before something is gone.
const RED: [Color; 3] = [Color::hex(0xC03E2F), Color::hex(0xCF4A3A), Color::hex(0x7D2116)];
/// Under a field that is wrong.
pub const WRONG: Color = Color::hex(0xFFB3A3);
/// Seconds a question on a slab waits for the second press.
const SURE: f64 = 3.0;

// --- coins

#[track_caller]
pub fn coin(ui: &mut Ui, size: f32) {
    icon(COIN, size).show(ui);
}

/// An amount: the coin in front of it.
#[derive(Clone, Copy)]
pub struct Coins {
    pub value: u64,
    /// Comes in: "+5", and the coin after it.
    pub gain: bool,
    pub style: TextStyle,
    pub color: Color,
    /// It stands on the picture.
    pub bare: bool,
}

impl Coins {
    pub fn on(value: u64, style: TextStyle, color: Color) -> Coins {
        Coins { value, gain: false, style, color, bare: false }
    }

    pub fn bare(value: u64, style: TextStyle) -> Coins {
        Coins { bare: true, ..Coins::on(value, style, kit::CREAM) }
    }

    pub fn gain(self) -> Coins {
        Coins { gain: true, ..self }
    }

    #[track_caller]
    pub fn show(self, ui: &mut Ui) {
        let size = self.style.size;
        row().key(("coins", self.gain)).gap(0.3 * size).rigid().show(ui, |ui| {
            if !self.gain {
                coin(ui, 1.12 * size);
            }
            let words = if self.gain { format!("+{}", count(self.value)) } else { count(self.value) };
            if self.bare {
                kit::on_picture(&words, self.style).show(ui);
            } else {
                line(&words, self.style).color(self.color).show(ui);
            }
            if self.gain {
                coin(ui, 1.3 * size);
            }
        });
    }
}

/// What one has, at the top right of a page. Nothing until it is known.
pub fn purse(ui: &mut Ui, credits: Option<u64>, size: f32, shake: f32) {
    let at = kit::room(ui);
    let Some(credits) = credits else { return };
    row().inset(Len::Auto, 37.0, at.edge, Len::Auto).height(28.0).offset(shake, 0.0).show(ui, |ui| {
        Coins::bare(credits, kit::words(size)).show(ui);
    });
}

// --- pages

/// The room a page lies in front of, and the shade that lets its words be read. With `DOLLS` the
/// game draws the room, and whatever stands in it, before the page.
pub fn backdrop(ui: &mut Ui, stops: &[(f32, f32)]) {
    kit::room_behind(ui);
    ui.canvas(block().cover(), |p, size| {
        let mut all = [(0.0, Color::TRANSPARENT); 4];
        let n = stops.len().min(4);
        for (to, (at, a)) in all.iter_mut().zip(stops) {
            *to = (*at, kit::SHADE.alpha(*a));
        }
        p.gradient(size.to_rect(), Corners::SQUARE, 90.0, &all[..n]);
    });
}

/// Of `side.css`: the market and its like.
pub const SIDE: [(f32, f32); 3] = [(0.08, 0.0), (0.26, 0.28), (1.0, 0.46)];
/// Of `locker.css`.
pub const LOCKER: [(f32, f32); 3] = [(0.24, 0.0), (0.38, 0.2), (1.0, 0.42)];

/// The three squares that hop while something is on its way.
#[track_caller]
pub fn hopping(ui: &mut Ui, size: f32, color: Color) {
    let side = 0.42 * size;
    let calm = ui.reduced_motion();
    let now = ui.now();
    if !calm {
        ui.keep_animating();
    }
    ui.canvas(block().size(3.0 * side + 0.6 * size, side * 2.2), |p, room| {
        for i in 0..3 {
            let t = ((now - f64::from(i) * 0.12) / 0.9).rem_euclid(1.0) as f32;
            let up = if calm { 0.0 } else { hop(t) * 0.45 * size };
            let x = i as f32 * (side + 0.3 * size);
            p.fill(rect(x, (room.y - side) / 2.0 - up, side, side), color);
        }
    });
}

/// Up in the third tenth of its time, down again until the sixth, each way eased.
fn hop(t: f32) -> f32 {
    let ease = |t: f32| Curve::Bezier(0.25, 0.1, 0.25, 1.0).at(t);
    match t {
        t if t < 0.3 => ease(t / 0.3),
        t if t < 0.6 => 1.0 - ease((t - 0.3) / 0.3),
        _ => 0.0,
    }
}

/// Instead of a list: it is on its way, or there is no line to the server. True: try again.
pub fn waiting(ui: &mut Ui, trouble: Option<&Trouble>) -> bool {
    let Some(trouble) = trouble else {
        block().pad_y(30.0).show(ui, |ui| hopping(ui, 34.0, kit::CREAM));
        return false;
    };
    let words = if trouble.no_line() { "No connection".into() } else { crate::reason::reason(trouble) };
    nothing(ui, &words, |ui| slab("Try again").sym(symbols::REDO).show(ui).clicked)
}

/// One word, and a way on.
pub fn nothing<R>(ui: &mut Ui, words: &str, more: impl FnOnce(&mut Ui) -> R) -> R {
    let mut out = None;
    col().gap(22.0).pad_y(30.0).align(Align::Start).show(ui, |ui| {
        kit::on_picture(words, kit::GROUP).show(ui);
        out = Some(more(ui));
    });
    // `show` builds its children before it returns.
    out.expect("the children were built")
}

/// Something new: at the upper right corner of what is built around it.
pub fn dot(ui: &mut Ui) {
    block().inset(Len::Auto, -5.0, -5.0, Len::Auto).size(13.0, 13.0).round(6.5).fill(kit::YELLOW).leaf(ui);
}

/// The end of a long list fades out, until the end is there.
#[track_caller]
pub fn long(ui: &mut Ui, id: Id, el: El, fade: f32, body: impl FnOnce(&mut Ui)) {
    let s = ui.scroll_state(id);
    let left = (s.max.y - s.offset.y).clamp(0.0, fade);
    el.id(id).scroll_y().fade_edges(0.0, 0.0, 0.0, left).show(ui, body);
}

// --- presses

/// What a button meant, for as long as nobody presses it.
#[derive(Default)]
struct Meant(Option<Id>);

/// It was pressed, and means (`what`: the act, for how much) what it did when the press began. An answer
/// of the server can turn "free" into a price under somebody's finger.
pub fn meant(ui: &mut Ui, r: &Response, what: impl std::hash::Hash) -> bool {
    let now = Id::global(("meant", what));
    let kept = &mut ui.memory::<Meant>(r.id).0;
    let same = kept.is_none_or(|k| k == now);
    if !r.pressed {
        *kept = Some(now);
    }
    r.clicked && same
}

// --- questions

/// Asks before it does something: the first press, and for how long it holds.
#[derive(Default)]
struct Asked(Option<f64>);

/// Whether it is waiting for the second press.
pub fn asking(ui: &mut Ui, id: Id) -> bool {
    let now = ui.now();
    let Some(t) = ui.memory::<Asked>(id).0.filter(|t| now - t < SURE) else { return false };
    ui.wake_at(t + SURE);
    true
}

/// It was pressed: true when it is to be done, and not only asked about.
pub fn agreed(ui: &mut Ui, id: Id, ask: bool) -> bool {
    let now = ui.now();
    let done = !ask || asking(ui, id);
    ui.memory::<Asked>(id).0 = (!done).then_some(now);
    ui.again();
    done
}

/// What a [`sure`] slab says.
pub struct Sure<'a> {
    /// What it does, and for how much: [`meant`].
    pub what: (&'static str, u32),
    /// Ask at all.
    pub ask: bool,
    pub words: &'a str,
    pub tone: Tone,
    pub busy: bool,
    /// How high it is, and how far from what is over it.
    pub high: f32,
    pub above: f32,
}

impl<'a> Sure<'a> {
    /// On a tile.
    pub fn on_tile(what: (&'static str, u32), ask: bool, words: &'a str, tone: Tone, busy: bool) -> Sure<'a> {
        Sure { what, ask, words, tone, busy, high: 38.0, above: 10.0 }
    }
}

/// A slab that does it at the second press: the first one asks, in words that say what will happen.
/// Alone in its row it is as wide as that.
pub fn sure(ui: &mut Ui, id: Id, s: Sure, face: impl FnOnce(&mut Ui, kit::Cloth)) -> bool {
    let asked = asking(ui, id);
    let one = slab(if asked { s.words } else { "" }).id(id).small().tone(s.tone).center().busy(s.busy);
    let one = one.pad(6.0).min_height(s.high).margin_x(-2.0).margin_top(s.above).margin_bottom(3.0);
    let r = one.holding(ui, |ui, cloth| {
        if s.busy {
            row().cover().center().show(ui, |ui| hopping(ui, kit::LABEL.size, cloth.ink));
        } else if !asked || s.words.is_empty() {
            face(ui, cloth);
        }
    });
    meant(ui, &r, s.what) && agreed(ui, id, s.ask)
}

/// "Buy", and for how much.
pub fn buy_face(ui: &mut Ui, cloth: kit::Cloth, price: u32, word: bool) {
    // Where there is no room for the word, the price is a little smaller, too.
    let style = if word { kit::LABEL } else { kit::TEXT };
    row().gap(9.5).show(ui, |ui| {
        if word {
            line("Buy", style).color(cloth.ink).show(ui);
        }
        Coins::on(price.into(), style, cloth.ink).show(ui);
    });
}

/// A thin slab under the main one. `red`: something is about to be gone.
pub struct Little<'a> {
    pub words: &'a str,
    pub sym: Option<Symbol>,
    pub red: bool,
    pub busy: bool,
    /// Coins that come in, after the words.
    pub gain: Option<u64>,
}

pub fn little(ui: &mut Ui, el: El, l: Little) -> bool {
    let state = {
        let id = el.resolve_id(ui, std::panic::Location::caller());
        (id, ui.peek(id))
    };
    let (id, seen) = state;
    let plum = kit::cloth(Tone::Plum);
    let [face, hover, lip] = if l.red { RED } else { [plum.face, crate::tile::PLUM_HOVER, crate::tile::PLUM_LIP] };
    let plate = crate::tile::Plate { face, hover, lip, ink: kit::CREAM };
    let el = el.id(id).height(32.0).pad_x(8.0).rigid().quiet_focus();
    let el = if l.busy { el } else { el.clickable() };
    let down = l.busy || seen.pressed;
    let sink = ui.animate(id.child("sink"), if down { 4.0 } else { 0.0 }, Motion::curve(100.0, Curve::OUT));
    let r = el.show(ui, |ui| {
        let feel = Feel { hovered: seen.hovered && !l.busy, sink, lip: 4.0, ring: seen.focus_visible, fill: 1.0 };
        plate.lay(ui, feel);
        // In the flow: the words give the slab its width.
        row().expand(1.0).height(32.0).center().gap(7.0).offset(0.0, sink).show(ui, |ui| {
            if let Some(s) = l.sym {
                icon(s.0[0], 16.3).color(kit::CREAM).show(ui);
            }
            if !l.words.is_empty() {
                line(l.words, kit::TINY).color(kit::CREAM).show(ui);
            }
            if let Some(gain) = l.gain {
                Coins::on(gain, kit::TINY, kit::CREAM).gain().show(ui);
            }
        });
    });
    r.clicked
}

/// A question on top of everything: shade, words, slabs. No box. False: it was closed.
pub fn question(ui: &mut Ui, key: &'static str, width: f32, body: impl FnOnce(&mut Ui)) -> bool {
    let mut open = true;
    ui.float(key, Level::Dialog, Place::Window, true, |ui| {
        let behind = block().cover().fill(kit::SHADE.alpha(0.95)).block_pointer().clickable_only();
        if behind.cursor(Cursor::Arrow).leaf(ui).clicked || ui.shortcut(NamedKey::Escape) {
            open = false;
            ui.cue(Cue::Back);
            ui.again();
            return;
        }
        row().cover().center().show(ui, |ui| {
            col().width(width).gap(26.0).show(ui, body);
        });
    });
    open
}

// --- tabs down the side

pub struct Tab<T> {
    pub id: T,
    pub sym: Symbol,
    pub label: &'static str,
    pub count: usize,
    /// A little further from the one before it.
    pub gap: bool,
    /// Something new is behind it.
    pub new: bool,
}

/// How wide and high each is, how far from the next, and how much further a group is.
#[derive(Clone, Copy)]
pub struct Tabs {
    pub size: (f32, f32),
    pub gap: f32,
    pub group: f32,
    pub pad: f32,
}

impl Tabs {
    pub const PAGE: Tabs = Tabs { size: (200.0, 42.0), gap: 11.0, group: 0.0, pad: 13.0 };
    pub const LOCKER: Tabs = Tabs { size: (138.0, 35.0), gap: 9.0, group: 6.0, pad: 11.0 };

    /// True when another one was chosen.
    pub fn show<T: Copy + PartialEq>(self, ui: &mut Ui, value: &mut T, tabs: &[Tab<T>]) -> bool {
        let before = *value;
        col().gap(self.gap).width(self.size.0).show(ui, |ui| {
            let mut shoulders = kit::Shoulders::default();
            for (i, t) in tabs.iter().enumerate() {
                let one = slab("").key(i).chosen(t.id == *value).pad(self.pad).small().min_height(self.size.1);
                let one = one.margin_top(if t.gap { self.group } else { 0.0 });
                let here = t.id == *value;
                let r = one.holding(ui, |ui, cloth| {
                    icon(t.sym.0[if here { 2 } else { 0 }], 23.0).color(cloth.ink).show(ui);
                    line(t.label, kit::LABEL).color(cloth.ink).show(ui);
                    if t.count > 0 {
                        spring(ui);
                        number(t.count, kit::TEXT).color(cloth.ink.fade(0.85)).show(ui);
                    }
                    if t.new {
                        dot(ui);
                    }
                });
                if r.clicked {
                    *value = t.id;
                }
                shoulders.one(r.id, t.id == before);
            }
            if let Some(to) = shoulders.lead(ui, true) {
                *value = tabs[to].id;
            }
        });
        *value != before
    }
}

// --- fields

/// Words or a number to type, in a hole as the web game's fields. `wrong`: a red line at its foot.
pub struct Typed<'a> {
    pub id: Id,
    pub hint: &'a str,
    pub most: usize,
    pub accept: fn(char) -> bool,
    pub wrong: bool,
    pub right: bool,
    /// How high the field is.
    pub high: f32,
}

impl Typed<'_> {
    pub fn show(self, ui: &mut Ui, el: El, text: &mut String, after: impl FnOnce(&mut Ui)) -> FieldResponse {
        let mut out = None;
        let typing = ui.focused() == Some(self.id);
        let high = self.high;
        let el = el.height(high).pads(14.0, 0.0, 8.0, 0.0).gap(8.4).fill(kit::palette().slot).corners(kit::ROUND);
        el.show(ui, |ui| {
            if self.wrong {
                ui.canvas(block().cover(), |p, size| {
                    let r = size.to_rect();
                    let foot = rect(0.0, r.h - 4.0, r.w, 4.0);
                    p.clipped(foot, Corners::SQUARE, |p| p.shape(r, kit::ROUND, Color::hex(0xFF4D2E), None));
                });
            }
            let empty = text.is_empty();
            kit::place::field(ui, self.id, self.hint, Default::default());
            let f = field(text).id(self.id).style(kit::LABEL).plain();
            // The toolkit's own hint always stands at the left.
            let f = if self.right { f } else { f.placeholder(self.hint) };
            let f = f.max_chars(self.most).accept(self.accept);
            let f = if self.right { f.right() } else { f.whole() };
            // The toolkit's own line under a field in use is cut off: here the whole slot has an edge.
            block().height(high).expand(1.0).clip().show(ui, |ui| {
                // Under the field, which gets every press.
                if self.right && empty {
                    row().cover().justify(Justify::End).align(Align::Center).inert().show(ui, |ui| {
                        line(self.hint, kit::LABEL).color(kit::palette().soft).show(ui);
                    });
                }
                let el = |e: El| e.at(0.0, -3.0).size(Len::Pct(100.0), high + 6.0).pad_x(0.0);
                out = Some(f.with(el).show(ui));
            });
            after(ui);
            ui.canvas(block().cover(), |p, size| {
                let r = size.to_rect();
                if typing {
                    let edge = Border { width: 4.0, color: kit::CREAM };
                    p.shape(r.inset(-9.0), Corners::round(14.0), Fill::None, Some(edge));
                }
            });
        });
        // `show` builds its children before it returns.
        out.expect("the children were built")
    }
}

#[cfg(test)]
mod tests {
    use aim_ui::Options;
    use aim_ui::input::MouseButton;

    use super::*;

    #[test]
    fn a_press_does_what_it_said_when_it_began() {
        let mut ui = Ui::new(Options { system_fonts: false });
        ui.set_window(400, 200, 1.0);
        let mut now = 0.0;
        let mut frame = |ui: &mut Ui, price: u32| {
            let mut did = false;
            now += 0.1;
            ui.invalidate();
            ui.frame(now, |ui| {
                let r = block().at(0.0, 0.0).size(100.0, 50.0).key("buy").clickable().leaf(ui);
                did |= meant(ui, &r, ("open", price));
            });
            did
        };
        ui.event(Event::PointerMoved(vec2(20.0, 20.0)));
        assert!(!frame(&mut ui, 0) && !frame(&mut ui, 0));
        for (before, after, does) in [(0, 0, true), (0, 90, false), (90, 90, true), (90, 120, false)] {
            frame(&mut ui, before);
            frame(&mut ui, before);
            ui.event(Event::PointerDown(MouseButton::Left));
            assert!(!frame(&mut ui, before), "not before it is let go");
            assert!(!frame(&mut ui, after));
            ui.event(Event::PointerUp(MouseButton::Left));
            assert_eq!(frame(&mut ui, after), does, "{before} {after}");
        }
    }
}
