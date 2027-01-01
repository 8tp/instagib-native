//! Who is at the Drive-in, in the scores' place: on Tab, and beside the pause menu. What can be done
//! with somebody stands on their row while it is pointed at. Those who live there come last.
//! `screens/plaza/People.tsx`, `people.css`.

use std::sync::OnceLock;

use aim_ui::prelude::*;
use ig_desk::{Method, Ticket, Trouble};
use ig_items::{Loadout, Slot};
use ig_shell::kit::{self, BRIGHT, Symbol, Tone, slab, symbols, words};
use ig_shell::{Ask, Cx, Page, names};
use serde::Deserialize;
use serde_json::json;

use super::stand::head;
use crate::battle::Battle;
use crate::corner::Corner;
use crate::guide::Guide;
use crate::here::Here;
use crate::tables::tables;
use crate::talk::Talk;
use crate::wire::{From, Kind, Person, Who};

/// More than that stand in two columns; so many rows come down to the keys.
const ONE_COLUMN: usize = 9;
const REACHES: usize = 11;
/// It lies where the keys are written, under the pause menu.
pub fn full(people: usize) -> bool {
    people > ONE_COLUMN && people.div_ceil(2) > REACHES
}

/// How long "Sure?" waits.
const SURE: f64 = 3.0;
const FRIENDS: &str = "/friends?for=plaza";
const TAKES: [(From, &str); 3] = [(From::Everyone, "Everyone"), (From::Friends, "Friends"), (From::Nobody, "Nobody")];

#[derive(Debug, Default, Deserialize)]
struct Named {
    name: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Friends {
    friends: Vec<Named>,
    incoming: Vec<Named>,
    outgoing: Vec<Named>,
    blocked: Vec<Named>,
}

/// What somebody is to us. None: one of the two has no list of friends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bond {
    Friend,
    Sent,
    Asks,
    Blocked,
    None,
}

impl Friends {
    fn bond(&self, name: &str) -> Bond {
        let has = |l: &[Named]| l.iter().any(|f| f.name == name);
        match () {
            () if has(&self.blocked) => Bond::Blocked,
            () if has(&self.incoming) => Bond::Asks,
            () if has(&self.outgoing) => Bond::Sent,
            () if has(&self.friends) => Bond::Friend,
            () => Bond::None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Busy {
    Trading,
    Playing,
    Battling,
}

impl Busy {
    fn shown(self) -> (&'static str, Symbol) {
        match self {
            Busy::Trading => ("Trading", symbols::TRADES),
            Busy::Playing => ("Playing", symbols::DICE),
            Busy::Battling => ("Battling", symbols::DUEL),
        }
    }
}

/// What was pressed on a row.
enum Act {
    Ask(Kind),
    Friend(&'static str),
    Sure,
    Report,
}

/// A row: who it is, what they are to us, and what they are doing.
struct One<'a> {
    p: &'a Person,
    me: bool,
    bond: Option<Bond>,
    busy: Option<Busy>,
    /// They can be asked for a trade, and for a battle.
    trade: bool,
    battle: bool,
}

#[derive(Debug, Default)]
pub struct List {
    sent: Vec<Ticket>,
    /// "Block" was pressed once: of whom, and when.
    sure: Option<(Who, f64)>,
    /// To be reported, for the game's own question about that.
    pub reported: Option<Who>,
}

/// What of the Drive-in the list knows and touches.
pub struct Around<'a> {
    pub me: &'a str,
    pub talk: &'a mut Talk,
    pub battle: &'a Battle,
    pub corner: &'a Corner,
    pub guide: &'a mut Guide,
    pub here: &'a Here,
}

fn why(t: &Trouble) -> &'static str {
    match t.error.as_str() {
        _ if t.no_line() => "No connection",
        "guest" => "Sign in first",
        "rate_limited" => "Slow down",
        "not_found" => "No player of that name",
        "self" => "That’s you",
        "refuses" => "Takes no requests",
        "their_inbox_full" => "Try later",
        "too_many_requests" => "Too many open requests",
        "friends_full" => "Your list is full",
        "their_list_full" => "Their list is full",
        "you_blocked" => "You blocked them",
        "no_request" => "The request is gone",
        _ => "That didn’t work",
    }
}

fn locals() -> &'static [(String, Loadout)] {
    static ALL: OnceLock<Vec<(String, Loadout)>> = OnceLock::new();
    ALL.get_or_init(|| {
        let looks = |v: &serde_json::Value| Loadout::deserialize(v).unwrap_or_default();
        tables().places.residents.iter().map(|r| (r.name.clone(), looks(&r.looks))).collect()
    })
}

