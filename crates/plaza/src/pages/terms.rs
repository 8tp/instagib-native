//! The terms of a case battle, in the trade window's place: what each of the two puts in, that the
//! winner takes all of it, what counts, and which cases. Either may change them; both agree to the same
//! ones by holding the button. `screens/plaza/Battle.tsx`, `battle.css`.

use aim_ui::draw::ImageId;
use aim_ui::prelude::*;
use ig_items::{all, count};
use ig_shell::Cx;
use ig_shell::kit::{self, Tone, slab, symbols, words};

use super::bits::{Hands, coins, eased, light, ring, since};
use super::hold::{Feel, Hold, Plate, plate};
use super::known::{INK, OFF_INK, RED, SHADE, YES_ON_PAPER};
use super::stand::title;
use super::trade::{HIGH, Who};
use crate::battle::{Battle, Event, MOST};
use crate::tables::{CaseKind, tables};
use crate::wire::Terms;
use crate::words::battle_stopped;

const POP: Curve = Curve::Bezier(0.3, 1.5, 0.5, 1.0);

#[derive(Debug)]
pub struct Window {
    pub id: i64,
    hands: Hands,
    /// When they changed the terms.
    changed: Option<f64>,
}

impl Window {
    pub fn new(id: i64, now: f64) -> Window {
        Window { id, hands: Hands::fresh(now), changed: None }
    }

    pub fn theirs(&mut self, e: &Event, cx: &mut Cx) {
        match e {
            Event::TheirTerms => {
                self.changed = Some(cx.now);
                cx.sound("modalOpen");
            }
            Event::TheyAgree => cx.sound("uiConfirm"),
            Event::TheyBack => cx.sound("uiBack"),
            _ => {}
        }
    }

    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, battle: &mut Battle, (us, them): (Who, Who), ends: bool) {
        let Some(t) = battle.terms.clone() else { return };
        self.hands.keys(ui);
        if ui.is_used() {
            battle.awake();
        }
        if ui.take_key(|k| k.is(NamedKey::Escape) && !k.repeat) {
            cx.sound("uiBack");
            return if t.you { battle.back() } else { battle.close() };
        }
        let room = kit::room(ui);
        let box_ = block().inset(0.0, Len::Auto, 0.0, 0.0).height(HIGH).id(Id::global("battle"));
        box_.show(ui, |ui| {
            ui.canvas(block().cover(), |p, size| {
                let shade = |at: f32, a: f32| (at, kit::SHADE.alpha(a));
                let dark = [shade(0.0, 0.0), shade(0.3, 0.62), shade(1.0, 0.9)];
                p.gradient(size.to_rect(), Corners::SQUARE, 180.0, &dark);
            });
            block().inset(room.edge, 0.0, room.edge, 0.0).show(ui, |ui| {
                // The server may have a case, or a number of them, that this version knows nothing of.
                let kind = tables().cases.iter().find(|c| c.id == t.case_id && (1..=MOST).contains(&t.rounds));
                let Some(kind) = kind else { return unknown(ui, cx, battle) };
                self.pot(ui, &t, kind, (us, them));
                let low = row().inset(0.0, Len::Auto, 246.0, 18.0).height(150.0).gap(24.0).align(Align::Stretch);
                let low = low.pads(12.0, 12.0, 16.0, 14.0).round(8.0).fill(INK.alpha(0.55));
                low.justify(Justify::Between).show(ui, |ui| {
                    cases(ui, cx, battle, &t);
                    rounds(ui, cx, battle, &t);
                    worth(ui, kind);
                });
                acts(ui, cx, battle, &t, ends);
            });
        });
        self.hands.cover(ui);
    }

    fn pot(&self, ui: &mut Ui, t: &Terms, kind: &CaseKind, (us, them): (Who, Who)) {
        let thirds = [Track::Fr(1.0), Track::Px(226.0), Track::Fr(1.0)];
        let el = grid(&thirds).width(pct(100.0)).height(133.0).gap(12.0).pad_x(14.0).align(Align::Center).round(8.0);
        el.fill(INK.alpha(0.88)).show(ui, |ui| {
            side(ui, us, "You", t, kind, false);
            col().align(Align::Center).gap(9.0).show(ui, |ui| {
                let style = kit::big(41.0).line_height(0.98);
                line("Winner takes", style).color(kit::YELLOW).show(ui);
                line("everything", style).color(kit::YELLOW).margin_top(-9.0).show(ui);
                line("Equal: each keeps their own", kit::TEXT.line_height(1.1)).color(kit::CREAM).show(ui);
            });
            side(ui, them, &t.with.name, t, kind, true);
            let Some(at) = self.changed else { return };
            let share = ((ui.now() - at) / 0.9) as f32;
            if share < 2.0 && !ui.reduced_motion() {
                ui.keep_animating();
                let a = 1.0 - Curve::OUT.at(share.fract());
                ui.canvas(block().cover(), |p, size| {
                    let edge = Border { width: 5.0, color: kit::YELLOW.alpha(a) };
                    p.shape(size.to_rect().inset(-5.0), Corners::round(13.0), Fill::None, Some(edge));
                });
            }
        });
    }
}

