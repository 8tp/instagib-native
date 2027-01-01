//! A machine in front of the place it stands in: its baked picture, what moves on it, and the desk
//! with the controls, which are at the same spot on every machine.

use aim_ui::prelude::*;
use ig_items::count;
use ig_shell::kit::{self, Symbol, Tone, slab, symbols, words};

use crate::hall::{Hall, Info};
use crate::pen::{Pen, Put, rgba};
use crate::scene::{Level as Motions, Scene};
use crate::sounds::{BACK, CLICK};
use crate::spring::clamp01;

const SOFT: Color = Color::hex(0xF0DFEE);
/// A bottle cap: the crimped edge in a darker yellow under itself, and paper inside.
const CAP: &str = "M0-46c4 0 5 4 8.6 4.6S16-44.6 19.5-41.8s2.9 5.3 5.9 7.6 7.2 1.3 9.2 4.8-1 5.8 0 9.1 5.8 5 6.2 9-3.7 5.3-4 9 3.3 6 2.3 9.9-5.2 3.7-6.8 7.1.6 6.9-1.9 10-6.2 1.3-8.9 3.9-1.2 7.2-4.7 9.1-5.7-1.5-9.3-.6-5.1 5.6-9.1 5.6-5.5-4.7-9.1-5.6-5.8 2.5-9.3.6-2-6.5-4.7-9.1-6.4-.8-8.9-3.9-.3-6.6-1.9-10-5.800-3.2-6.8-7.1 2.6-6.2 2.3-9.9-4.4-5-4-9 5.2-5.7 6.2-9-2-5.6 0-9.1 6.2-2.5 9.2-4.8 2.4-4.8 5.9-7.6 7.3 1 10.900.4S-4-46 0-46z";

/// Words and numbers that do not change while somebody reads them.
const fn plain(size: f32) -> TextStyle {
    TextStyle { tabular: false, line_height: 1.0, ..words(size) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Between the purse and the big button.
    Desk,
    /// The big button.
    Go,
    /// Over the machine, and under everything else.
    Over,
    /// What can be pressed on the machine. The keyboard comes to it after the buttons.
    Pick,
}

#[derive(Default)]
pub struct Frame<'a> {
    pub back: &'a str,
    /// Why the big button can't be pressed.
    pub why: Option<&'a str>,
    /// The machine itself has the desk for a while.
    pub calm: bool,
}

/// How much smaller than the kit's own smallest: a machine is always whole.
pub fn fit(ui: &Ui) -> f32 {
    let w = ui.window();
    (w.x / 1440.0).min(w.y / 810.0).min(1.0)
}

/// The machine's own 1440x810, in the middle of the window.
pub fn room(ui: &Ui) -> (Vec2, f32) {
    let k = fit(ui);
    let w = ui.window() * (1.0 / k);
    (vec2((w.x - 1440.0) / 2.0, (w.y - 810.0) / 2.0), k)
}

pub fn show<S: Scene>(
    ui: &mut Ui,
    hall: &mut Hall,
    scene: &S,
    frame: Frame,
    mut part: impl FnMut(&mut Ui, &mut Hall, Part),
) {
    let base = scene.now();
    let (corner, k) = room(ui);
    let window = ui.window() * (1.0 / k);
    ui.canvas(block().cover().inert(), |g, _| {
        g.at(0.0, 0.0, 0.0, (k, k), |g| {
            let all = window.to_rect();
            around(g, all);
            let behind = |g: &mut Painter| {
                g.at(corner.x, corner.y, 0.0, (1.0, 1.0), |g| {
                    scene.behind(g, rect(-corner.x, -corner.y, window.x, window.y));
                });
            };
            // While it comes and goes it does so as one picture.
            if base.sky > 0.996 {
                behind(g);
            } else if base.sky > 0.004 {
                g.layer(all, base.sky, behind);
            }
        });
    });
    // It comes a little towards you.
    let t = if hall.level == Motions::Off { 1.0 } else { clamp01(hall.came / 0.26) };
    let come = if t < 1.0 { Curve::Bezier(0.2, 0.9, 0.3, 1.2).at(t) } else { 1.0 };
    let (at, s) = base.place();
    ui.zoomed(k, |ui| {
        let el = block().at(corner.x, corner.y).size(1440.0, 810.0).pivot(0.5, 0.55);
        let el = el.offset(at.x, at.y + 46.0 * (1.0 - come)).scale(s * (0.96 + 0.04 * come)).opacity(clamp01(come));
        el.key("machine").show(ui, |ui| {
            ui.canvas(block().cover().inert(), |g, _| {
                g.at(0.0, 0.0, 0.0, (k, k), |g| {
                    let cloth = base.shade * (1.0 - base.sky);
                    if cloth > 0.002 {
                        g.fill(rect(-1200.0, -400.0, 3840.0, 1610.0), rgba(base.shade_color, cloth));
                    }
                    let light = Put { dark: base.shade, shade: base.shade_color, ..Put::default() };
                    g.put_as(frame.back, 720.0, 405.0, light);
                    scene.draw(g);
                });
            });
            part(ui, hall, Part::Over);
            desk(ui, hall, &frame, &mut part);
            side(ui, hall);
            part(ui, hall, Part::Pick);
        });
    });
}

