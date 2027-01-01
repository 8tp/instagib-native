//! The letters themselves: the list, the open one, collecting, and the field for a code.
//! `src/screens/live/pages/Mail.tsx`.

use std::collections::VecDeque;
use std::sync::Arc;

use aim_ui::prelude::*;
use ig_desk::{Method, Ticket, Trouble};
use ig_shell::kit::{self, LABEL, Room, Tone, slab, symbols};
use ig_shell::{Ask, Cx, Page};
use serde::Deserialize;
use serde_json::{Value, json};

use super::fly::Flight;
use super::letter::{self, Reader};
use super::wire::{self, BAD_CODE, Claimed, Granted, Inbox, Letter, is_code};
use crate::home::data::{MAIL, Mail};
use crate::known::known;
use crate::parts::{self, coins, entry, nothing};

const PATH: &str = "/inbox";
/// "Collect" goes and the next button stands in its place: a double click is not meant for that one.
const MEANT: f64 = 0.6;

#[derive(Debug, Default, Deserialize)]
struct Read {}

/// Where the button of a letter leads.
pub enum Lead {
    Play,
    Page(Page),
    News,
}

/// Who reads them, and their coins.
pub struct Us {
    pub name: String,
    pub level: u32,
    pub coins: u64,
}

impl Us {
    fn reader(&self) -> Reader<'_> {
        Reader { name: &self.name, level: self.level }
    }
}

#[derive(Default)]
pub struct Letters {
    /// The number of the one on the sheet.
    open: Option<u64>,
    /// On its way: which letter, and its ticket.
    claim: Option<(u64, Ticket)>,
    /// All of them are being collected: those still to come, and what it was so far.
    all: Option<(VecDeque<u64>, Granted)>,
    code: String,
    wrong: Option<String>,
    redeem: Option<Ticket>,
    won: Option<Granted>,
    took: f64,
    fly: Option<Flight>,
}

impl Letters {
    /// The page is opened: what came meanwhile. What is being collected goes on.
    pub fn opened(&mut self, cx: &mut Cx) {
        let Letters { claim, all, redeem, won, .. } = std::mem::take(self);
        *self = Letters { claim, all, redeem, won, ..Letters::default() };
        cx.desk.refresh(PATH);
    }

    fn put(cx: &mut Cx, list: Inbox) {
        let (waiting, newest) = list.sum(cx.clock);
        cx.desk.put(MAIL, Mail { waiting, newest });
        cx.desk.put(PATH, list);
    }

    fn ask(cx: &mut Cx, id: u64) -> (u64, Ticket) {
        (id, cx.desk.send::<Claimed>(Method::Post, &format!("/inbox/{id}/claim"), &json!({})))
    }

    fn no(cx: &mut Cx, why: &Trouble) {
        cx.sound("uiError");
        cx.ask(Ask::Tell(wire::words(why, false)));
    }

    /// What was sent is answered, whatever is shown.
    pub fn step(&mut self, cx: &mut Cx) {
        if let Some((_, ticket)) = self.claim
            && let Some(answer) = cx.desk.answer::<Claimed>(ticket)
        {
            self.claim = None;
            self.claimed(cx, answer);
        }
        if let Some(ticket) = self.redeem
            && let Some(answer) = cx.desk.answer::<Claimed>(ticket)
        {
            self.redeem = None;
            match answer {
                Ok(got) => {
                    self.code.clear();
                    cx.desk.refresh(PATH);
                    self.won(cx, got.granted.clone());
                }
                Err(why) => {
                    cx.sound("uiError");
                    self.wrong = Some(wire::words(&why, true));
                }
            }
        }
        if let Some(fly) = &mut self.fly {
            fly.step(cx);
        }
    }

    fn claimed(&mut self, cx: &mut Cx, answer: Result<Arc<Claimed>, Trouble>) {
        match &answer {
            Ok(got) => {
                if let (Some(list), Some(letter)) = (cx.desk.get::<Inbox>(PATH).now, &got.message) {
                    let mut list = (*list).clone();
                    list.swap(letter);
                    Self::put(cx, list);
                }
            }
            Err(why) if why.stale() => return self.all = None,
            Err(why) => {
                Self::no(cx, why);
                // It may have been collected somewhere else.
                if self.all.is_none() {
                    cx.desk.refresh(PATH);
                    paid(cx);
                }
            }
        }
        let Some((left, sum)) = &mut self.all else {
            if let Ok(got) = answer {
                self.took = cx.now;
                self.pay(cx, got.granted.credits);
            }
            return;
        };
        if let Ok(got) = answer {
            sum.add(&got.granted);
        }
        if let Some(next) = left.pop_front() {
            self.claim = Some(Self::ask(cx, next));
        } else if let Some((_, sum)) = self.all.take()
            && sum != Granted::default()
        {
            self.won(cx, sum);
        }
    }