impl List {
    fn answers(&mut self, cx: &mut Cx) {
        self.sent.retain(|ticket| {
            let Some(answer) = cx.desk.answer::<serde_json::Value>(*ticket) else { return true };
            cx.desk.refresh("/friends");
            if let Err(t) = answer {
                cx.ask(Ask::Tell(why(&t).into()));
                cx.sound("uiError");
            }
            false
        });
    }

    fn rows<'a>(talk: &'a Talk, a: (&str, &Battle, &Corner), friends: Option<&Friends>) -> Vec<One<'a>> {
        let (me, battle, corner) = a;
        let fights = |id: &str| battle.seen.values().any(|b| b.a.id == id || b.b.id == id);
        let sits = |id: &str| corner.seats.values().any(|s| *s.who == *id);
        let one = |p: &'a Person| {
            let busy = match () {
                () if fights(&p.id) => Some(Busy::Battling),
                () if p.busy => Some(if sits(&p.id) { Busy::Playing } else { Busy::Trading }),
                () => None,
            };
            let bond = friends.filter(|_| !p.guest).map(|f| f.bond(&p.name));
            let asked = talk.asked.iter().any(|a| a.to == p.id);
            let trade = p.id != *me && p.trades && !p.busy && !asked && bond != Some(Bond::Blocked);
            One { p, me: p.id == *me, bond, busy, trade, battle: trade && corner.open && !p.no_battles }
        };
        let mut all: Vec<One> = talk.people.values().map(one).collect();
        let key = |o: &One| (!o.me, o.bond != Some(Bond::Friend), o.p.name.to_lowercase());
        all.sort_by_cached_key(key);
        all
    }

    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, a: Around) {
        self.answers(cx);
        kit::wear(&kit::MATCH);
        let friends = if cx.desk.me().signed_in() { cx.desk.get::<Friends>(FRIENDS).now } else { None };
        let at = kit::room_in_match(ui);
        let wide = (at.w - 2.0 * at.edge - 388.0).min(980.0);
        let all = List::rows(a.talk, (a.me, a.battle, a.corner), friends.as_deref());
        let (two, n) = (all.len() > ONE_COLUMN, all.len());
        let rows = if two { n.div_ceil(2) } else { n }.max(1);
        let high = match two {
            true => ((560.0 - 4.0 * rows as f32) / rows as f32).min(46.0),
            false => ((566.0 - 5.0 * rows as f32) / rows as f32).min(58.0),
        };
        let (mut did, mut takes) = (None, None);
        let panel = col().at(at.edge + 388.0, 36.0).width(wide).max_height(738.0).round(6.0);
        panel.fill(kit::NIGHT.alpha(0.96)).pads(0.0, 0.0, 0.0, 14.0).show(ui, |ui| {
            let room = a.here.joined.as_ref().map(|j| if j.people > 0 { j.people } else { tables().hub.people });
            let asks = a.here.joined.as_ref().is_some_and(|j| j.gate.ok).then_some(a.talk.requests);
            header(ui, n, room, asks, &mut takes);
            let list = row().id(Id::global("people")).pads(8.0, 10.0, 8.0, 0.0).gap(8.0).scroll_y();
            list.align(Align::Start).show(ui, |ui| {
                let some = all.chunks(if two { rows } else { n.max(1) });
                for (i, some) in some.enumerate() {
                    let gap = if two { 4.0 } else { 5.0 };
                    col().key(i).grow(1.0).min_width(0.0).gap(gap).show(ui, |ui| {
                        for o in some {
                            if let Some(act) = self.one(ui, o, high, two) {
                                did = Some((o.p.id.clone(), o.p.name.clone(), act));
                            }
                        }
                    });
                }
                if two && n <= rows {
                    spring(ui);
                }
            });
            residents(ui);
        });
        drop(all);
        if let Some(takes) = takes {
            cx.sound("uiClick");
            a.talk.take_requests(takes);
        }
        let Some((id, name, act)) = did else { return };
        match act {
            Act::Ask(kind) => {
                cx.sound("uiClick");
                // The server says no to somebody out of reach. Then a chip leads the way to them.
                a.talk.ask(&id, kind, None);
                a.guide.lead(Some(id), cx.now);
                cx.open(Page::Plaza);
            }
            Act::Friend(path) => {
                cx.sound(if path == "/friends/block" { "uiBack" } else { "uiClick" });
                self.sure = None;
                let body = json!({ "name": name });
                self.sent.push(cx.desk.send::<serde_json::Value>(Method::Post, path, &body));
            }
            Act::Sure => {
                cx.sound("uiBack");
                self.sure = Some((id, cx.now));
            }
            Act::Report => {
                cx.sound("uiClick");
                self.reported = Some(id);
            }
        }
    }

    fn one(&self, ui: &mut Ui, o: &One, high: f32, two: bool) -> Option<Act> {
        static BARE: OnceLock<Loadout> = OnceLock::new();
        let looks = o.p.looks.as_ref().unwrap_or_else(|| BARE.get_or_init(Loadout::default));
        let id = Id::global(("here", &o.p.id));
        let over = ui.peek(id).hovered || ui.peek(id.child("does")).hovered;
        let over = over || self.within(ui, id);
        let mut act = None;
        let (pad, x, wide) = if two { (62.0, 4.0, 54.0) } else { (76.0, 8.0, 62.0) };
        let el = row().id(id).height(high).round(4.0).pads(pad, 0.0, 10.0, 0.0).gap(10.0).align(Align::Center);
        let el = el.fill(BRIGHT.alpha(if over { 0.22 } else { 0.09 })).clickable_only().cursor(Cursor::Arrow);
        el.show(ui, |ui| {
            let off = if o.bond == Some(Bond::Blocked) { 0.45 } else { 1.0 };
            stripe(ui, id, looks, o.me);
            block().at(x, high - (high + 10.0)).size(wide, high + 10.0).opacity(off).show(ui, |ui| {
                head(ui, &o.p.name, looks, wide, high + 10.0);
            });
            let usual = words(if two { 21.0 } else { 25.0 }).line_height(1.35);
            let style = names::style(&mut ui.res.text, &o.p.name, names::font_of(looks), usual);
            line(&o.p.name, style).color(BRIGHT.fade(off)).yields().show(ui);
            if o.bond == Some(Bond::Friend) {
                kit::sym_on_picture(ui, symbols::PEOPLE, 23.0);
            }
            spring(ui);
            if let Some(busy) = o.busy {
                let (word, sign) = busy.shown();
                row().gap(6.0).align(Align::Center).rigid().opacity(0.85).show(ui, |ui| {
                    kit::sym_on_picture(ui, sign, 20.0);
                    line(word, kit::TEXT).color(BRIGHT).show(ui);
                });
            }
            if !o.me {
                // Not there for the eye until it is pointed at, but the keyboard finds them.
                let gap = if two { 4.0 } else { 6.0 };
                let does = row().id(id.child("does")).gap(gap).rigid().margin_top(-5.0);
                let does = if over { does } else { does.inset(Len::Auto, 0.0, 10.0, 0.0).opacity(0.0) };
                does.show(ui, |ui| act = self.does(ui, o, high, two));
            }
        });
        act
    }

    /// The keyboard is on one of its slabs.
    fn within(&self, ui: &Ui, row: Id) -> bool {
        let Some(on) = ui.focused() else { return false };
        DOES.iter().any(|d| row.child(*d) == on)
    }

    fn does(&self, ui: &mut Ui, o: &One, high: f32, two: bool) -> Option<Act> {
        let id = Id::global(("here", &o.p.id));
        let (least, pad, tall) = if two { (34.0, 8.0, high - 9.0) } else { (38.0, 11.0, high - 9.0) };
        let mut act = None;
        let mut one = |ui: &mut Ui, key: &str, sign: Option<Symbol>, words: &str, tone: Tone, does: Act| {
            let s = slab(words).id(id.child(key)).small().center().pad(pad).tone(tone).style(kit::CONTROL);
            let s = if let Some(sign) = sign { s.sym(sign) } else { s };
            if s.min_height(tall.min(38.0)).min_width(least).show(ui).clicked {
                act = Some(does);
            }
        };
        if o.trade {
            one(ui, DOES[0], Some(symbols::TRADES), "Trade", Tone::Paper, Act::Ask(Kind::Trade));
        }
        if o.battle {
            one(ui, DOES[1], Some(symbols::DUEL), "Battle", Tone::Paper, Act::Ask(Kind::Battle));
        }
        match o.bond {
            Some(Bond::None) => one(ui, DOES[2], Some(symbols::PLUS), "", Tone::Plum, Act::Friend("/friends/add")),
            Some(Bond::Asks) => one(ui, DOES[2], Some(symbols::CHECK), "", Tone::Plum, Act::Friend("/friends/accept")),
            _ => {}
        }
        if o.bond == Some(Bond::Blocked) {
            one(ui, DOES[3], None, "Unblock", Tone::Plum, Act::Friend("/friends/unblock"));
        } else if o.bond.is_some() {
            let now = ui.now();
            let since = self.sure.as_ref().filter(|(who, at)| *who == o.p.id && now - at < SURE).map(|s| s.1);
            match since {
                Some(at) => {
                    ui.wake_at(at + SURE);
                    one(ui, DOES[3], None, "Sure?", Tone::Red, Act::Friend("/friends/block"));
                }
                None => one(ui, DOES[3], Some(symbols::BLOCK), "", Tone::Plum, Act::Sure),
            }
        }
        one(ui, DOES[4], Some(symbols::FLAG), "", Tone::Plum, Act::Report);
        act
    }
}