/// What one of the two puts in: so many cases, and what that costs.
fn side(ui: &mut Ui, who: Who, word: &str, t: &Terms, kind: &CaseKind, theirs: bool) {
    let agreed = if theirs { t.they } else { t.you };
    let el = row().key(theirs).min_width(0.0).height(133.0).gap(14.0).align(Align::Center);
    el.justify(Justify::Between).show(ui, |ui| {
        let size = (330.0 / word.chars().count().max(1) as f32).min(31.0);
        let about = |ui: &mut Ui| {
            let names = col().gap(9.0).min_width(0.0).align(if theirs { Align::End } else { Align::Start });
            names.show(ui, |ui| {
                title(ui, (who.name, who.looks), word, size, kit::CREAM, false);
                row().height(36.0).gap(12.0).align(Align::Center).show(ui, |ui| {
                    let tick = |ui: &mut Ui| {
                        let t = since(ui, Id::global(("agreed", theirs)), agreed);
                        let Some(t) = t else { return };
                        let grow = eased(ui, t, 200.0, Curve::Bezier(0.3, 1.6, 0.5, 1.0));
                        row().size(36.0, 36.0).round(18.0).fill(kit::CREAM).center().scale(grow).show(ui, |ui| {
                            icon(symbols::CHECK.0[0], 26.0).color(YES_ON_PAPER).show(ui);
                        });
                    };
                    if theirs {
                        tick(ui);
                    }
                    coins(ui, t.cost, kit::MID, kit::CREAM, false);
                    if !theirs {
                        tick(ui);
                    }
                });
            });
        };
        if theirs {
            pile(ui, kind, t, true);
            about(ui);
        } else {
            about(ui);
            pile(ui, kind, t, false);
        }
    });
}

/// Where the case is in its square picture, with air around it. All of them are the same case.
const CASE: Rect = Rect { x: 7.0 / 288.0, y: 34.0 / 288.0, w: 274.0 / 288.0, h: 220.0 / 288.0 };
const WIDE: f32 = CASE.w / CASE.h;

/// Figures as wide as they are, and not all as wide as a 0.
fn plain(style: TextStyle) -> TextStyle {
    TextStyle { tabular: false, line_height: 1.0, ..style }
}

/// The case itself so large, in the middle of the floor of this box.
fn case(p: &mut Painter, id: ImageId, size: Vec2, high: f32) {
    let side = high / CASE.h;
    let x = (size.x - high * WIDE) / 2.0 - CASE.x * side;
    p.image(id, rect(x, size.y - high - CASE.y * side, side, side), Corners::SQUARE, 1.0);
}

/// The cases lie half over each other, and are put down one after another.
fn pile(ui: &mut Ui, kind: &CaseKind, t: &Terms, theirs: bool) {
    let name = format!("cases/{}", kind.id);
    let id = ui.res.images.get(&name);
    let wide = 92.0 * WIDE;
    let n = t.rounds;
    let step = wide - if n >= 5 { 58.0 } else { 20.0 };
    let all = wide + step * (n.max(1) - 1) as f32;
    let since = since(ui, Id::global(("put", theirs, t.no, &kind.id)), true).unwrap_or(9.0);
    block().size(all, 92.0).rigid().show(ui, |ui| {
        for i in 0..n {
            let k = eased(ui, since - 0.05 * i as f32, 240.0, POP);
            let from = step * i as f32;
            let x = if theirs { all - wide - from } else { from };
            let up = if i % 2 == 1 { -8.0 } else { 0.0 };
            let el = block().key(i).at(x, up - 34.0 * (1.0 - k)).size(wide, 92.0).scale(0.7 + 0.3 * k);
            ui.canvas(el.opacity(k.clamp(0.0, 1.0)), |p, size| {
                let shade = [(0.0, SHADE.alpha(0.5)), (1.0, SHADE.alpha(0.0))];
                light(p, rect(0.04 * size.x, 0.8 * size.y, 0.92 * size.x, 0.3 * size.y), &shade);
                case(p, id, size, size.y);
            });
        }
    });
}