    fn won(&mut self, cx: &mut Cx, got: Granted) {
        let coins = got.credits;
        self.won = Some(got);
        self.pay(cx, coins);
    }

    /// The coins on the sheet go to the others, up in the corner.
    fn pay(&mut self, cx: &mut Cx, coins: u64) {
        cx.sound("pipFull");
        if coins == 0 {
            paid(cx);
        } else {
            self.fly = Some(Flight::new(cx, coins));
        }
    }

    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, at: Room, us: &Us) -> Option<Lead> {
        let seen = cx.desk.get::<Inbox>(PATH);
        // One came while this is open.
        let known = cx.desk.get::<Mail>(MAIL).now.map_or(0, |m| m.newest);
        if let Some(list) = &seen.now
            && !seen.busy
            && seen.trouble.is_none()
            && known > list.messages.iter().map(|m| m.id).max().unwrap_or(0)
        {
            cx.desk.refresh(PATH);
        }
        self.list(ui, cx, at, seen.now.as_deref(), seen.busy);
        self.code(ui, cx, at);
        let lead = match seen.now.as_deref().and_then(|l| l.messages.iter().find(|m| Some(m.id) == self.open)) {
            Some(letter) => self.sheet(ui, cx, at, letter, us),
            None => None,
        };
        self.prize(ui, at, us);
        if let Some(fly) = &self.fly
            && !fly.show(ui, at, cx.now)
        {
            self.fly = None;
        }
        lead
    }

    fn list(&mut self, ui: &mut Ui, cx: &mut Cx, at: Room, list: Option<&Inbox>, busy: bool) {
        let wide = 772.0_f32.min(at.w - 2.0 * at.edge - 320.0);
        // With room around the rows for their shadows and marks.
        let el = col().inset(Len::Auto, 104.0, at.edge - 24.0, 0.0).width(wide + 40.0);
        el.show(ui, |ui| {
            let Some(list) = list else {
                col().pads(16.0, 38.0, 0.0, 0.0).show(ui, |ui| {
                    if nothing(ui, busy, "No connection") {
                        cx.desk.refresh(PATH);
                    }
                });
                return;
            };
            if list.messages.is_empty() {
                row().pads(16.0, 38.0, 0.0, 0.0).show(ui, |ui| _ = kit::on_picture("No mail", LABEL).show(ui));
                return;
            }
            let clock = cx.clock;
            let waiting = || list.messages.iter().filter(|m| m.holds(clock));
            let many = waiting().count() > 1;
            if many {
                let all = self.all.is_some();
                let one = slab("Collect all").sym(symbols::GIFT).tone(Tone::Yellow).small().min_height(38.0).busy(all);
                row().pads(16.0, 8.0, 0.0, 10.0).rigid().show(ui, |ui| {
                    if one.show(ui).clicked && self.claim.is_none() {
                        let mut ids: VecDeque<u64> = waiting().map(|m| m.id).collect();
                        self.claim = ids.pop_front().map(|id| Self::ask(cx, id));
                        self.all = Some((ids, Granted::default()));
                    }
                });
            }
            let n = list.messages.len();
            let mut open = None;
            let rows = aim_ui::widgets::list(n + 1, letter::HIGH + 16.0).to_read().fade(96.0).key("letters");
            rows.expand(1.0).show(ui, |ui, i| {
                let Some(m) = list.messages.get(i) else { return };
                col().pads(16.0, 8.0, 24.0, 8.0).expand(1.0).show(ui, |ui| {
                    if letter::in_line(ui, m, clock) {
                        open = Some(i);
                    }
                });
            });
            if let Some(m) = open.map(|i| &list.messages[i]) {
                self.open(cx, list, m);
            }
        });
    }

    fn open(&mut self, cx: &mut Cx, list: &Inbox, m: &Letter) {
        self.open = Some(m.id);
        if m.read_at > 0.0 {
            return;
        }
        cx.desk.send::<Read>(Method::Post, &format!("/inbox/{}/read", m.id), &json!({}));
        let mut list = list.clone();
        list.swap(&Letter { read_at: cx.clock, ..m.clone() });
        Self::put(cx, list);
    }

    fn code(&mut self, ui: &mut Ui, cx: &mut Cx, at: Room) {
        let el = col().inset(at.edge, Len::Auto, Len::Auto, 44.0).width(300.0);
        el.show(ui, |ui| {
            let ready = !self.code.trim().is_empty();
            let busy = self.redeem.is_some();
            let tone = if ready { Tone::Yellow } else { Tone::Plum };
            let field = entry("code", "").hint("Got a code?").most(32).wrong(self.wrong.as_deref());
            let typed = field.button("Use", None, ready, tone).busy(busy).show(ui, &mut self.code);
            if typed.changed {
                self.wrong = None;
                self.code.make_ascii_uppercase();
            }
            if (typed.sent || typed.act) && ready && !busy {
                let code = self.code.trim().to_owned();
                if is_code(&code) {
                    self.redeem =
                        Some(cx.desk.send::<Claimed>(Method::Post, "/codes/redeem", &json!({ "code": code })));
                } else {
                    cx.sound("uiError");
                    self.wrong = Some(BAD_CODE.into());
                }
            }
        });
    }

    fn sheet(&mut self, ui: &mut Ui, cx: &mut Cx, at: Room, m: &Letter, us: &Us) -> Option<Lead> {
        let holds = m.holds(cx.clock);
        let meant = cx.now - self.took > MEANT;
        let (mut shut, mut lead) = (false, None);
        let closed = letter::paper(ui, m, |ui| {
            letter::inside(ui, m, us.reader(), cx.clock);
            row().gap(14.0).pads(0.0, 0.0, 0.0, 7.0).show(ui, |ui| {
                let busy = self.claim.is_some_and(|(id, _)| id == m.id);
                if holds && slab("Collect").tone(Tone::Yellow).busy(busy).show(ui).clicked && self.claim.is_none() {
                    self.claim = Some(Self::ask(cx, m.id));
                }
                let go = m.go.as_deref().filter(|g| known().letters.contains_key(*g));
                if let Some(go) = go {
                    let tone = if holds { Tone::Plum } else { Tone::Yellow };
                    let busy = go == "play" && cx.lobby.waiting;
                    if slab(&known().letters[go]).key("go").tone(tone).busy(busy).show(ui).clicked && meant {
                        lead = match go {
                            "play" => Some(Lead::Play),
                            "ranked" => Some(Lead::Page(Page::Ranked)),
                            "weekly" => Some(Lead::Page(Page::Weekly)),
                            "locker" => Some(Lead::Page(Page::Locker)),
                            _ => Some(Lead::News),
                        };
                    }
                }
                shut = slab("Close").show(ui).clicked && meant;
            });
        });
        if m.reward.credits > 0 {
            purse(ui, at, us.coins);
        }
        if shut || closed || lead.is_some() {
            self.open = None;
            ui.again();
        }
        lead
    }

    /// What a code, or all of the letters, brought.
    fn prize(&mut self, ui: &mut Ui, at: Room, us: &Us) {
        let Some(won) = &self.won else { return };
        let mut ok = false;
        let closed = parts::sheet(ui, "you-got", 620.0, 26.0, |ui| {
            parts::title(ui, "You got", 52.0);
            letter::bits(ui, won, us.reader(), kit::CREAM, 14.0, 620.0);
            row().show(ui, |ui| ok = slab("OK").tone(Tone::Yellow).show(ui).clicked);
        });
        if won.credits > 0 {
            purse(ui, at, us.coins);
        }
        if ok || closed {
            self.won = None;
            ui.again();
        }
    }

    /// A letter came: how many wait, and the newest nobody has read.
    pub fn heard(kind: &str, message: &Value, cx: &mut Cx) -> bool {
        if kind != "mail" {
            return false;
        }
        if let Ok(mail) = Mail::deserialize(message) {
            cx.desk.put(MAIL, mail);
        }
        true
    }
}

/// Coins, cases and things are others now: whoever shows them asks again.
pub fn paid(cx: &mut Cx) {
    for path in ["/cases", "/profile", "/inventory"] {
        cx.desk.refresh(path);
    }
}

/// Our coins again, over the shade, for the ones on the sheet to fly to.
fn purse(ui: &mut Ui, at: Room, credits: u64) {
    ui.float("purse", Level::Dialog, Place::Window, false, |ui| {
        let el = row().inset(Len::Auto, 38.0, at.edge, Len::Auto).enter(Transition::fade(160.0).delay(300.0));
        el.show(ui, |ui| coins(ui, credits, kit::MID));
    });
}
