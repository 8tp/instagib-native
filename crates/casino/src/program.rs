//! The "i" page: a printed program that lies over the machine. What pays, what the odds are, and
//! where to check a past round. Every word comes from the machine's own table (`book.json`).

use aim_ui::prelude::*;
use ig_shell::kit::{self, Tone, big, symbols};

use crate::book::{Program, book};
use crate::frame::{room, square};
use crate::hall::{Hall, Info};
use crate::pen::{Pen, Put, rgba};
use crate::sounds::BACK;
use crate::wire::Game;

pub const INK: Color = Color::hex(0x241630);
pub const TOMATO: Color = Color::hex(0xD8391F);
pub const PRICE: Color = Color::hex(0xC9331B);
pub const PALE: Color = Color::hex(0x6D5262);
pub const RULE: Color = Color::hex(0xE6D5B8);
/// The thick edge of the paper.
const EDGE: Color = Color::hex(0x8D6F55);

/// Where the program's two pages meet: the pictures need more room than the words.
const FOLD: f32 = 570.0;
/// How high the two are, and how high they were meant to be: the bag stands where that ends.
const HIGH: f32 = 687.5;
const MEANT: f32 = 672.0;

pub fn print(size: f32) -> TextStyle {
    TextStyle { tabular: false, ..kit::words(size) }
}

/// What lies over the machine: everything behind is out of reach. `body` is built in the machine's
/// own 1440x810. True: it is to be closed.
pub fn sheet(ui: &mut Ui, hall: &mut Hall, body: impl FnOnce(&mut Ui) -> bool) -> bool {
    let (mut aside, mut back) = (false, false);
    ui.float("casino page", Level::Dialog, Place::Window, true, |ui| {
        let veil = block().cover().fill(rgba(0x1B0C2A, 0.62)).block_pointer().clickable_only().cursor(Cursor::Arrow);
        aside |= veil.key("veil").leaf(ui).clicked;
        back |= ui.shortcut(NamedKey::Escape);
        let (corner, k) = room(ui);
        ui.zoomed(k, |ui| {
            block().at(corner.x, corner.y).size(1440.0, 810.0).key("page").show(ui, |ui| back |= body(ui));
        });
    });
    if back {
        hall.cue(BACK);
    }
    aside || back
}

/// Draws the bag somebody left on the program, or what it throws.
fn bag(g: &mut Painter, lower: f32, how: Put) {
    let Some(whole) = book().pic("popcorn").map(|p| p.whole) else { return };
    let s = 128.0 / whole.w;
    let (x, y) = (1048.0 + 96.0 - 64.0, MEANT + 60.0 - whole.h * s / 2.0);
    let middle = whole.center() * s;
    g.at(x, y + lower, 9_f32.to_radians(), (1.0, 1.0), |g| {
        g.put_as("popcorn", -middle.x, -middle.y, Put { s, ..how });
    });
}

/// The paper itself, and the edge and the shadow of all that lies there.
fn paper(ui: &mut Ui, two: bool) {
    ui.canvas(block().cover().inert(), |p, size| {
        let r = size.to_rect();
        p.slab(rect(r.w - 32.0, -11.0, 52.0, 55.0), 6.0, EDGE);
        let round = Corners::round(7.0);
        let soft = Shadow { offset: vec2(0.0, 35.0), blur: 30.0, spread: 0.0, color: rgba(0x140622, 0.55) };
        p.shadow(r, round, soft);
        p.shape(r.translate(vec2(0.0, 9.0)), round, EDGE, None);
        if !two {
            p.shape(r, round, Color::hex(0xFBF0DC), None);
            return;
        }
        // Two pages that bend into the fold.
        p.clipped(r, round, |p| {
            let left = [(0.82, Color::hex(0xFBF0DC)), (0.97, Color::hex(0xECDCC0)), (1.0, Color::hex(0xD9C5A6))];
            p.across(rect(0.0, 0.0, FOLD, r.h), &left);
            let right = [(0.0, Color::hex(0xDFCCAE)), (0.03, Color::hex(0xF1E3C9)), (0.16, Color::hex(0xFDF4E2))];
            p.across(rect(FOLD, 0.0, r.w - FOLD, r.h), &right);
        });
    });
}

/// A title in the big face, a word at the far end, and a line under both.
pub fn header(ui: &mut Ui, title: &str, by: &str) {
    col().key("header").show(ui, |ui| {
        row().justify(Justify::Between).pads(0.0, 0.0, 0.0, 9.0).show(ui, |ui| {
            line(&title.to_uppercase(), big(56.0)).color(TOMATO).show(ui);
            col().pads(0.0, 32.0, 0.0, 0.0).show(ui, |ui| line(by, print(19.0)).color(INK).show(ui));
        });
        block().height(4.0).fill(INK).leaf(ui);
    });
}

