//! Ranked: somebody is found. Ten seconds to press Ready, and one map each may ban. Over the menu it
//! fills the screen; over a match it is a panel at the right edge, played with the keys, so that the
//! mouse stays where it is. `src/screens/RankedFound.tsx`, `Called.tsx`, `use-ranked.ts`.

use aim_ui::input::{Code, KeyPress};
use aim_ui::prelude::*;
use aim_ui::ui::{Level, Place};
use ig_items::{Loadout, count};
use ig_shell::kit::{self, CONTROL, LABEL, LABEL_L, MID, NIGHT, SHADE, Tone, YELLOW, big, slab, symbols, words};
use ig_shell::{Cx, Page, portrait};

use crate::You;
use crate::known::known;
use crate::line::{Found, RankedLine};
use crate::parts::{badge_pad, cap, standing};
use crate::ranked::minutes;

/// From the floor to the head of a robot.
const TALL: f32 = portrait::ROBOT * 1.5 * 460.0;
const WALK: f64 = 0.42;
const RED: Color = Color::hex(0xC03E2F);
/// For lines under others: `--k-cell-s`.
const SMALL: TextStyle = CONTROL;

/// What a key means while the question is up: none of these does anything in the game.
#[derive(Debug, PartialEq)]
enum Means {
    Ready,
    Strike(usize),
}

fn means(press: &KeyPress, f: &Found) -> Option<Means> {
    use Code::*;
    if !press.down || press.repeat || press.command() {
        return None;
    }
    // Answered: Enter is the chat's again.
    if press.is(NamedKey::Enter) {
        return (!f.you).then_some(Means::Ready);
    }
    let digits = [Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9];
    let pad = [Numpad1, Numpad2, Numpad3, Numpad4, Numpad5, Numpad6, Numpad7, Numpad8, Numpad9];
    let nth = digits.iter().position(|d| *d == press.code).or(pad.iter().position(|d| *d == press.code))?;
    (nth < f.maps.len()).then_some(Means::Strike(nth))
}

/// A key while the question is up. True: it was for us.
pub fn key(line: &mut RankedLine, press: &KeyPress, cx: &mut Cx) -> bool {
    if line.going.is_some() {
        return false;
    }
    let Some(means) = line.found.as_ref().and_then(|f| means(press, f)) else { return false };
    match means {
        Means::Ready => line.ready(cx),
        Means::Strike(nth) => line.strike(cx, nth),
    }
    true
}

#[derive(Default)]
pub struct Over {
    /// Which question is on the screen, and since when.
    at: (String, f64),
    /// Our rating, for beside theirs. None: still placing, or not known.
    pub rating: Option<f64>,
}

impl Over {
    pub fn view(&mut self, page: Page, ui: &mut Ui, cx: &mut Cx, you: &You, line: &mut RankedLine) {
        let Some(f) = &line.found else {
            self.at.0.clear();
            let playing = matches!(page, Page::Match | Page::Pause | Page::Results);
            if playing
                && !line.said
                && let Some(s) = line.searching
            {
                looking(page, ui, cx, line, s.since);
            }
            return;
        };
        let new = self.at.0 != f.id;
        if new {
            self.at = (f.id.clone(), cx.now);
        }
        ui.keep_animating();
        if f.small {
            small(ui, cx, line);
        } else {
            self.full(ui, cx, you, line, new);
        }
    }

    fn full(&self, ui: &mut Ui, cx: &mut Cx, you: &You, line: &mut RankedLine, new: bool) {
        let before = kit::palette();
        kit::wear(&kit::MENU);
        ui.float("career-found", Level::Dialog, Place::Window, true, |ui| {
            let mut press = None;
            ui.take_key(|k| {
                press = Some(k.clone());
                false
            });
            if press.is_some_and(|k| key(line, &k, cx)) {
                ui.take_key(|_| true);
            }
            if ui.shortcut(NamedKey::Escape) && line.found.as_ref().is_some_and(|f| !f.you) {
                cx.sound("back");
                line.cancel(cx);
            }
            let Some(f) = line.found.clone() else { return };
            let all = block().cover().block_pointer().fill(SHADE).enter(Transition::fade(160.0));
            all.show(ui, |ui| self.page(ui, cx, you, line, &f, new));
        });
        kit::wear(&before);
    }