/// The place around it goes dark towards its edges.
fn around(g: &mut Painter, all: Rect) {
    // An ellipse of 120% by 95% of the window around its middle, as a circle that is squeezed.
    let (rx, ry) = (1.2 * all.w, 0.95 * all.h);
    let center = vec2(0.5 * all.w, 0.46 * all.h);
    g.at(center.x, center.y, 0.0, (1.0, ry / rx), |g| {
        let (top, bottom) = (-center.y * rx / ry, (all.h - center.y) * rx / ry);
        let r = rect(-center.x, top, all.w, bottom - top);
        // The radius is in fractions of the longer side.
        let long = r.w.max(r.h);
        let stops = Stops::two(kit::SHADE.alpha(0.2), kit::SHADE.alpha(0.6));
        g.fill(r, Fill::Radial { center: vec2(-r.x / r.w, -r.y / r.h), radius: rx / long, stops });
    });
}

fn desk(ui: &mut Ui, hall: &mut Hall, frame: &Frame, part: &mut impl FnMut(&mut Ui, &mut Hall, Part)) {
    let hidden = f32::from(u8::from(frame.calm));
    let fade = ui.animate(Id::global("casino desk fades"), 1.0 - hidden, Motion::linear(200.0));
    let down = ui.animate(Id::global("casino desk goes"), hidden * 30.0, Motion::curve(250.0, Curve::OUT));
    let around = |el: El| {
        if frame.calm { el.opacity(fade).offset(0.0, down).inert() } else { el.opacity(fade).offset(0.0, down) }
    };
    row().at(246.0, 711.0).size(948.0, 76.0).align(Align::Center).key("desk").show(ui, |ui| {
        around(row().width(168.0).rigid().pads(0.0, 5.0, 0.0, 0.0)).key("purse").show(ui, |ui| {
            if let Some(coins) = hall.purse() {
                purse(ui, coins);
            }
        });
        let tools = around(row().grow(1.0).gap(24.0).center()).key("tools");
        if fade > 0.0 {
            tools.show(ui, |ui| part(ui, hall, Part::Desk));
        } else {
            tools.leaf(ui);
        }
        row().width(214.0).rigid().justify(Justify::End).key("go").show(ui, |ui| {
            if let Some(why) = frame.why {
                // Right above the button, whatever its height is.
                let el = row().at(-20.0, -23.0).size(254.0, 22.0).center().inert();
                el.show(ui, |ui| {
                    line(why, plain(21.0)).color(SOFT).show(ui);
                });
            }
            part(ui, hall, Part::Go);
        });
    });
}

/// `public/ui/coin.svg`, as the shop draws it.
const COIN: Icon = Icon::new(
    "coin",
    r##"<svg viewBox="0 0 286 300"><path fill="#241630" d="M276.5 121.6C293.2 200.2 246.6 276.7 172.3 292.5C98.0 308.3 24.2 257.4 7.5 178.8C-9.2 100.2 37.5 23.7 111.8 7.9C186.1 -7.9 259.8 43.0 276.5 121.6Z"></path><path fill="#cf8f0c" d="M263.8 124.3C279.0 195.9 236.8 265.5 169.6 279.8C102.3 294.1 35.5 247.7 20.2 176.1C5.0 104.5 47.2 34.9 114.5 20.6C181.7 6.3 248.6 52.7 263.8 124.3Z"></path><path fill="#f5b91f" d="M255.5 126.1C271.4 200.9 231.3 272.8 165.9 286.7C100.6 300.6 34.7 251.2 18.8 176.4C2.9 101.6 43.0 29.7 108.3 15.8C173.7 1.9 239.6 51.3 255.5 126.1Z"></path><path fill="#e09800" d="M222.6 135.1C234.8 192.4 204.0 247.5 153.7 258.1C103.5 268.8 52.9 231.0 40.7 173.8C28.5 116.5 59.4 61.4 109.6 50.8C159.9 40.1 210.5 77.9 222.6 135.1Z"></path><path fill="#fbf0dc" d="M146 58 58 166l49 11-6 74 94-109-52-10Z"></path></svg>"##,
);

