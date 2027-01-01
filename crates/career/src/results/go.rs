//! The ways on, along the lower edge: the vote or another match, the Locker, out. They work from the
//! first frame. `src/screens/results/Results.tsx`, `Rematch.tsx`.

use aim_ui::prelude::*;
use ig_shell::kit::{self, CONTROL, LABEL, MID, Tone, big, slab, symbols, words};
use ig_shell::{Ask, Cx, Mode, Page, mode_sym};

use super::pays::place;
use super::{Ballot, Results, VOTERS};
use crate::known::known;
use crate::line::{RankedLine, Side};
use crate::ranked::minutes;

const HIGH: f32 = 90.0;
const GAP: f32 = 20.0;
const WORD: TextStyle = big(72.0);
const SECONDS: TextStyle = big(36.0);
/// The maps to ban stand over the button.
const BAN: f32 = 300.0;
const RED: Color = Color::hex(0xC03E2F);

pub fn first() -> Id {
    Id::global("career-results-first")
}

/// Short, where it is said beside the map.
pub fn mode_word(mode: Mode) -> &'static str {
    ig_shell::mode_name(mode)
}

impl Results {
    pub(super) fn go(&mut self, ui: &mut Ui, cx: &mut Cx, line: &mut RankedLine, edge: f32) {
        self.cases(cx);
        let ranked = self.ended.as_ref().is_some_and(|e| e.ranked);
        row().inset(edge, Len::Auto, Len::Auto, 44.0).gap(GAP).align(Align::End).show(ui, |ui| {
            if self.ballot().is_some() {
                self.vote_slab(ui, cx);
            } else {
                let rematch = ranked && line.rematch.is_some();
                if rematch {
                    again(ui, cx, line);
                }
                let offered = rematch && line.rematch.as_ref().is_some_and(|(_, off)| off.is_none());
                if ranked {
                    find(ui, cx, line, offered);
                } else if self.ended.as_ref().is_some_and(|e| !e.online) {
                    let one = slab("").id(first()).tone(Tone::Yellow).center().size(360.0, HIGH);
                    if one.holding(ui, |ui, cloth| word(ui, "Play again", cloth.ink)).clicked {
                        cx.sound("go");
                        cx.ask(Ask::Bots(self.ended.as_ref().map_or(Mode::Ffa, |e| e.mode)));
                    }
                }
            }
            self.locker(ui, cx);
            if slab("Leave").sym(symbols::LEAVE).style(MID).pad(18.0).size(156.0, HIGH).show(ui).clicked {
                line.parted();
                cx.ask(Ask::Leave);
            }
        });
    }

    fn vote_slab(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let Some(Ballot { maps, ends_at, .. }) = self.ballot().cloned() else { return };
        let left = ((ends_at - cx.clock) / 1000.0).ceil().max(0.0) as u32;
        ui.wake_at(ui.now() + 0.2);
        let modes = self.several();
        let one = slab("").id(first()).tone(Tone::Yellow).pad(18.0).size(640.0, HIGH);
        let r = one.holding(ui, |ui, cloth| {
            word(ui, "Vote", cloth.ink);
            if left > 0 {
                row().inset(166.0, 0.0, Len::Auto, 0.0).gap(1.8).show(ui, |ui| {
                    number(left, SECONDS).color(cloth.ink).show(ui);
                    line_of("s", words(18.0), cloth.ink).margin_top(12.0).show(ui);
                });
            }
            row().at(244.0, if modes { 8.0 } else { 10.0 }).gap(8.0).align(Align::Start).show(ui, |ui| {
                for (map, mode) in maps.iter().take(3) {
                    col().key(map).width(122.0).gap(if modes { 5.0 } else { 6.0 }).rigid().show(ui, |ui| {
                        block().size(122.0, if modes { 40.0 } else { 48.0 }).clip().show(ui, |ui| {
                            kit::image(ui, block().cover(), &format!("{map}.card"));
                            if modes {
                                let corner = block()
                                    .inset(Len::Auto, 0.0, 0.0, Len::Auto)
                                    .size(24.0, 24.0)
                                    .fill(crate::parts::INK)
                                    .pad(3.0);
                                corner.show(ui, |ui| icon(mode_sym(*mode).0[1], 18.0).color(Color::WHITE).show(ui));
                            }
                            self.heads(ui, map);
                        });
                        line_of(known().map(map), words(17.0).line_height(1.0), cloth.ink).show(ui);
                        if modes && *mode != Mode::Ffa {
                            line_of(mode_word(*mode), words(14.0).line_height(1.0), cloth.ink)
                                .margin_top(-2.0)
                                .show(ui);
                        }
                    });
                }
            });
        });
        if r.clicked {
            self.voting = true;
            self.fresh_vote = true;
            ui.again();
        }
    }