/// A picture as it is printed on the reels.
fn framed(ui: &mut Ui, pic: &str, wide: f32) {
    ui.canvas(block().size(wide, wide * 115.0 / 148.4).rigid(), |p, size| {
        let r = size.to_rect();
        p.shape(r.translate(vec2(0.0, 3.0)), Corners::round(5.0), rgba(0x241630, 0.32), None);
        p.clipped(r, Corners::round(5.0), |p| p.sheet(pic, r, 1.0));
    });
}

fn facts(ui: &mut Ui, all: &[(String, String)]) {
    col().key("facts").show(ui, |ui| {
        block().height(4.0).fill(INK).leaf(ui);
        row().gap(10.0).pads(0.0, 15.0, 0.0, 0.0).show(ui, |ui| {
            for (i, (what, how)) in all.iter().enumerate() {
                let el = col().key(i);
                let el = if i < 2 { el.grow(1.0).expand(1.0) } else { el.rigid() };
                el.show(ui, |ui| {
                    line(what, print(17.0)).color(PALE).show(ui);
                    line(how, print(31.0)).color(INK).show(ui);
                });
            }
        });
    });
}

/// "Check a past roll", underlined. True: it was pressed.
fn check(ui: &mut Ui, words: &str, side: Justify) -> bool {
    let mut pressed = false;
    row().justify(side).key("check").show(ui, |ui| {
        let link = col().pad_y(4.0).rigid().clickable().key("link").show(ui, |ui| {
            line(words, print(17.0).line_height(1.0)).color(PALE).show(ui);
            block().at(0.0, 22.0).width(pct(100.0)).height(1.2).fill(PALE).leaf(ui);
        });
        pressed = link.clicked;
    });
    pressed
}

/// The way out, over the corner of the paper.
pub fn way_out(ui: &mut Ui, wide: f32) -> bool {
    let mut shut = false;
    row().at(wide + 20.0 - 52.0, -20.0).key("way out").show(ui, |ui| {
        let r = square(ui, symbols::CLOSE, Tone::Yellow, (52.0, 50.0), false);
        shut = r.clicked;
        first(ui, r.id);
    });
    shut
}

/// The keyboard starts here, once.
fn first(ui: &mut Ui, id: Id) {
    #[derive(Default)]
    struct Began(bool);
    if !std::mem::replace(&mut ui.memory::<Began>(id).0, true) {
        ui.focus_quietly(id);
    }
}

/// One page of paper as high as what is on it.
pub fn one_page(ui: &mut Ui, body: impl FnOnce(&mut Ui)) -> bool {
    let mut shut = false;
    block().at(420.0, 96.0).width(600.0).rotate(-0.6).key("paper").show(ui, |ui| {
        paper(ui, false);
        col().width(600.0).gap(18.0).pads(38.0, 34.0, 38.0, 28.0).key("words").show(ui, body);
        shut = way_out(ui, 600.0);
    });
    shut
}

pub fn view(ui: &mut Ui, hall: &mut Hall, game: Game) {
    let Some(program) = book().program(game, hall.bet_on_page(game)).or_else(|| book().program(game, 25)) else {
        hall.info = None;
        return;
    };
    let mut past = false;
    let shut = sheet(ui, hall, |ui| {
        if program.pays.is_empty() {
            one_page(ui, |ui| past = page(ui, program))
        } else {
            two_pages(ui, program, &mut past)
        }
    });
    if shut {
        hall.info = None;
        ui.again();
    } else if past {
        hall.info = Some(Info::Past);
        ui.again();
    }
}

fn page(ui: &mut Ui, p: &Program) -> bool {
    header(ui, &p.title, &p.by);
    let columns = if p.wide { 2 } else { 1 };
    grid(&[Track::Fr(1.0), Track::Fr(1.0)][..columns]).gaps(34.0, 0.0).key("rows").show(ui, |ui| {
        for (i, (what, pays)) in p.rows.iter().enumerate() {
            col().key(i).show(ui, |ui| {
                // Words alone stand on one line, beside a picture they have its middle.
                let el = row().pad_y(7.0).gap(12.0).grow(1.0);
                let el =
                    if p.pics.is_empty() { el.align(Align::Baseline).height(43.5) } else { el.align(Align::Center) };
                el.show(ui, |ui| {
                    if let Some(pic) = p.pics.get(i) {
                        framed(ui, pic, 74.0);
                    }
                    line(what, print(25.0)).color(INK).show(ui);
                    spring(ui);
                    let style = TextStyle { line_height: 1.0, ..kit::words(28.0) };
                    line(pays, style).color(PRICE).show(ui);
                });
                block().height(2.0).fill(RULE).leaf(ui);
            });
        }
    });
    for (i, words) in p.text.iter().enumerate() {
        // A hair wider than the page is: gaps between words are finer on the web, and one line just fits.
        text(words, print(23.0).line_height(1.25)).color(INK).width(526.0).key(("text", i)).show(ui);
    }
    facts(ui, &p.facts);
    check(ui, &p.check, Justify::Center)
}

