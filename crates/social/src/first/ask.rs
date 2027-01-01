//! The questions of the first visit, each beside our robot. `src/screens/welcome.css`.

use aim_ui::prelude::*;
use ig_desk::Method;
use ig_items::Slot;
use ig_shell::kit::{self, Slab, Tone, big, slab, symbols};
use ig_shell::{Cx, Page};
use serde_json::{Value, json};

use super::{End, First, Step, Then, robot, throw};
use crate::account::form::note;
use crate::account::says;
use crate::known::{skin, skin_color};
use crate::parts::{entry, flat, high_of, swatch, there};

/// The word of the slab that goes on.
const MAIN: TextStyle = big(42.0);
const TITLE: TextStyle = big(72.0).line_height(1.05);

fn main(word: &str) -> Slab<'_> {
    slab(word).key(word).tone(Tone::Yellow).style(MAIN).center().pad(30.0).min_width(220.0).min_height(84.0)
}

impl First {
    /// `came`: this question has just come up.
    pub(super) fn ask(&mut self, ui: &mut Ui, cx: &mut Cx, step: Step, came: bool) -> Option<End> {
        let at = kit::room(ui);
        let mut end = None;
        // Asked for first: a field that is typed in would take Escape to itself.
        if ui.shortcut(NamedKey::Escape) {
            ui.cue(Cue::Back);
            end = Some(End::Skip);
        }
        row().inset(at.edge, 32.0, at.edge, Len::Auto).show(ui, |ui| {
            if self.at > 0 && slab("Back").sym(symbols::BACK).show(ui).clicked {
                ui.cue(Cue::Back);
                self.at -= 1;
                ui.again();
            }
            spring(ui);
            if slab("Skip").show(ui).clicked {
                ui.cue(Cue::Back);
                end = Some(End::Skip);
            }
        });
        let around = col().inset(at.w / 2.0 - 60.0, 0.0, Len::Auto, 0.0).width(700.0).justify(Justify::Center);
        around.show(ui, |ui| match step {
            Step::Name => self.name(ui, cx, came),
            Step::Look => self.look(ui, cx),
            Step::Case => {}
            Step::Go => end = end.or(self.off(ui, cx)),
        });
        end
    }

    fn name(&mut self, ui: &mut Ui, cx: &mut Cx, came: bool) {
        let busy = self.asked.is_some() || self.fits;
        let mut sent = false;
        col().gap(34.0).show(ui, |ui| {
            kit::on_picture("What should we call you?", TITLE).show(ui);
            let one = entry("first-name", "").large().most(20).wrong(self.wrong);
            let one = one.button("", Some(symbols::DICE), true, Tone::Plum);
            let id = one.id();
            let mut typed = Default::default();
            col().width(440.0).show(ui, |ui| typed = one.show(ui, &mut self.typed));
            if typed.changed {
                self.wrong = None;
            }
            if typed.act {
                self.typed = throw(cx.clock as u64);
                self.wrong = None;
                // Enter goes on.
                ui.focus(id);
            }
            if came {
                ui.focus(id);
            }
            sent = typed.sent;
            row().gap(14.0).margin_bottom(7.0).show(ui, |ui| {
                let empty = self.typed.trim().is_empty();
                sent |= main("Next").off(empty).busy(busy).show(ui).clicked;
                let other = slab("Sign in").sym(symbols::PERSON).pad(24.0).min_height(84.0);
                if other.show(ui).clicked {
                    cx.open(Page::Account);
                }
            });
            if !First::known(cx) {
                col().width(520.0).align(Align::Start).show(ui, |ui| note(ui, cx, true));
            }
        });
        if sent && !busy {
            self.send(cx);
        }
    }

    fn send(&mut self, cx: &mut Cx) {
        let name = self.typed.trim().to_owned();
        if name.is_empty() {
            return;
        }
        if !says::name_fits(&name) {
            self.wrong = Some(says::BAD_NAME.1);
            return;
        }
        cx.sound("go");
        (self.wrong, self.name) = (None, name);
        if First::known(cx) {
            self.fits = true;
        } else {
            let body = json!({ "username": self.name });
            self.asked = Some(cx.desk.send::<Value>(Method::Post, "/auth/name", &body));
        }
    }

    fn look(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let Some(offer) = &self.offer else { return };
        let (bodies, colors) = (offer.bodies.clone(), offer.colors.clone());
        let mut on = ui.shortcut(NamedKey::Enter);
        let ours = skin(self.who(), &self.looks);
        col().gap(34.0).show(ui, |ui| {
            kit::on_picture("Pick your robot", TITLE).show(ui);
            row().gap(16.0).pads(0.0, 214.0, 0.0, 0.0).show(ui, |ui| {
                for b in bodies {
                    let here = self.body() == b.id;
                    let picture = robot(&b.id, ours);
                    let id = Id::global(("first-body", &b.id));
                    let gives = ui.peek(id);
                    let gives = kit::gives(ui, &gives);
                    let one = slab(&b.name).id(id).center().width(200.0).min_height(56.0).chosen(here);
                    let r = one.holding(ui, |ui, _| {
                        if there(ui, &picture) {
                            let wide = 210.0 / high_of(ui, &picture, 1.0);
                            let el = block().inset((200.0 - wide) / 2.0, -208.0, Len::Auto, Len::Auto);
                            let el = el.size(wide, 210.0).pivot(0.5, 1.0).scale_xy(gives[0], gives[1]);
                            flat(ui, el, &picture);
                        }
                    });
                    if r.clicked {
                        cx.sound("equip");
                        self.pick(cx, Slot::Body, &b.id);
                        ui.again();
                    }
                }
            });
            if colors.len() > 1 {
                row().gap(8.0).width(632.0).justify(Justify::Between).show(ui, |ui| {
                    for c in colors {
                        let color = Color::parse(&c.hex).unwrap_or(kit::CREAM);
                        if swatch(ui, &c.id, color, skin_color(ours) == color) {
                            self.pick(cx, Slot::Dye, &c.id);
                            ui.again();
                        }
                    }
                });
            }
            row().margin_bottom(7.0).show(ui, |ui| on |= main("Next").show(ui).clicked);
        });
        if on {
            cx.sound("go");
            self.next();
            ui.again();
        }
    }

    fn off(&mut self, ui: &mut Ui, cx: &mut Cx) -> Option<End> {
        let busy = self.becoming.is_some();
        let mut to = ui.shortcut(NamedKey::Enter).then_some(End::Play);
        col().gap(34.0).show(ui, |ui| {
            kit::on_picture("Played a\nshooter before?", TITLE).show(ui);
            row().gap(14.0).margin_bottom(7.0).show(ui, |ui| {
                if main("Yes, play").busy(busy).show(ui).clicked {
                    to = Some(End::Play);
                }
                let warm = main("").key("warm").tone(Tone::Paper).off(busy).holding(ui, |ui, cloth| {
                    kit::sym(ui, symbols::TARGET, MAIN.size, cloth);
                    line("Warm up", MAIN).color(cloth.ink).show(ui);
                });
                if warm.clicked {
                    to = Some(End::WarmUp);
                }
            });
            if !First::known(cx) && !self.name.is_empty() {
                // All of it once, where the name is typed; after that a word.
                row().show(ui, |ui| note(ui, cx, self.named));
            }
        });
        let to = to.filter(|_| !busy)?;
        cx.sound("go");
        // They said what to call them, so that is their name in the match.
        if self.name.is_empty() { Some(to) } else { self.become_one(cx, Then::Go(to)) }
    }
}
