//! Somebody's card, their robot, what they wear, and what there is to do about them. The web game has
//! no page for it: this is the right half of its friends page (`src/screens/Friends.tsx`), and what
//! its lists offer for a name.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use aim_ui::prelude::*;
use ig_desk::{Method, Ticket, Trouble};
use ig_items::{Loadout, Slot, Tier};
use ig_shell::kit::{self, CONTROL, CREAM, MID, Slab, TINY, Tone, slab, symbols};
use ig_shell::{Ask, Cx, Page};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::You;
use crate::card::{self, card};
use crate::known::color;
use crate::parts::{ROW, backdrop, nothing, scroller, stand, waiting};
use crate::report::Report;
use crate::wire::CardSaid;

const FRIENDS: &str = "/friends?for=career";
/// How long "Sure?" waits for the second press, in seconds.
const SURE: f64 = 3.0;
/// Nobody answers for the server if it does not: a question is over two seconds after its time.
const LATE: f64 = 2000.0;
/// So large is a unit of the card.
const ONE: f32 = 21.0;

// --- what the server says

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Friends {
    friends: Vec<Person>,
    /// They asked us.
    incoming: Vec<Person>,
    /// We asked them.
    outgoing: Vec<Person>,
    blocked: Vec<Person>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Person {
    name: String,
    looks: Loadout,
    online: bool,
    in_match: bool,
    /// The match, while there is a place for us in it.
    join: Option<String>,
}

/// What they are to us.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Tie<'a> {
    Me,
    /// We have no account, and so no friends.
    Guest,
    /// The list is on its way.
    Unknown,
    Nobody,
    Friend(&'a Person),
    AsksUs,
    Asked,
    Blocked,
}

/// And what they wear, if the list says it.
fn tie<'a>(list: Option<&'a Friends>, you: &You, name: &str) -> (Tie<'a>, Option<&'a Loadout>) {
    if you.is(name) {
        return (Tie::Me, None);
    }
    if !you.signed {
        return (Tie::Guest, None);
    }
    let Some(list) = list else { return (Tie::Unknown, None) };
    let of = |all: &'a [Person]| all.iter().find(|p| p.name.eq_ignore_ascii_case(name));
    if let Some(p) = of(&list.friends) {
        (Tie::Friend(p), Some(&p.looks))
    } else if let Some(p) = of(&list.incoming) {
        (Tie::AsksUs, Some(&p.looks))
    } else if let Some(p) = of(&list.outgoing) {
        (Tie::Asked, Some(&p.looks))
    } else if of(&list.blocked).is_some() {
        (Tie::Blocked, None)
    } else {
        (Tie::Nobody, None)
    }
}

impl Tie<'_> {
    /// One line under the card.
    fn says(self) -> &'static str {
        match self {
            Tie::Friend(p) if p.in_match => "In a match",
            Tie::Friend(p) if p.online => "Online",
            Tie::Friend(_) => "Away",
            Tie::AsksUs => "Request",
            Tie::Asked => "Request sent",
            Tie::Blocked => "Blocked",
            _ => "",
        }
    }
}

/// Why the server did not do it: `use-friends.ts`.
fn why_not(why: &Trouble) -> &'static str {
    match why.error.as_str() {
        _ if why.no_line() => "No connection",
        "guest" => "Sign in first",
        "rate_limited" => "Slow down",
        "not_found" => "No player of that name",
        "refuses" => "Takes no requests",
        "their_inbox_full" => "Try later",
        "too_many_requests" => "Too many open requests",
        "friends_full" => "Your list is full",
        "their_list_full" => "Their list is full",
        "no_request" => "The request is gone",
        "self" => "That’s you",
        "you_blocked" => "You blocked them",
        _ => "That didn’t work",
    }
}

/// Where the card of somebody is. A name that no account can have is asked for as one that nobody has.
pub fn card_of(name: &str) -> String {
    let plain = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    format!("/players/{}/card?for=career", if plain { name } else { "-" })
}