fn purse(ui: &mut Ui, coins: i64) {
    const SIZE: f32 = 34.0;
    // The coin is a little less wide than high.
    row().rigid().gap(0.25 * SIZE).offset(-0.9, 0.0).align(Align::Center).show(ui, |ui| {
        icon(COIN, 1.12 * SIZE).show(ui);
        let below = Shadow { offset: vec2(0.0, 3.0), ..Shadow::glow(0.0, rgba(0x1B0C2A, 0.55)) };
        let style = TextStyle { line_height: 1.0, ..words(SIZE) };
        line(&count(coins as u64), style).color(kit::CREAM).shadow(below).show(ui);
    });
}

fn side(ui: &mut Ui, hall: &mut Hall) {
    col().at(1262.0, 168.0).gap(18.0).key("side").show(ui, |ui| {
        if square(ui, symbols::CLOSE, Tone::Paper, (50.0, 48.0), false).clicked {
            hall.cue(BACK);
            hall.leave = true;
        }
        let i = slab("i").style(words(28.0)).pad(0.0).center().small().size(50.0, 48.0).key("i");
        if i.show(ui).clicked {
            hall.cue(CLICK);
            hall.info = Some(Info::Pays);
            ui.again();
        }
    });
}

/// A small slab with nothing but a symbol.
#[track_caller]
pub fn square(ui: &mut Ui, sym: Symbol, tone: Tone, (w, h): (f32, f32), off: bool) -> Response {
    // Symbols are 1.3 times as high as the words: 20.
    let s = slab("").sym(sym).style(words(15.4)).tone(tone).pad(0.0).center().small().size(w, h).min_height(h);
    s.off(off).show(ui)
}

// --- what is set

/// Minus and plus on both sides of a number. `all`: the ones there are. Some: another one now.
#[track_caller]
pub fn counter(ui: &mut Ui, hall: &mut Hall, word: &str, value: i64, all: &[i64], off: bool, cap: bool) -> Option<i64> {
    let at = all.iter().position(|v| *v == value).unwrap_or(0);
    let mut to = None;
    col().key(word.to_owned()).gap(3.0).align(Align::Center).rigid().show(ui, |ui| {
        line(word, plain(23.0)).color(SOFT).show(ui);
        row().gap(8.0).align(Align::Center).show(ui, |ui| {
            if square(ui, symbols::MINUS, Tone::Plum, (44.0, 42.0), off || at == 0).clicked {
                to = Some(at - 1);
            }
            if cap {
                bottle_cap(ui, value);
            } else {
                row().min_width(44.0).center().show(ui, |ui| {
                    line(&value.to_string(), plain(30.0)).color(kit::CREAM).show(ui);
                });
            }
            if square(ui, symbols::PLUS, Tone::Plum, (44.0, 42.0), off || at + 1 >= all.len()).clicked {
                to = Some(at + 1);
            }
        });
    });
    let to = to.filter(|i| *i < all.len())?;
    if cap {
        hall.cue_at("bet-step", to as f32);
    } else {
        hall.cue(CLICK);
    }
    ui.again();
    Some(all[to])
}

/// The bet lies there as a bottle cap: crimped edge, printed inside.
fn bottle_cap(ui: &mut Ui, value: i64) {
    block().size(58.0, 42.0).rigid().show(ui, |ui| {
        ui.canvas(block().at(0.0, -6.0).size(58.0, 58.0).inert(), |g, size| {
            thread_local! {
                static EDGE: Path = Path::svg(CAP);
            }
            EDGE.with(|edge| {
                let k = size.x / 100.0;
                g.at(size.x / 2.0, size.y / 2.0, 0.0, (k, k), |g| {
                    g.path(edge, vec2(0.0, 4.0), Ink::Fill, Color::hex(0xB36A00));
                    g.path(edge, Vec2::ZERO, Ink::Fill, kit::YELLOW);
                    g.disc(0.0, 0.0, 32.0, Color::hex(0xFFF3D6));
                    g.ring(0.0, 0.0, 32.0, 2.5, Color::hex(0xE59A00));
                });
            });
        });
        row().at(0.0, -6.0).size(58.0, 58.0).center().inert().show(ui, |ui| {
            line(&value.to_string(), plain(25.0)).color(Color::hex(0x241630)).show(ui);
        });
    });
}