const DOES: [&str; 5] = ["trade", "battle", "add", "block", "report"];

/// Their card begins behind the head and goes out toward the name.
fn stripe(ui: &mut Ui, row: Id, looks: &Loadout, me: bool) {
    if me {
        ui.canvas(block().cover(), |p, size| {
            p.clipped(rect(0.0, 0.0, 5.0, size.y), Corners::SQUARE, |p| {
                p.shape(size.to_rect(), Corners::round(4.0), BRIGHT, None);
            });
        });
    }
    let card = looks.get(Slot::Card).and_then(|c| c.id.strip_prefix("card.").filter(|n| *n != "slate"));
    if let Some(card) = card {
        // As `object-fit: cover`: as wide as the strip, and cut above and below.
        let wide = 0.46 * ui.rect_of(row).map_or(0.0, |r| r.w);
        let soft = block().at(0.0, 0.0).width(wide).height(pct(100.0)).fade_edges(0.0, 0.0, 0.55 * wide, 0.0);
        soft.show(ui, |ui| {
            ui.canvas(block().cover(), |p, size| {
                let id = p.res.images.get(&format!("career/card/{card}"));
                p.image(id, size.to_rect(), Corners::round(4.0), 0.66);
            });
        });
    }
}

fn header(ui: &mut Ui, n: usize, room: Option<u32>, asks: Option<From>, takes: &mut Option<From>) {
    row().height(88.0).gap(18.0).pads(18.0, 0.0, 18.0, 0.0).align(Align::Center).rigid().show(ui, |ui| {
        col().gap(5.0).expand(1.0).min_width(0.0).show(ui, |ui| {
            let (name, style) = kit::name_big(&tables().name, 42.0);
            line(&name, style.line_height(1.05)).color(BRIGHT).show(ui);
            row().gap(7.0).align(Align::Center).show(ui, |ui| {
                kit::sym_on_picture(ui, symbols::PERSON, 19.0);
                let words = room.map_or(n.to_string(), |r| format!("{n} of {r}"));
                line(&words, kit::TEXT).color(BRIGHT).show(ui);
            });
        });
        let Some(now) = asks else { return };
        col().gap(6.0).align(Align::End).rigid().show(ui, |ui| {
            row().gap(6.0).align(Align::Center).show(ui, |ui| {
                kit::sym_on_picture(ui, symbols::TRADES, 20.0);
                line("Requests from", kit::TEXT).color(BRIGHT).show(ui);
            });
            row().gap(10.0).show(ui, |ui| {
                for (one, label) in TAKES {
                    let s = slab(label).key(label).small().pad(12.0).style(kit::CONTROL).chosen(one == now);
                    if s.min_height(34.0).show(ui).clicked {
                        *takes = Some(one);
                    }
                }
            });
        });
    });
}

fn residents(ui: &mut Ui) {
    let el = row().margin_top(8.0).pads(18.0, 4.0, 18.0, 0.0).justify(Justify::Between).rigid().opacity(0.8);
    el.show(ui, |ui| {
        for (name, looks) in locals() {
            row().key(name).gap(6.0).align(Align::Center).rigid().show(ui, |ui| {
                head(ui, name, looks, 34.0, 36.0);
                line(name, kit::TEXT.line_height(1.0)).color(BRIGHT).show(ui);
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn somebody_blocked_is_nothing_else() {
        let list: Friends = serde_json::from_value(json!({
            "friends": [{ "name": "pal" }], "incoming": [{ "name": "rookie" }], "blocked": [{ "name": "pal" }]
        }))
        .unwrap();
        assert_eq!(["pal", "rookie", "x"].map(|n| list.bond(n)), [Bond::Blocked, Bond::Asks, Bond::None]);
        assert!(!locals().is_empty());
    }
}