fn cases(ui: &mut Ui, cx: &mut Cx, battle: &mut Battle, t: &Terms) {
    let all = &tables().cases;
    let now = all.iter().position(|c| c.id == t.case_id).unwrap_or(0);
    let id = |i: usize| Id::global(("case", i));
    let mut to = None;
    if ui.focused() == Some(id(now)) {
        let mut by = 0;
        ui.take_key(|k| {
            by = i32::from(k.is(NamedKey::ArrowRight)) - i32::from(k.is(NamedKey::ArrowLeft));
            by != 0
        });
        if by != 0 {
            let n = all.len() as i32;
            to = Some((now as i32 + by).rem_euclid(n) as usize);
            to.into_iter().for_each(|i| ui.focus(id(i)));
        }
    }
    row().expand(1.0).min_width(0.0).gap(8.0).align(Align::End).show(ui, |ui| {
        for (i, c) in all.iter().enumerate() {
            let (on, seen) = (i == now, ui.peek(id(i)));
            let up = !on && (seen.hovered || seen.focus_visible);
            let spring_ = Motion::curve(160.0, POP);
            let grow = ui.animate_move(id(i).child("grow"), f32::from(u8::from(on)), spring_);
            let hop = ui.animate_move(id(i).child("hop"), f32::from(u8::from(up)), spring_);
            let down = f32::from(u8::from(seen.pressed && !on));
            let sink = ui.animate(id(i).child("sink"), 6.0 * down, Motion::curve(90.0, Curve::OUT));
            let el = col().id(id(i)).expand(1.0).min_width(0.0).clickable().quiet_focus();
            if !on && ui.reaches(id(i)) {
                kit::place::control(id(i));
            }
            let r = el.show(ui, |ui| {
                let k = 1.0 + 0.16 * grow + 0.08 * hop;
                let pic = block().height(62.0).pivot(0.5, 1.0).offset(0.0, -3.0 * (grow + hop)).scale(k);
                let name = format!("cases/{}", c.id);
                ui.canvas(pic, |p, size| {
                    let id = p.res.images.get(&name);
                    case(p, id, size, size.y.min(0.96 * size.x / WIDE));
                });
                let cloth = Plate::of(if on { Tone::Paper } else { Tone::Plum });
                let feel = Feel { hovered: seen.hovered && !on, ring: ring(&seen), sink, lip: 6.0, ..Feel::default() };
                col().height(48.0).justify(Justify::Center).gap(4.0).pad_x(10.0).show(ui, |ui| {
                    ui.canvas(block().cover(), |p, size| plate(p, size, cloth, feel));
                    let name = c.name.strip_suffix(" Case").unwrap_or(&c.name);
                    let style = words(18.0).line_height(1.0);
                    row().offset(0.0, sink).show(ui, |ui| _ = line(name, style).color(cloth.3).min_width(0.0).show(ui));
                    row().offset(0.0, sink).show(ui, |ui| coins(ui, c.cost, words(16.0), cloth.3, false));
                });
            });
            if r.clicked && !on {
                to = Some(i);
            }
        }
    });
    if let Some(c) = to.and_then(|i| all.get(i)) {
        cx.sound("uiClick");
        battle.change(&c.id, t.rounds);
    }
}

fn head(ui: &mut Ui, s: &str) {
    line(s, kit::TEXT.line_height(1.0)).color(kit::CREAM).margin_bottom(10.0).show(ui);
}

fn rounds(ui: &mut Ui, cx: &mut Cx, battle: &mut Battle, t: &Terms) {
    col().align_self(Align::Center).rigid().show(ui, |ui| {
        head(ui, "Rounds");
        row().gap(10.0).show(ui, |ui| {
            for n in &tables().battle.rounds {
                let label = n.to_string();
                let one = slab(&label).key(n).small().pad(0.0).center().style(kit::GROUP).chosen(*n == t.rounds);
                if one.min_height(56.0).min_width(54.0).show(ui).clicked {
                    cx.sound("uiClick");
                    battle.change(&t.case_id, *n);
                }
            }
        });
    });
}

