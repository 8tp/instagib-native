//! The page: two lists at the left; at the right the friend that is pointed at, or the chat.
//! `src/screens/Friends.tsx`, `live/pages/Friends.tsx`, `friends.css`.

use std::sync::Arc;

use aim_ui::prelude::*;
use ig_items::Loadout;
use ig_shell::kit::{self, Room, SHADE, Tone, slab, symbols};
use ig_shell::{Ask, Cx, Doll, Mode, Shown, portrait};

use super::chat::Chat;
use super::list::{Friend, Friends, List};
use super::person::{self, GAP, HIGH, Person, With};
use super::privacy;
use crate::duel::Duel;
use crate::home::data::worn;
use crate::known::{known, skin};
use crate::line::{self, Line};
use crate::manners::Manners;
use crate::parts::{entry, nothing, of};

/// Not everybody the pointer runs across.
const POINT: f64 = 0.09;
/// A match of our own holds as many.
const MOST: u32 = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Friends,
    Online,
}

/// Which list somebody is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Asks,
    Mate,
    Sent,
    Here { me: bool },
}

#[derive(Default)]
pub struct Page {
    tab: Tab,
    name: String,
    wrong: Option<&'static str>,
    /// The sheet with who may ask us.
    private: bool,
    /// Who stands at the right.
    shown: Option<String>,
    /// On whom the pointer is, and since when.
    point: Option<(String, f64)>,
    chat: Chat,
}

/// What the page is built from besides its own.
pub struct Of<'a> {
    pub friends: &'a mut Friends,
    pub duel: &'a mut Duel,
    pub manners: &'a mut Manners,
    pub line: &'a Line,
}

/// Where somebody plays, if it is a match of the list: only then its map is known.
fn place(cx: &Cx, join: Option<&String>) -> Option<(String, String)> {
    let room = cx.lobby.rooms.as_deref()?.iter().find(|r| Some(&r.id) == join)?;
    Some((room.id.clone(), format!("{}, {} of {}", known().map(&room.map_id), room.players, room.capacity)))
}

