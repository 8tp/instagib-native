//! A case for nothing, on the street. `src/screens/case/CaseScreen.tsx` as the first visit has it.

use std::collections::HashSet;

use aim_ui::prelude::*;
use ig_desk::{Method, Ticket};
use ig_items::Instance;
use ig_shell::kit::{self, LABEL, Room, SHADE, Tone, slab, symbols};
use ig_shell::{Ask, Cx};
use serde::Deserialize;
use serde_json::json;

use super::{End, First, Then, offer, wear};
use crate::account::form::note;
use crate::home::life::{RATTLE, RISE, Thing};
use crate::parts::{self, flat, high_of, there};

/// It rattles for so long at least, in seconds, however quick the server is.
const RATTLES: f64 = 0.9;

#[derive(Debug, Deserialize)]
struct Opened {
    item: Instance,
}

const THINGS: &str = "/inventory";

#[derive(Debug, Default, Deserialize)]
struct Owned {
    #[serde(default)]
    items: Vec<Instance>,
}

#[derive(Default)]
pub struct Case {
    id: String,
    asked: Option<(Ticket, bool)>,
    /// It is to be opened as soon as we know what we have.
    wanted: bool,
    /// What we had before, and whether an answer was lost since: then it may be open already.
    had: HashSet<String>,
    lost: bool,
    since: f64,
    /// What was in it, and whether it is out already.
    got: Option<Instance>,
    out: bool,
    on: bool,
    failed: bool,
    chances: bool,
    crate_: Thing,
    thing: Thing,
}

impl Case {
    pub fn failed(&mut self) {
        (self.failed, self.asked, self.wanted) = (true, None, false);
    }

    fn send(&self, cx: &mut Cx, daily: bool) -> Ticket {
        let pay = if daily { "daily" } else { "roll" };
        cx.desk.send::<Opened>(Method::Post, "/cases/open", &json!({ "caseId": self.id, "pay": pay }))
    }

    pub fn open(&mut self, cx: &mut Cx) {
        self.wanted = true;
        cx.desk.refresh(THINGS);
    }

    fn busy(&self) -> bool {
        self.asked.is_some() || self.wanted || (self.got.is_some() && !self.out)
    }

    /// The case whose answer was lost is not paid for twice: what it held is among our things.
    fn open_once(&mut self, cx: &mut Cx) {
        let seen = cx.desk.get::<Owned>(THINGS);
        if seen.busy {
            return;
        }
        let Some(now) = seen.now.filter(|_| seen.trouble.is_none()) else { return self.no(cx) };
        self.wanted = false;
        let came = now.items.iter().find(|i| !self.had.contains(&i.uid)).filter(|_| self.lost);
        self.lost = false;
        if let Some(item) = came {
            self.got = Some(item.clone());
            return;
        }
        self.had = now.items.iter().map(|i| i.uid.clone()).collect();
        // Today's free one first: the others keep.
        self.asked = Some((self.send(cx, true), true));
    }

    fn no(&mut self, cx: &mut Cx) {
        cx.sound("uiError");
        self.failed();
    }

    fn step(&mut self, ui: &mut Ui, cx: &mut Cx) {
        if self.wanted {
            self.open_once(cx);
        }
        if let Some((ticket, daily)) = self.asked
            && let Some(said) = cx.desk.answer::<Opened>(ticket)
        {
            self.asked = None;
            match said {
                Ok(opened) => self.got = Some(opened.item.clone()),
                Err(why) if daily && why.error == "daily_used" => self.asked = Some((self.send(cx, false), false)),
                Err(why) => {
                    self.lost = why.no_line();
                    self.no(cx);
                }
            }
        }
        if self.got.is_some() && !self.out {
            if cx.calm || cx.now >= self.since + RATTLES {
                self.out = true;
                cx.sound("caseReveal");
                self.thing.act(cx, &RISE, 620.0, 0.0);
                for path in ["/cases", "/inventory", "/profile"] {
                    cx.desk.refresh(path);
                }
            } else {
                ui.wake_at(ui.now() + self.since + RATTLES - cx.now);
            }
        }
    }
}