    /// Whoever wants this map, ours first.
    fn heads(&self, ui: &mut Ui, map: &str) {
        row().inset(4.0, Len::Auto, Len::Auto, 0.0).height(38.0).show(ui, |ui| {
            for (i, v) in self.voters(map).into_iter().take(VOTERS).enumerate() {
                crate::parts::standing(ui, block().key(i).size(30.0, 38.0).rigid(), &v.head, 22.4);
            }
        });
    }

    fn locker(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let open = self.pays.as_ref().is_some_and(|p| p.dropped(p.time(cx))) && !self.emptied;
        let [down, turn] = self.pays.as_ref().map_or([0.0; 2], |p| p.knocked(p.time(cx)));
        row().id(place("locker")).offset(0.0, down).rotate(turn).rigid().show(ui, |ui| {
            let one = slab(if open { "Open case" } else { "Locker" }).style(MID).pad(18.0).size(176.0, HIGH);
            let r = if open {
                let r = one.tone(Tone::Paper).center().pads(18.0, 48.0, 18.0, 11.0).show(ui);
                kit::image(ui, block().at(38.0, -30.0).size(100.0, 80.0), "career/crate");
                r
            } else {
                one.sym(symbols::LOCKER).show(ui)
            };
            if r.clicked {
                cx.open(if open { Page::Cases } else { Page::Locker });
            }
        });
    }
}

fn line_of(s: &str, style: TextStyle, ink: Color) -> Text<'_> {
    line(s, style).color(ink)
}

fn word(ui: &mut Ui, s: &str, ink: Color) {
    line_of(s, WORD.line_height(1.0), ink).show(ui);
}

/// The one button for ranked: look for a match, stop looking, or wait after two that were not taken.
fn find(ui: &mut Ui, cx: &mut Cx, line: &mut RankedLine, second: bool) {
    let since = line.searching.map(|s| s.since);
    let wait = line.again.map_or(0, |a| ((a - cx.clock) / 1000.0).ceil().max(0.0) as u32);
    let tone = if second || since.is_some() { Tone::Plum } else { Tone::Yellow };
    let beside = since.is_some() || wait > 0;
    let one = slab("")
        .id(if second { Id::global("career-results-find") } else { first() })
        .tone(tone)
        .off(wait > 0)
        .pad(18.0);
    let one = if beside { one.size(430.0, HIGH) } else { one.center().size(360.0, HIGH) };
    if beside {
        ui.wake_at(ui.now() + 0.2);
    }
    let r = one.holding(ui, |ui, cloth| {
        word(ui, if since.is_some() { "Cancel" } else { "Find match" }, cloth.ink);
        if beside {
            spring(ui);
            let said = since.map_or(wait.to_string(), |s| minutes(cx.clock - s));
            number(said, SECONDS).color(cloth.ink).show(ui);
        }
    });
    if r.clicked {
        if since.is_some() {
            cx.sound("back");
            line.cancel(cx);
        } else {
            cx.sound("go");
            line.join(cx);
        }
    }
}