impl Page {
    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, mut with: Of) {
        kit::wear(&kit::MENU);
        let at = kit::room(ui);
        let seen = with.friends.list(cx);
        let guest = seen.is_none();
        let (list, busy) = seen.map_or((None, false), |s| (s.now, s.busy));
        self.ground(ui);
        if kit::top_bar(ui, "Friends") {
            ui.cue(Cue::Back);
            cx.ask(Ask::Back);
        }
        if list.is_some() {
            row().inset(Len::Auto, 32.0, at.edge, Len::Auto).show(ui, |ui| {
                if slab("Privacy").sym(symbols::LOCK).show(ui).clicked {
                    self.private = true;
                }
            });
        }
        let shown = list.as_deref().filter(|_| self.tab == Tab::Friends).and_then(|l| self.shown(cx, l)).cloned();
        let of_ours = |f: &Friend| list.as_deref().is_some_and(|l| l.has(&f.name));
        let alone = self.tab == Tab::Friends && (guest || (list.is_some() && shown.is_none()));
        let left = col().inset(at.edge, 112.0, Len::Auto, 0.0).width(600.0).gap(24.0);
        left.show(ui, |ui| {
            self.tabs(ui, list.as_deref(), with.line);
            match (self.tab, &list) {
                (Tab::Online, _) => self.online(ui, cx, list.as_ref(), &mut with),
                (Tab::Friends, _) if guest => {
                    col().gap(16.0).align(Align::Start).show(ui, |ui| {
                        invite(ui, cx);
                        let one = slab("Sign in").sym(symbols::PERSON).margin_top(14.0);
                        if one.show(ui).clicked {
                            cx.open(ig_shell::Page::Account);
                        }
                    });
                }
                (Tab::Friends, None) => {
                    col().pads(0.0, 30.0, 0.0, 0.0).show(ui, |ui| {
                        if nothing(ui, busy, "No connection") {
                            with.friends.again(cx);
                        }
                    });
                }
                (Tab::Friends, Some(list)) => self.friends(ui, cx, list, shown.as_ref(), alone, &mut with),
            }
        });
        match (&shown, self.tab) {
            (Some(f), _) => stands(ui, cx, at, f, of_ours(f), with.manners),
            (None, Tab::Online) => {
                let us = cx.desk.me().user.as_ref().map(|u| u.username.clone());
                self.chat.view(ui, cx, at, with.line, us.as_deref(), with.manners);
            }
            _ => {}
        }
        if let Some(list) = list.as_deref().filter(|_| self.private)
            && privacy::sheet(ui, cx, list, with.friends)
        {
            self.private = false;
        }
    }

    fn ground(&self, ui: &mut Ui) {
        kit::image(ui, block().cover().fill(Color::hex(0x6B4A66)), "room");
        let chat = self.tab == Tab::Online;
        ui.canvas(block().cover(), |p, size| {
            let all = size.to_rect();
            if chat {
                p.fill(all, SHADE.alpha(0.4));
            } else {
                let stops = [(0.0, SHADE.alpha(0.46)), (0.56, SHADE.alpha(0.0))];
                p.gradient(all, Corners::SQUARE, 90.0, &stops);
            }
        });
    }

    fn tabs(&mut self, ui: &mut Ui, list: Option<&List>, line: &Line) {
        let friends = list.map_or(0, |l| l.online().count() as u32);
        let here = line.presence.as_ref().map_or(0, |p| p.players.len() as u32 + p.guests);
        let all = [(Tab::Friends, "Friends", symbols::PEOPLE, friends), (Tab::Online, "Online", symbols::PERSON, here)];
        row().gap(10.0).show(ui, |ui| {
            let mut shoulders = kit::Shoulders::default();
            for (tab, word, symbol, count) in all {
                let count = (count > 0).then(|| count.to_string());
                let one = slab(word).key(word).sym(symbol).small().min_height(42.0).pad(13.0).chosen(self.tab == tab);
                let one = if let Some(n) = &count { one.count(n) } else { one };
                let r = one.show(ui);
                shoulders.one(r.id, self.tab == tab);
                if r.clicked {
                    self.tab = tab;
                    ui.again();
                }
            }
            if let Some(to) = shoulders.lead(ui, false) {
                self.tab = all[to].0;
                ui.again();
            }
        });
    }

    /// The one that is pointed at, and the first until then.
    fn shown<'a>(&mut self, cx: &Cx, list: &'a List) -> Option<&'a Friend> {
        if let Some((name, _)) = self.point.take_if(|(_, since)| cx.now - *since >= POINT) {
            self.shown = Some(name);
        }
        let all = || list.incoming.iter().chain(&list.friends).chain(&list.outgoing);
        all().find(|f| Some(&f.name) == self.shown.as_ref()).or_else(|| all().next())
    }

    fn friends(
        &mut self,
        ui: &mut Ui,
        cx: &mut Cx,
        all: &Arc<List>,
        shown: Option<&Friend>,
        alone: bool,
        with: &mut Of,
    ) {
        match with.friends.added() {
            Some(Ok(())) => self.name.clear(),
            Some(Err(why)) => self.wrong = Some(why),
            None => {}
        }
        col().expand(1.0).min_height(0.0).gap(16.0).show(ui, |ui| {
            col().width(590.0).show(ui, |ui| {
                let ready = !self.name.trim().is_empty();
                let busy = with.friends.adding();
                let field = entry("add-friend", "").hint("Name").most(20).wrong(self.wrong);
                let typed =
                    field.button("Add", Some(symbols::PLUS), ready, Tone::Paper).busy(busy).show(ui, &mut self.name);
                if typed.changed {
                    self.wrong = None;
                }
                if (typed.sent || typed.act) && ready && !busy {
                    with.friends.add(cx, self.name.trim());
                }
            });
            if alone {
                row().show(ui, |ui| invite(ui, cx));
            }
            let (asks, mates) = (all.incoming.len(), all.friends.len());
            let n = asks + mates + all.outgoing.len();
            let (mut join, mut on) = (None, None);
            // One more, so that the last can be scrolled clear of the edge.
            list(n + 1, HIGH + GAP).to_read().fade(96.0).key("friends").width(590.0).expand(1.0).show(ui, |ui, i| {
                let (kind, f) = match i {
                    _ if i >= n => return,
                    _ if i < asks => (Kind::Asks, &all.incoming[i]),
                    _ if i < asks + mates => (Kind::Mate, &all.friends[i - asks]),
                    _ => (Kind::Sent, &all.outgoing[i - asks - mates]),
                };
                let to = place(cx, f.join.as_ref());
                let person = Person {
                    kind,
                    name: &f.name,
                    head: &portrait::head(&f.name, &f.looks),
                    admin: f.admin,
                    verified: f.verified,
                    online: f.online,
                    in_match: f.in_match,
                    to: to.as_ref().map(|(room, place)| (room.as_str(), place.as_str())),
                    friend: kind == Kind::Mate,
                    asked: false,
                    new: false,
                    shown: shown.is_some_and(|s| s.name == f.name),
                };
                let Of { friends, duel, manners, .. } = &mut *with;
                if person.row(ui, cx, &mut With { friends, duel, manners, join: &mut join }) {
                    on = Some(f.name.clone());
                }
            });
            go(cx, join);
            self.pointed(ui, cx, on);
        });
    }

    fn pointed(&mut self, ui: &mut Ui, cx: &Cx, on: Option<String>) {
        match on {
            Some(name) if self.shown.as_ref() == Some(&name) => self.point = None,
            Some(name) if self.point.as_ref().is_some_and(|p| p.0 == name) => {}
            Some(name) => {
                self.point = Some((name, cx.now));
                ui.wake_at(ui.now() + POINT);
            }
            None => self.point = None,
        }
    }

    fn online(&mut self, ui: &mut Ui, cx: &mut Cx, mine: Option<&Arc<List>>, with: &mut Of) {
        let Some(here) = with.line.presence.as_ref() else {
            col().pads(0.0, 30.0, 0.0, 0.0).show(ui, |ui| _ = nothing(ui, cx.lobby.trouble.is_none(), "No connection"));
            return;
        };
        let us = cx.desk.me().user.as_ref().map(|u| u.username.clone());
        let n = here.players.len();
        let (ours, bare) = (worn(cx), Loadout::default());
        let mut join = None;
        list(n + 1, HIGH + GAP).to_read().fade(96.0).key("online").width(590.0).expand(1.0).show(ui, |ui, i| {
            if i == n {
                if here.guests > 0 {
                    let words = of(here.guests as usize, "guest");
                    row().pads(14.0, 12.0, 14.0, 12.0).show(ui, |ui| _ = kit::on_picture(&words, kit::LABEL).show(ui));
                }
                return;
            }
            let line::Person { name, in_match, admin, verified } = &here.players[i];
            let friend = mine.and_then(|l| l.friends.iter().find(|f| f.name == *name));
            let me = us.as_ref() == Some(name);
            let to = place(cx, friend.and_then(|f| f.join.as_ref()));
            let person = Person {
                kind: Kind::Here { me },
                name,
                head: &portrait::head(name, friend.map_or(if me { &ours } else { &bare }, |f| &f.looks)),
                admin: *admin,
                verified: *verified,
                online: true,
                in_match: *in_match,
                to: to.as_ref().map(|(room, place)| (room.as_str(), place.as_str())),
                friend: friend.is_some(),
                asked: mine.is_some_and(|l| l.asked(name)),
                new: !me && mine.is_some_and(|l| !l.knows(name)),
                shown: false,
            };
            let Of { friends, duel, manners, .. } = &mut *with;
            person.row(ui, cx, &mut With { friends, duel, manners, join: &mut join });
        });
        go(cx, join);
    }
}