/// "12.5%", and no more places than it has.
fn percent(p: f64) -> String {
    let p = (p * 1000.0).round() / 10.0;
    if p.fract() == 0.0 { format!("{p:.0}%") } else { format!("{p:.1}%") }
}

fn worth(ui: &mut Ui, kind: &CaseKind) {
    col().align_self(Align::Center).rigid().show(ui, |ui| {
        head(ui, "What counts");
        row().gap(4.0).show(ui, |ui| {
            for (i, (p, info)) in kind.odds.iter().zip(all().tiers()).enumerate().filter(|(_, (p, _))| **p > 0.0) {
                let tone = Color::parse(&info.color).unwrap_or(kit::CREAM);
                let el = col().key(i).min_width(52.0).pads(6.0, 11.0, 6.0, 6.0).gap(5.0).align(Align::Center);
                el.round(4.0).fill(INK.alpha(0.6)).clip().show(ui, |ui| {
                    block().at(0.0, 0.0).size(pct(100.0), 5.0).fill(tone).leaf(ui);
                    let worth = count(info.salvage.into());
                    line(&worth, plain(kit::LABEL)).color(tone.mix(Color::WHITE, 0.45)).show(ui);
                    line(&percent(*p), plain(words(15.0))).color(kit::CREAM).show(ui);
                });
            }
        });
        let style = words(15.0).line_height(1.1);
        line("Promises don’t count here", style).color(OFF_INK).margin_top(9.0).show(ui);
    });
}

/// Nothing of it can be shown, so nothing can be agreed to.
fn unknown(ui: &mut Ui, cx: &mut Cx, battle: &mut Battle) {
    row().width(pct(100.0)).height(133.0).center().round(8.0).fill(INK.alpha(0.88)).show(ui, |ui| {
        line("This battle needs a newer version of the game", kit::MID).color(kit::CREAM).show(ui);
    });
    col().inset(Len::Auto, Len::Auto, 0.0, 25.0).width(228.0).show(ui, |ui| leave(ui, cx, battle));
}

fn leave(ui: &mut Ui, cx: &mut Cx, battle: &mut Battle) {
    let r = slab("Leave").sym(symbols::LEAVE).min_height(46.0).show(ui);
    kit::place::back(r.id);
    if r.clicked {
        cx.sound("uiBack");
        battle.close();
    }
}

fn acts(ui: &mut Ui, cx: &mut Cx, battle: &mut Battle, t: &Terms, ends: bool) {
    let rules = &tables().battle;
    col().inset(Len::Auto, Len::Auto, 0.0, 25.0).width(228.0).gap(18.0).show(ui, |ui| {
        if t.left <= 3 {
            let words = if t.left == 1 { "Last one today".to_owned() } else { format!("{} left today", t.left) };
            row().justify(Justify::End).margin_bottom(8.0).show(ui, |ui| {
                line(&words, kit::TEXT).color(kit::CREAM).show(ui);
            });
        }
        if let Some(why) = &t.stopped {
            let el = row().min_height(74.0).pad_x(12.0).center().corners(kit::ROUND).fill(RED);
            el.show(ui, |ui| {
                let words = battle_stopped(why, &t.with.name);
                text(&words, kit::LABEL.line_height(1.12)).color(Color::WHITE).center().show(ui);
            });
        } else if t.you {
            kit::place::content();
            let one = slab("Waiting").sym(symbols::CHECK).tone(Tone::Paper).style(kit::MID).center();
            if one.min_height(74.0).show(ui).clicked {
                cx.sound("uiBack");
                battle.back();
            }
        } else {
            let wait = (1000.0 * battle.until_agree(), rules.wait_ms);
            // (Other terms are another button.)
            let hold = Hold { id: Id::global(("agree", t.id, t.no)), ms: rules.hold_ms, red: false, done: false, wait };
            let waits = wait.0 > 0.0;
            let mut did = super::hold::Did::default();
            row().min_height(74.0).align(Align::Stretch).show(ui, |ui| {
                did = hold.show(ui, ends, |ui, ink| {
                    line("Hold to battle", kit::MID).color(if waits { OFF_INK } else { ink }).show(ui);
                });
            });
            if did.began {
                cx.sound("uiClick");
            }
            if did.done {
                cx.sound("uiConfirm");
                battle.agree(t.no);
            }
        }
        leave(ui, cx, battle);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chances_are_written_short() {
        assert_eq!([0.425, 0.3, 0.0005].map(percent), ["42.5%", "30%", "0.1%"]);
    }
}