    fn page(&self, ui: &mut Ui, cx: &mut Cx, you: &You, line: &mut RankedLine, f: &Found, new: bool) {
        let kit::Room { w, h, edge } = kit::room(ui);
        kit::image(ui, block().cover(), "career/street");
        ui.canvas(block().cover(), |p, size| {
            let stops = [(0.0, 0.86), (0.45, 0.62), (1.0, 0.8)].map(|(at, a)| (at, SHADE.alpha(a)));
            p.gradient(size.to_rect(), Corners::SQUARE, 180.0, &stops);
        });
        let going = line.going.as_ref().map(|g| g.map.clone());
        row().inset(edge, 34.0, edge, Len::Auto).height(98.0).align(Align::End).show(ui, |ui| {
            kit::on_picture("Match found", big(98.0)).show(ui);
            spring(ui);
            if going.is_none() {
                let left = f.seconds(cx.clock);
                crate::parts::count_on_picture(left, big(98.0)).show(ui);
                let words = if left == 1 { "second" } else { "seconds" };
                kit::on_picture(words, LABEL_L).margin_left(10.0).margin_bottom(9.0).show(ui);
            }
        });
        let since = (cx.now - self.at.1) / WALK;
        let mine = if f.placement.is_some() { None } else { self.rating };
        who(ui, 24.0, h, -1.0, since, &you.name, &you.looks, (mine, f.you, false));
        let theirs = (f.opponent.rating, f.they, f.opponent.aim.as_deref() == Some("pad"));
        who(ui, w - 324.0, h, 1.0, since, &f.opponent.name, &f.opponent.looks, theirs);

        let wide = w - 680.0;
        col().at(340.0, 212.0).width(wide).gap(16.0).show(ui, |ui| {
            let title = if going.is_some() { "Both ready" } else { "Ban one map" };
            row().justify(Justify::Center).show(ui, |ui| kit::on_picture(title, LABEL_L).show(ui));
            row().gap(16.0).align(Align::Stretch).show(ui, |ui| {
                for (i, map) in f.maps.iter().enumerate() {
                    if map_slab(ui, i, map, f, going.as_deref(), false) {
                        line.strike(cx, i);
                        ui.focus_quietly(ready_id());
                    }
                }
            });
        });

        let foot = col().inset(340.0, Len::Auto, 340.0, 96.0).gap(24.0).align(Align::Center);
        foot.show(ui, |ui| {
            let about = about(f);
            if !about.is_empty() {
                kit::on_picture(&about, LABEL_L).show(ui);
            }
            row().gap(18.0).align(Align::Stretch).show(ui, |ui| {
                ready(ui, cx, line, f, going.as_deref());
                if !f.you && slab("Cancel").center().show(ui).clicked {
                    cx.sound("back");
                    line.cancel(cx);
                }
            });
        });
        if going.is_none() {
            run_out(ui, f, cx.clock, 10.0, YELLOW);
        }
        if new {
            ui.focus(ready_id());
        }
    }
}

fn ready_id() -> Id {
    Id::global("career-ready")
}

fn about(f: &Found) -> String {
    match f.placement {
        Some(p) => format!("Placement {} of {}", p.n, p.of),
        None => known().worth(f.counts).into(),
    }
}

/// How long there is still, along the lower edge.
fn run_out(ui: &mut Ui, f: &Found, clock: f64, high: f32, color: Color) {
    let share = ((f.until - clock) / f.whole).clamp(0.0, 1.0) as f32;
    let el = block().inset(0.0, Len::Auto, 0.0, 0.0).height(high);
    ui.canvas(el, |p, size| p.fill(rect(0.0, 0.0, size.x * share, size.y), color));
}

fn ready(ui: &mut Ui, cx: &mut Cx, line: &mut RankedLine, f: &Found, going: Option<&str>) {
    let words = match going {
        Some(map) => known().map(map).to_owned(),
        None if f.you => format!("Waiting for {}", f.opponent.name),
        None => String::new(),
    };
    let tone = if f.you { Tone::Plum } else { Tone::Yellow };
    let (high, style) = match (f.small, f.you) {
        (true, _) => (46.0, LABEL),
        (false, true) => (92.0, LABEL_L),
        (false, false) => (92.0, kit::words(38.0)),
    };
    let one = slab(&words).id(ready_id()).tone(tone).style(style).center().off(f.you).min_height(high);
    let one = if f.small { one } else { one.min_width(360.0) };
    let r = one.holding(ui, |ui, cloth| {
        if words.is_empty() {
            text("Ready", style).color(cloth.ink).show(ui);
            // Half a letter from the word.
            let gap = row().margin_left(0.5 * style.size - 12.0);
            gap.show(ui, |ui| cap(ui, "Enter", if f.small { 14.0 } else { 19.0 }, 34.0));
        }
    });
    if r.clicked {
        cx.sound("go");
        line.ready(cx);
    }
}