// --- the page

#[derive(Default)]
pub struct Player {
    name: String,
    path: String,
    friends: Option<Arc<Friends>>,
    /// What was pressed, until the server has answered.
    doing: Option<(&'static str, Ticket)>,
    /// Pressed once already, and until when it asks.
    sure: Option<(&'static str, f64)>,
    /// For this player's answer to a duel we wait, until then by the server's clock.
    duel: Option<(String, f64)>,
    worn: Worn,
}

/// What of somebody's looks is worth a line, kept while they are the same.
#[derive(Default)]
struct Worn {
    of: Loadout,
    all: Vec<(Slot, String, Tier)>,
}

impl Worn {
    fn look(&mut self, looks: &Loadout) {
        if self.of == *looks {
            return;
        }
        self.of = looks.clone();
        let items = ig_items::all();
        self.all.clear();
        for (slot, look) in looks.iter() {
            // Those one sees on the card.
            use Slot::*;
            if matches!(slot, Card | CardBorder | CardFx | Emblem | NameColor | NameFont | Title) {
                continue;
            }
            if let Some(item) = items.item(&look.id).filter(|i| i.id != items.slot(slot).bare) {
                self.all.push((slot, item.name.clone(), item.tier));
            }
        }
        self.all.sort_by_key(|(slot, ..)| *slot);
    }
}

impl Player {
    pub fn show(&mut self, name: &str) {
        self.name = name.into();
        self.path = card_of(name);
        (self.sure, self.doing) = (None, None);
    }

    /// The same page for somebody else who looks at it.
    pub fn whose(&self) -> Player {
        let mut new = Player::default();
        new.show(&self.name);
        new
    }

    pub fn opened(&mut self, cx: &mut Cx) {
        cx.desk.refresh(&self.path);
        cx.desk.refresh(FRIENDS);
    }

    /// Their answers to our duels, and what changed among our friends. Others want to hear it, too.
    pub fn heard(&mut self, kind: &str, message: &Value, cx: &mut Cx) {
        let text = |key: &str| message.get(key).and_then(Value::as_str).unwrap_or_default();
        match kind {
            "duel-waiting" => {
                let until = message.get("until").and_then(Value::as_f64).unwrap_or(0.0);
                self.duel = Some((text("name").into(), until));
            }
            "duel-answer" if text("why") != "often" => self.duel = None,
            "friends" | "friend" => cx.desk.refresh(FRIENDS),
            _ => {}
        }
    }

    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, you: &You, report: &mut Report) {
        let kit::Room { w, h, edge } = kit::room(ui);
        backdrop(ui);
        let said = cx.desk.get::<CardSaid>(&self.path);
        if you.signed {
            self.friends = cx.desk.get::<Friends>(FRIENDS).now.or(self.friends.take());
        }
        self.answered(cx);
        let list = self.friends.clone();
        let (tie, theirs) = tie(list.as_deref(), you, &self.name);
        let looks = if tie == Tie::Me { Some(&you.looks) } else { theirs };
        let name = said.now.as_ref().map_or(self.name.as_str(), |s| s.card.name.as_str()).to_owned();
        if kit::top_bar(ui, "Player") {
            cx.ask(Ask::Back);
        }
        let left = edge + 440.0;
        let Some(found) = said.now else {
            col().at(left, 112.0).show(ui, |ui| {
                if said.trouble.as_ref().is_some_and(|t| t.status == 404) {
                    nothing(ui, "No player of that name", |_| ());
                } else if waiting(ui, said.trouble.as_ref()) {
                    cx.desk.refresh(&self.path);
                }
            });
            return;
        };
        stand(ui, cx, &name, looks.unwrap_or(&Loadout::default()), vec2(edge + 190.0, h - 56.0), 500.0);
        let wide = w - left - edge;
        col().at(left, 112.0).size(wide, h - 112.0).show(ui, |ui| {
            let one = ONE.min(wide / card::WIDE);
            block().enter(Transition::fade(160.0)).show(ui, |ui| card(ui, &found.card, one));
            let says = tie.says();
            if !says.is_empty() {
                row().margin_top(20.0).show(ui, |ui| kit::on_picture(says, MID).show(ui));
            }
            let acts = row().margin_top(20.0).gap(14.0).wrap().width(wide);
            acts.show(ui, |ui| self.acts(ui, cx, tie, &name, report));
            if let Some(looks) = looks {
                self.worn.look(looks);
                self.wears(ui, wide);
            }
        });
    }

    fn wears(&self, ui: &mut Ui, wide: f32) {
        if self.worn.all.is_empty() {
            return;
        }
        let id = Id::global("career-wears");
        let el = col().margin_top(30.0).width(wide + 16.0).pads(0.0, 0.0, 16.0, 44.0).expand(1.0);
        scroller(ui, id, el, |ui| {
            grid_fill(280.0).gaps(10.0, 8.0).show(ui, |ui| {
                for (slot, name, tier) in &self.worn.all {
                    let el = row().key(*slot).height(58.0).round(4.0).fill(ROW).clip().gap(12.0);
                    el.show(ui, |ui| {
                        block().size(5.0, 58.0).rigid().fill(lip(*tier)).leaf(ui);
                        col().gap(2.0).expand(1.0).show(ui, |ui| {
                            line(name, CONTROL).color(CREAM).max_lines(1).show(ui);
                            let what = &ig_items::all().slot(*slot).label;
                            line(what, TINY).color(CREAM.fade(0.7)).max_lines(1).show(ui);
                        });
                    });
                }
            });
        });
    }

    fn acts(&mut self, ui: &mut Ui, cx: &mut Cx, tie: Tie, name: &str, report: &mut Report) {
        match tie {
            Tie::Me => {
                if slab("Locker").sym(symbols::LOCKER).show(ui).clicked {
                    cx.ask(Ask::Open(Page::Locker));
                }
                return;
            }
            Tie::Guest => {
                if slab("Sign in").sym(symbols::PERSON).show(ui).clicked {
                    cx.ask(Ask::Open(Page::Account));
                }
            }
            Tie::Unknown => {}
            Tie::Nobody => self.does(ui, cx, "add", slab("Add friend").sym(symbols::PLUS).tone(Tone::Paper), name),
            Tie::AsksUs => {
                self.does(ui, cx, "accept", slab("Accept").sym(symbols::CHECK).tone(Tone::Paper), name);
                self.does(ui, cx, "decline", slab("Decline").sym(symbols::CLOSE), name);
            }
            Tie::Asked => self.does(ui, cx, "cancel", slab("Take back").sym(symbols::CLOSE), name),
            Tie::Blocked => self.does(ui, cx, "unblock", slab("Unblock").sym(symbols::BLOCK), name),
            Tie::Friend(p) => {
                if let Some(room) = &p.join
                    && slab("Join").sym(symbols::PLAY).tone(Tone::Paper).show(ui).clicked
                {
                    cx.ask(Ask::Join(room.clone()));
                }
                if p.online {
                    self.duel(ui, cx, name);
                }
            }
        }
        if matches!(tie, Tie::Nobody | Tie::Friend(_)) && slab("Trade").sym(symbols::TRADES).show(ui).clicked {
            cx.ask(Ask::Trade(name.into()));
        }
        if slab("Report").sym(symbols::FLAG).show(ui).clicked {
            report.about(name);
        }
        if let Tie::Friend(_) = tie {
            self.twice(ui, cx, "remove", slab("Remove").sym(symbols::MINUS), name);
        }
        if matches!(tie, Tie::Nobody | Tie::Friend(_) | Tie::AsksUs | Tie::Asked) {
            self.twice(ui, cx, "block", slab("Block").sym(symbols::BLOCK), name);
        }
    }

    /// Only friends may be asked, and one at a time.
    fn duel(&mut self, ui: &mut Ui, cx: &mut Cx, name: &str) {
        self.duel.take_if(|(_, until)| *until + LATE < cx.clock);
        let here = self.duel.as_ref().is_some_and(|(to, _)| to.eq_ignore_ascii_case(name));
        if let Some((_, until)) = self.duel.as_ref().filter(|_| here) {
            let left = ((until - cx.clock) / 1000.0).ceil().max(0.0) as u32;
            ui.wake_at(ui.now() + 0.2);
            if slab("Cancel").key("duel").count(&left.to_string()).show(ui).clicked {
                cx.ask(Ask::Say(json!({ "type": "duel-cancel" })));
                self.duel = None;
            }
            return;
        }
        let one = slab("Duel").key("duel").sym(symbols::DUEL).off(self.duel.is_some() || !cx.online);
        if one.show(ui).clicked {
            cx.ask(Ask::Say(json!({ "type": "duel-ask", "name": name })));
        }
    }

    fn does(&mut self, ui: &mut Ui, cx: &mut Cx, act: &'static str, one: Slab, name: &str) {
        let busy = self.doing.is_some_and(|(a, _)| a == act);
        if one.key(act).busy(busy).show(ui).clicked && self.doing.is_none() {
            let path = format!("/friends/{act}");
            self.doing = Some((act, cx.desk.send::<Value>(Method::Post, &path, &json!({ "name": name }))));
        }
    }

    /// What is hard to take back is asked once more, on the same spot.
    fn twice(&mut self, ui: &mut Ui, cx: &mut Cx, act: &'static str, one: Slab, name: &str) {
        self.sure.take_if(|(_, until)| *until <= cx.now);
        if let Some((_, until)) = self.sure.filter(|(a, _)| *a == act) {
            ui.wake_at(ui.now() + until - cx.now);
            self.does(ui, cx, act, slab("Sure?").tone(Tone::Red), name);
        } else if one.key(act).show(ui).clicked {
            self.sure = Some((act, cx.now + SURE));
            ui.again();
        }
    }

    fn answered(&mut self, cx: &mut Cx) {
        let Some((_, ticket)) = self.doing else { return };
        let Some(said) = cx.desk.answer::<Value>(ticket) else { return };
        (self.doing, self.sure) = (None, None);
        if let Err(why) = said {
            cx.sound("uiError");
            cx.ask(Ask::Tell(why_not(&why).into()));
        }
        // The other lists of them, too.
        cx.desk.refresh("/friends");
    }
}

/// How rare something is, as the colour of its edge.
fn lip(tier: Tier) -> Color {
    #[derive(Default, Deserialize)]
    struct Shop {
        lips: HashMap<Tier, Option<String>>,
    }
    static ALL: OnceLock<Shop> = OnceLock::new();
    let all = ALL.get_or_init(|| ig_items::all().part("shop").unwrap_or_default());
    all.lips.get(&tier).and_then(Option::as_deref).map_or(CREAM.alpha(0.35), color)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_they_are_to_us_and_what_they_wear() {
        let one = |name: &str| Person { name: name.into(), ..Person::default() };
        let pal = Person { online: true, in_match: true, ..one("Pal") };
        let list = Friends {
            friends: vec![pal],
            incoming: vec![one("in")],
            outgoing: vec![one("out")],
            blocked: vec![one("no")],
        };
        let you = You { name: "me".into(), signed: true, ..You::default() };
        let what = |name| tie(Some(&list), &you, name);
        assert!(matches!(what("pal"), (Tie::Friend(p), Some(_)) if p.in_match), "names are the same in any case");
        let all = ["me", "in", "out", "no", "else"].map(|n| what(n).0);
        assert_eq!(all, [Tie::Me, Tie::AsksUs, Tie::Asked, Tie::Blocked, Tie::Nobody]);
        assert_eq!(tie(None, &you, "pal").0, Tie::Unknown);
        assert_eq!(tie(Some(&list), &You { name: "me".into(), ..You::default() }, "me").0, Tie::Guest);
    }
}