fn two_pages(ui: &mut Ui, p: &Program, past: &mut bool) -> bool {
    let mut shut = false;
    block().at(196.0, 66.0).size(1048.0, HIGH).rotate(-0.6).key("paper").show(ui, |ui| {
        paper(ui, true);
        block().at(0.0, 0.0).size(FOLD, HIGH).key("left").show(ui, |ui| left(ui, p));
        col().at(FOLD, 0.0).size(1048.0 - FOLD, HIGH).gap(24.0).pads(38.0, 42.0, 38.0, 28.0).key("right").show(
            ui,
            |ui| {
                col().gap(24.0).grow(1.0).key("more").show(ui, |ui| {
                    for (i, m) in p.more.iter().enumerate() {
                        row().key(i).gap(18.0).align(Align::Center).show(ui, |ui| {
                            framed(ui, &m.pic, 138.0);
                            col().gap(3.0).grow(1.0).show(ui, |ui| {
                                line(&m.name, TextStyle { line_height: 1.0, ..print(30.0) }).color(PRICE).show(ui);
                                text(&m.text, print(21.0).line_height(1.2)).color(INK).show(ui);
                            });
                        });
                    }
                });
                facts(ui, &p.facts);
                *past = check(ui, &p.check, Justify::Start);
            },
        );
        // A bag somebody left there.
        ui.canvas(block().cover().inert(), |g, _| {
            bag(g, 9.0, Put { dark: 1.0, shade: 0x8D6F55, ..Put::default() });
            bag(g, 0.0, Put::default());
        });
        shut = way_out(ui, 1048.0);
    });
    shut
}

fn left(ui: &mut Ui, p: &Program) {
    col().at(38.0, 34.0).width(FOLD - 76.0).gap(18.0).show(ui, |ui| {
        header(ui, &p.title, &p.by);
        grid(&[Track::Fr(1.0), Track::Fr(1.0)]).gaps(20.0, 13.0).key("pays").show(ui, |ui| {
            for (i, (pic, name, pays)) in p.pays.iter().enumerate() {
                row().key(i).gap(13.0).align(Align::Center).show(ui, |ui| {
                    framed(ui, pic, 98.0);
                    col().show(ui, |ui| {
                        line(name, print(23.0)).color(INK).show(ui);
                        row().show(ui, |ui| {
                            for (i, v) in pays.iter().enumerate() {
                                col().key(i).width(42.0).show(ui, |ui| {
                                    let small = print(15.0).line_height(1.05);
                                    line(["5", "4", "3"][i], small).color(Color::hex(0x7D6063)).show(ui);
                                    line(&v.to_string(), kit::words(22.0).line_height(1.05)).color(PRICE).show(ui);
                                });
                            }
                        });
                    });
                });
            }
        });
    });
    // The lines, each as a small window with its places marked.
    ui.canvas(block().cover().inert(), |g, _| {
        let (wide, k) = (84.0, 84.0 / 50.0);
        let high = 30.0 * k;
        let rows = p.lines.len().div_ceil(5) as f32;
        let top = HIGH - 74.0 - rows * high - (rows - 1.0) * 14.0;
        for (i, l) in p.lines.iter().enumerate() {
            let (x, y) = (38.0 + (i % 5) as f32 * (wide + 16.0), top + (i / 5) as f32 * (high + 14.0));
            for (reel, on) in l.iter().enumerate() {
                for r in 0..3 {
                    let at =
                        rect(x + (reel as f32 * 10.0 + 1.0) * k, y + (r as f32 * 10.0 + 1.0) * k, 8.0 * k, 8.0 * k);
                    g.slab(at, 1.4 * k, if r == *on { TOMATO } else { RULE });
                }
            }
        }
    });
    row().inset(38.0, Len::Auto, 48.0, 30.0).key("rule").show(ui, |ui| {
        text(&p.rule, print(21.0).line_height(1.2)).color(INK).show(ui);
    });
}