/// True: it was pressed.
fn map_slab(ui: &mut Ui, nth: usize, map: &str, f: &Found, going: Option<&str>, small: bool) -> bool {
    let struck = going.is_none() && f.strike.as_deref() == Some(map);
    let next = going == Some(map);
    let pale = going.is_some() && !next;
    let tone = if next { Tone::Paper } else { Tone::Plum };
    let mut one = slab("").key(map).tone(tone).small();
    one = if small {
        one.pads(8.0, 4.0, 8.0, 4.0).min_height(46.0)
    } else {
        one.pads(12.0, 0.0, 8.0, 0.0).size(242.6, 248.0)
    };
    if pale {
        one = one.with(|e| e.opacity(0.3));
    }
    let picture = format!("{map}.card");
    let draw = |ui: &mut Ui, el: El, cross: f32| {
        el.fill(NIGHT).center().show(ui, |ui| {
            // What is banned has lost its light.
            kit::image(ui, block().cover().opacity(if struck { 0.28 } else { 1.0 }), &picture);
            if struck {
                icon(symbols::CLOSE.0[0], cross).color(RED).show(ui);
            }
        });
    };
    let name = |ui: &mut Ui, style: TextStyle, ink: Color| {
        let ink = if struck { ink.fade(0.6) } else { ink };
        row().expand(1.0).show(ui, |ui| {
            block().show(ui, |ui| {
                line(known().map(map), style).color(ink).max_lines(1).show(ui);
                if struck {
                    let y = style.size * 0.62;
                    block().inset(0.0, y, 0.0, Len::Auto).height(style.size * 0.07).fill(ink).leaf(ui);
                }
            });
        });
        if going.is_none() {
            let nth = ["1", "2", "3", "4", "5", "6", "7", "8", "9"].get(nth).copied().unwrap_or("");
            cap(ui, nth, 19.0, 32.3);
        }
    };
    let r = one.holding(ui, |ui, cloth| {
        if small {
            draw(ui, block().size(74.0, 38.0).rigid(), 34.0);
            return name(ui, CONTROL, cloth.ink);
        }
        col().gap(10.0).expand(1.0).pads(0.0, 8.0, 0.0, 8.0).show(ui, |ui| {
            draw(ui, block().height(190.0).rigid(), 92.0);
            row().height(32.0).pads(4.0, 0.0, 0.0, 0.0).show(ui, |ui| name(ui, MID, cloth.ink));
        });
    });
    r.clicked && going.is_none()
}

/// One of the two, walking in from their side. `side`: -1 is ours, at the left.
#[allow(clippy::too_many_arguments)]
fn who(
    ui: &mut Ui,
    x: f32,
    h: f32,
    side: f32,
    since: f64,
    name: &str,
    looks: &Loadout,
    (rating, ready, pad): (Option<f64>, bool, bool),
) {
    let (x_off, up, lean) = if ui.reduced_motion() { (0.0, 0.0, 0.0) } else { walk(since as f32) };
    let (flat, turn) = if side < 0.0 { ("career/you", 1.1) } else { ("career/them", -0.5) };
    let feet = h - 96.0 - 93.0;
    let el = block().at(x, feet - 460.0).size(300.0, 460.0).offset(side * x_off * 300.0, -up).rotate(lean);
    standing(ui, el, &portrait::robot(name, looks, flat, None, turn, 900), TALL);
    col().inset(x, feet + 14.0, Len::Auto, Len::Auto).width(300.0).align(Align::Center).gap(6.0).show(ui, |ui| {
        row().gap(8.0).height(41.0).show(ui, |ui| {
            kit::on_picture(name, words(34.0)).max_lines(1).show(ui);
            if pad {
                badge_pad(ui, 34.0);
            }
        });
        row().gap(10.0).height(32.0).show(ui, |ui| {
            if ready {
                icon(symbols::CHECK.0[0], 32.0).color(YELLOW).show(ui);
                kit::on_picture("Ready", LABEL_L).color(YELLOW).show(ui);
            } else {
                kit::on_picture(&rated(rating), LABEL_L).show(ui);
            }
        });
    });
}

fn rated(rating: Option<f64>) -> String {
    rating.map_or("Placement".into(), |r| count(r.max(0.0) as u64))
}

/// Three steps in from the side: how far off still (in widths), how high, and how much it leans.
fn walk(t: f32) -> (f32, f32, f32) {
    const EASE: Curve = Curve::Bezier(0.2, 0.7, 0.3, 1.0);
    const STEPS: [f32; 7] = [0.0, 0.17, 0.33, 0.5, 0.67, 0.83, 1.0];
    if t >= 1.0 {
        return (0.0, 0.0, 0.0);
    }
    let i = STEPS.iter().rposition(|s| *s <= t).unwrap_or(0).min(5);
    let part = EASE.at((t - STEPS[i]) / (STEPS[i + 1] - STEPS[i]));
    // Every second one is a foot in the air.
    let up = if i % 2 == 0 { part } else { 1.0 - part };
    (1.1 * (1.0 - EASE.at(t)), 9.0 * up, 1.6 * up)
}

// --- at the right edge of a match