/// A few choices of one kind, the chosen one in paper.
#[track_caller]
pub fn few<T: Copy + PartialEq>(
    ui: &mut Ui,
    hall: &mut Hall,
    word: &str,
    value: T,
    all: &[(T, &str)],
    off: bool,
) -> Option<T> {
    let mut to = None;
    col().key(word.to_owned()).gap(3.0).align(Align::Center).rigid().show(ui, |ui| {
        line(word, plain(23.0)).color(SOFT).show(ui);
        row().gap(8.0).align(Align::Center).show(ui, |ui| {
            for (i, (v, name)) in all.iter().enumerate() {
                let here = *v == value;
                let s = slab(name).key(i).style(plain(21.0)).chosen(here).small().pad(12.0).center().min_height(42.0);
                if s.off(off && !here).show(ui).clicked {
                    to = Some(*v);
                }
            }
        });
    });
    if to.is_some() {
        hall.cue(CLICK);
        ui.again();
    }
    to
}

// --- the big button

pub struct Go<'a> {
    pub words: &'a str,
    pub tone: Tone,
    pub wide: f32,
    pub off: bool,
    pub down: bool,
}

const LIP: f32 = 9.0;

/// True: it was pressed.
#[track_caller]
pub fn go(ui: &mut Ui, go: Go) -> bool {
    go_with(ui, go, |_, _| {})
}

#[track_caller]
pub fn go_with(ui: &mut Ui, go: Go, more: impl FnOnce(&mut Ui, Color)) -> bool {
    let el = row().size(go.wide, 62.0).rigid().quiet_focus().key(("go", go.words.chars().next()));
    let id = el.resolve_id(ui, std::panic::Location::caller());
    let seen = ui.peek(id);
    let (face, hover, lip, ink) = match go.tone {
        _ if go.off => (0x3B2A4A, 0x3B2A4A, 0x2A1E35, 0xB3A3BD),
        Tone::Paper => (0xFBF0DC, 0xFFFAF0, 0xC3A184, 0x241630),
        _ => (0xFFC71F, 0xFFD95C, 0xC67C00, 0x241630),
    };
    let down = go.down || (seen.pressed && !go.off);
    let face = if seen.hovered && !go.off { hover } else { face };
    let face = ui.animate_color(id.child("face"), Color::hex(face), Motion::linear(90.0));
    let way = Motion::curve(if down { 80.0 } else { 120.0 }, Curve::OUT);
    let sink = ui.animate(id.child("sink"), if down { LIP } else { 0.0 }, way);
    let el = if go.off { el.id(id) } else { el.id(id).clickable() };
    let r = el.show(ui, |ui| {
        ui.canvas(block().cover().inert(), |p, size| {
            let r = size.to_rect();
            if !go.off {
                let up = 1.0 - sink / LIP;
                let shade = Shadow {
                    offset: vec2(0.0, LIP + 4.0 + 3.0 * up),
                    blur: 10.0 + 16.0 * up,
                    spread: 0.0,
                    color: Color::hex(0x1E0E2A).alpha(0.34),
                };
                p.shadow(r, kit::ROUND, shade);
            }
            p.shape(r.translate(vec2(0.0, LIP)), kit::ROUND, Color::hex(lip), None);
            p.shape(r.translate(vec2(0.0, sink)), kit::ROUND, face, None);
            if seen.focus_visible {
                let edge = Border { width: 4.0, color: kit::CREAM };
                p.shape(r.translate(vec2(0.0, sink)).inset(-9.0), Corners::round(14.0), Fill::None, Some(edge));
            }
        });
        row().cover().center().offset(0.0, sink).inert().show(ui, |ui| {
            if !go.words.is_empty() {
                line(go.words, TextStyle { tabular: false, ..kit::big(42.0) }).color(Color::hex(ink)).show(ui);
            }
            more(ui, Color::hex(ink));
        });
    });
    r.clicked && !go.off
}