fn go(cx: &mut Cx, join: Option<String>) {
    if let Some(room) = join {
        cx.sound("go");
        cx.ask(Ask::Join(room));
    }
}

/// A match only we know of, with the computer until somebody comes.
fn invite(ui: &mut Ui, cx: &mut Cx) {
    let one = slab("Play with a friend").tone(Tone::Yellow).sym(symbols::LINK).two(None).margin_top(14.0);
    if one.busy(cx.lobby.waiting).show(ui).clicked {
        let map = known().any_map(cx.clock as usize / 1000).to_owned();
        cx.ask(Ask::Create { map, mode: Mode::Ffa, public: false, capacity: MOST, bots: true });
    }
}

/// The friend at the right, as large as life.
fn stands(ui: &mut Ui, cx: &mut Cx, at: Room, f: &Friend, ours: bool, manners: &mut Manners) {
    let high = 500.0;
    let box_ = rect(at.edge + 800.0 - high / 2.0, at.h - 56.0 - high, high, high);
    let what = Shown::Robot { looks: f.looks.clone(), skin: skin(&f.name, &f.looks), doing: None };
    cx.dolls.push(Doll { at: box_, what, turn: 0.0, near: 1.0 });
    let says = match f {
        // Nobody is told where people are who are no friends yet.
        _ if !ours => "",
        Friend { in_match: true, .. } => "In a match",
        Friend { online: true, .. } => "Online",
        _ => "Away",
    };
    let fade = Transition::fade(160.0);
    let el = col().key(&f.name).inset(at.edge + 962.0, Len::Auto, at.edge, 236.0).gap(12.0).align(Align::Start);
    el.enter(fade).show(ui, |ui| {
        person::big(ui, f, says);
        row().gap(14.0).margin_top(12.0).show(ui, |ui| {
            if slab("Card").sym(symbols::CARD).small().min_height(38.0).show(ui).clicked {
                cx.ask(Ask::Player(f.name.clone()));
            }
            if slab("Report").sym(symbols::FLAG).small().min_height(38.0).show(ui).clicked {
                manners.report(&f.name);
            }
        });
    });
}