fn panel(ui: &mut Ui, el: El, foot: f32, body: impl FnOnce(&mut Ui)) {
    let before = kit::palette();
    kit::wear_match();
    let el = el.key("career-panel").round(5.0).clip().fill(NIGHT.alpha(0.86)).pads(14.0, 14.0, 14.0, foot);
    el.enter(Transition::fade(160.0)).show(ui, body);
    kit::wear(&before);
}

fn small(ui: &mut Ui, cx: &mut Cx, line: &mut RankedLine) {
    let Some(f) = line.found.clone() else { return };
    let going = line.going.as_ref().map(|g| g.map.clone());
    let edge = kit::room_in_match(ui).edge;
    let el = col().inset(Len::Auto, ui.window().y * 0.21, edge, Len::Auto).width(320.0);
    panel(ui, el, 20.0, |ui| {
        row().gap(9.0).height(34.0).margin_bottom(10.0).show(ui, |ui| {
            icon(symbols::RANKED.0[0], 27.0).color(kit::GOLD).show(ui);
            text(&f.opponent.name, LABEL).color(kit::BRIGHT).max_lines(1).show(ui);
            if f.opponent.aim.as_deref() == Some("pad") {
                badge_pad(ui, LABEL.size);
            }
            text(&rated(f.opponent.rating), LABEL).color(kit::BRIGHT.fade(0.7)).show(ui);
            spring(ui);
            if going.is_none() {
                number(f.seconds(cx.clock), big(34.0)).color(kit::BRIGHT).show(ui);
            }
        });
        let title = if going.is_some() { "Both ready" } else { "Ban one map" };
        text(title, SMALL).color(kit::BRIGHT).margin_bottom(6.0).show(ui);
        col().gap(5.0).show(ui, |ui| {
            for (i, map) in f.maps.iter().enumerate() {
                if map_slab(ui, i, map, &f, going.as_deref(), true) {
                    line.strike(cx, i);
                }
            }
        });
        let about = about(&f);
        col().margin_top(12.0).gap(8.0).show(ui, |ui| {
            if !about.is_empty() {
                text(&about, SMALL).color(kit::BRIGHT).show(ui);
            }
            ready(ui, cx, line, &f, going.as_deref());
        });
        if going.is_none() {
            run_out(ui, &f, cx.clock, 5.0, kit::GOLD);
        }
    });
}

/// Only over a match: in the menu the button for ranked says it. The mouse cannot press it while it
/// is caught.
fn looking(page: Page, ui: &mut Ui, cx: &mut Cx, line: &mut RankedLine, since: f64) {
    ui.wake_at(ui.now() + 0.2);
    let edge = kit::room_in_match(ui).edge;
    let (flat, el) = match page {
        // One line under the scores, or under the coins.
        Page::Pause => (true, row().inset(Len::Auto, Len::Auto, edge, 32.0).gap(18.0)),
        Page::Results => (true, row().inset(Len::Auto, 98.0, edge, Len::Auto).gap(18.0)),
        _ => (false, col().inset(Len::Auto, ui.window().y * 0.21, edge, Len::Auto).width(320.0)),
    };
    panel(ui, el, if flat { 12.0 } else { 14.0 }, |ui| {
        row().gap(9.0).height(34.0).show(ui, |ui| {
            icon(symbols::RANKED.0[0], 27.0).color(kit::GOLD).show(ui);
            text("Ranked", LABEL).color(kit::BRIGHT).show(ui);
            spring(ui);
            number(minutes(cx.clock - since), big(34.0)).color(kit::BRIGHT).show(ui);
        });
        if page != Page::Match && slab("Cancel").center().show(ui).clicked {
            cx.sound("back");
            line.cancel(cx);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enter_is_ready_once_and_digits_ban_a_map() {
        let mut f = Found { maps: vec!["derrick".into(), "library".into()], ..Found::default() };
        let digit = |code| KeyPress {
            code,
            key: aim_ui::input::Key::Character("".into()),
            mods: Default::default(),
            down: true,
            repeat: false,
        };
        assert_eq!(means(&KeyPress::named(NamedKey::Enter), &f), Some(Means::Ready));
        assert_eq!(means(&digit(Code::Digit2), &f), Some(Means::Strike(1)));
        assert_eq!(means(&digit(Code::Digit3), &f), None);
        f.you = true;
        assert_eq!(means(&KeyPress::named(NamedKey::Enter), &f), None);
    }

    #[test]
    fn they_arrive() {
        assert_eq!((walk(0.0), walk(1.0)), ((1.1, 0.0, 0.0), (0.0, 0.0, 0.0)));
        let (off, up, _) = walk(0.17);
        assert!(off < 0.8 && (up - 9.0).abs() < 1e-3, "{off} {up}");
    }
}