/// The same two once more, for a quarter of a minute, and the maps to ban over it.
fn again(ui: &mut Ui, cx: &mut Cx, line: &mut RankedLine) {
    let Some((f, off)) = line.rematch.clone() else { return };
    let going = line.going.as_ref().map(|g| g.map.clone());
    ui.wake_at(ui.now() + 0.2);
    let mut strike = None;
    block().size(430.0, HIGH).rigid().show(ui, |ui| {
        if off.is_none() {
            col().inset(0.0, Len::Auto, Len::Auto, HIGH + 16.0).width(BAN).gap(7.0).align(Align::Stretch).show(
                ui,
                |ui| {
                    let said = match (&going, f.they) {
                        (Some(_), _) => "Both ready".to_owned(),
                        (None, true) => format!("{} wants a rematch", f.opponent.name),
                        _ => "Ban one map".to_owned(),
                    };
                    row().show(ui, |ui| {
                        let plate =
                            row().round(4.0).fill(crate::parts::INK.alpha(0.78)).pads(12.0, 8.0, 12.0, 8.0).gap(7.0);
                        plate.show(ui, |ui| {
                            if going.is_none() && f.they {
                                icon(symbols::CHECK.0[0], 26.6).color(kit::YELLOW).show(ui);
                            }
                            line_of(&said, LABEL.line_height(1.1), kit::CREAM).show(ui);
                        });
                    });
                    for (i, map) in f.maps.iter().enumerate() {
                        let struck = going.is_none() && f.strike.as_ref() == Some(map);
                        if ban(ui, map, struck, going.as_deref()) {
                            strike = Some(i);
                        }
                    }
                },
            );
        }
        let map = going.as_deref().map(|m| known().map(m));
        let said = match (off, map) {
            (Some(Side::You | Side::They), _) => "No rematch",
            (None, Some(map)) => map,
            _ if f.you => "Waiting",
            _ => "Rematch",
        };
        let done = off.is_some() || f.you;
        let one =
            slab("").id(if done { Id::global("career-results-again") } else { first() }).pad(18.0).size(430.0, HIGH);
        let r = one.tone(if done { Tone::Plum } else { Tone::Yellow }).off(done).holding(ui, |ui, cloth| {
            let style = crate::parts::fit(ui, &said.to_uppercase(), WORD, 300.0, 0.5);
            line_of(said, style.line_height(1.0), cloth.ink).show(ui);
            if off.is_none() && going.is_none() {
                spring(ui);
                number(f.seconds(cx.clock), SECONDS).color(cloth.ink).show(ui);
            }
        });
        if r.clicked {
            cx.sound("go");
            line.ready(cx);
        }
    });
    if let Some(i) = strike {
        line.strike(cx, i);
    }
}

/// True: it was pressed.
fn ban(ui: &mut Ui, map: &str, struck: bool, going: Option<&str>) -> bool {
    let next = going == Some(map);
    let mut one = slab("").key(map).small().pads(5.0, 5.0, 12.0, 5.0).min_height(54.0);
    if next {
        one = one.tone(Tone::Paper);
    } else if going.is_some() {
        one = one.with(|e| e.opacity(0.3));
    }
    let r = one.holding(ui, |ui, cloth| {
        row().gap(8.0).show(ui, |ui| {
            block().size(84.0, 44.0).rigid().fill(kit::NIGHT).show(ui, |ui| {
                kit::image(ui, block().cover().opacity(if struck { 0.28 } else { 1.0 }), &format!("{map}.card"));
                if struck {
                    row().cover().center().show(ui, |ui| icon(symbols::CLOSE.0[0], 34.0).color(RED).show(ui));
                }
            });
            let ink = if struck { cloth.ink.fade(0.65) } else { cloth.ink };
            block().show(ui, |ui| {
                line_of(known().map(map), CONTROL, ink).show(ui);
                if struck {
                    block().inset(0.0, 12.0, 0.0, Len::Auto).height(1.5).fill(ink).leaf(ui);
                }
            });
        });
    });
    r.clicked && going.is_none()
}