impl First {
    pub(super) fn case(&mut self, ui: &mut Ui, cx: &mut Cx) -> Option<End> {
        let at = kit::room(ui);
        let case = self.offer.as_ref().and_then(|o| o.case.clone()).unwrap_or_default();
        self.case.id.clone_from(&case.id);
        self.case.step(ui, cx);
        shade(ui);
        let busy = self.becoming.is_some() || self.case.busy();
        let open = self.case.chances;
        let (mut back, mut next, mut end) = (false, false, None);
        if !open && ui.shortcut(NamedKey::Escape) {
            ui.cue(Cue::Back);
            end = Some(End::Skip);
        }
        let enter = !open && ui.shortcut(NamedKey::Enter);
        row().at(at.edge, 32.0).gap(28.0).show(ui, |ui| {
            back = slab("Back").sym(symbols::BACK).show(ui).clicked;
            if !self.case.out {
                kit::on_picture("Free case", kit::big(52.0)).show(ui);
            }
        });
        self.case.show(ui, at, busy);
        let note_due = !self.case.out && !busy && !First::known(cx);
        let mut main = false;
        col().inset(at.edge, Len::Auto, Len::Auto, 44.0).gap(20.0).align(Align::Start).show(ui, |ui| {
            if note_due {
                // All of it once, where the name is typed; after that a word.
                col().width(520.0).align(Align::Start).show(ui, |ui| note(ui, cx, self.named));
            }
            if busy {
                return;
            }
            row().gap(14.0).align(Align::End).show(ui, |ui| {
                let word = match &self.case {
                    Case { on: true, .. } => "Next",
                    Case { out: true, .. } => "Equip",
                    Case { failed: true, .. } => "Try again",
                    _ => "Open",
                };
                let one = slab(word).key("main").tone(Tone::Yellow).style(kit::words(32.0)).center();
                main = one.min_width(200.0).min_height(76.0).show(ui).clicked || enter;
                if !self.case.on {
                    next |= slab("Skip").min_height(56.0).show(ui).clicked;
                }
                if slab("Chances").small().min_height(56.0).show(ui).clicked {
                    self.case.chances = true;
                    ui.again();
                }
            });
        });
        if open && chances(ui, &case) {
            self.case.chances = false;
        }
        if main {
            match &self.case.got {
                _ if self.case.on => {
                    cx.sound("go");
                    next = true;
                }
                Some(item) if self.case.out => {
                    if let Some(slot) = item.slot() {
                        cx.sound("equip");
                        wear(cx, slot.name(), &item.uid);
                        self.looks.set(slot, Some(item.look()));
                        cx.ask(Ask::Loadout);
                    }
                    self.case.on = true;
                }
                _ => {
                    (self.case.failed, self.case.since) = (false, cx.now);
                    cx.sound("caseOpen");
                    self.become_one(cx, Then::Open);
                }
            }
            ui.again();
        }
        if back {
            ui.cue(Cue::Back);
            if self.at == 0 {
                end = Some(End::Skip);
            }
            self.at = self.at.saturating_sub(1);
            ui.again();
        } else if next {
            self.next();
            ui.again();
        }
        end
    }
}

impl Case {
    fn show(&mut self, ui: &mut Ui, at: Room, busy: bool) {
        // Where the web game's crate stands beside the robot of the street.
        let (wide, middle, foot) = (420.0, at.w * 0.753, at.h - 16.0);
        if !self.out {
            let picture = format!("cases/{}", self.id);
            if there(ui, &picture) {
                let high = high_of(ui, &picture, wide);
                if busy && self.crate_.rests(ui.now()) && !ui.reduced_motion() {
                    self.crate_.now(ui.now(), &RATTLE, 520.0);
                }
                let el = block().at(middle - wide / 2.0, foot - high).size(wide, high);
                let el = self.crate_.wear(ui, el, high);
                flat(ui, el, &picture);
            }
            return;
        }
        let Some(item) = &self.got else { return };
        let picture = format!("items/{}", item.def);
        if there(ui, &picture) {
            let k = high_of(ui, &picture, 1.0);
            let wide = 300.0_f32.min(300.0 / k);
            let el = block().at(middle - wide / 2.0, foot - 180.0 - wide * k).size(wide, wide * k);
            let el = self.thing.wear(ui, el, wide * k);
            flat(ui, el, &picture);
        }
        let tier = ig_items::all().tier(item.tier());
        col().at(at.edge, 184.0).width(at.w * 0.42).gap(12.0).align(Align::Start).show(ui, |ui| {
            let name = item.full_name();
            let (name, style) = kit::name_big(&name, 66.0);
            kit::on_picture(&name, style).max_lines(3).show(ui);
            let color = Color::parse(&tier.color).unwrap_or(kit::CREAM);
            kit::on_picture(&tier.label, kit::words(32.0)).color(color).show(ui);
        });
    }
}

/// The dark the words need on the street.
fn shade(ui: &mut Ui) {
    ui.canvas(block().cover(), |p, size| {
        let dark = [(0.0, SHADE.alpha(0.5)), (1.0, SHADE.alpha(0.0))];
        let left = rect(0.0, 0.0, size.x * 0.4, size.y);
        p.gradient(left, Corners::SQUARE, 90.0, &dark);
        let foot = rect(0.0, size.y * 0.74, size.x, size.y * 0.26);
        p.gradient(foot, Corners::SQUARE, 0.0, &dark);
    });
}

/// What a case can give and how often, for everyone, before anything is opened. True: closed.
fn chances(ui: &mut Ui, case: &offer::Box) -> bool {
    let mut close = false;
    let over = parts::sheet(ui, "chances", 490.0, 26.0, |ui| {
        parts::title(ui, "Chances", 52.0);
        col().gap(10.0).show(ui, |ui| {
            for (i, (color, name, which, share)) in case.chances().iter().enumerate() {
                row().key(i).gap(13.0).align(Align::Center).show(ui, |ui| {
                    block().size(16.0, 16.0).round(3.0).fill(Color::parse(color).unwrap_or(kit::CREAM)).leaf(ui);
                    kit::on_picture(name, LABEL).show(ui);
                    if !which.is_empty() {
                        kit::on_picture(which, kit::TEXT).show(ui);
                    }
                    spring(ui);
                    kit::on_picture(share, LABEL).show(ui);
                });
            }
        });
        row().show(ui, |ui| close = slab("Close").tone(Tone::Yellow).show(ui).clicked);
    });
    if close {
        ui.cue(Cue::Back);
        ui.again();
    }
    over || close
}
