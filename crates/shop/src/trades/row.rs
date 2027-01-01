//! One offer: who, until when, what comes and what goes.

use aim_ui::prelude::*;
use ig_shell::kit::{self, slab, symbols};

use super::{Act, WIDE, accept};
use crate::bits::Coins;
use crate::known::known;
use crate::thing::Thing;
use crate::tile::{Form, art};
use crate::wire::{self, State, Trade};

/// A thing in an offer: 104 wide, and 62 high without its name.
const BIT: Form = Form { wide: 104.0, art: 62.0, most: (104.0, 62.0), ..Form::STAND };
/// The same for a piece of a card.
const PIECE: Form = Form { most: (100.0, 62.0), ..BIT };
const NAME: TextStyle = TextStyle { line_height: 1.15, ..kit::TEXT };
const NOTE: TextStyle = TextStyle { line_height: 1.15, ..kit::TINY };
const SMALL: TextStyle = TextStyle { line_height: 1.2, ..kit::TEXT };

pub struct Row {
    id: u64,
    mine: bool,
    open: bool,
    /// The other one.
    who: String,
    note: String,
    /// How long it is still good for, or how it ended.
    when: String,
    /// What we get, and what we give.
    sides: [Lot; 2],
}

struct Lot {
    things: Vec<Thing>,
    coins: u64,
}

impl Lot {
    fn of(side: &wire::Side) -> Lot {
        Lot { things: side.items.iter().map(Thing::copy).collect(), coins: side.credits }
    }
}

/// `timeLeft` of `src/screens/words.ts`.
fn time_left(ms: f64) -> String {
    let min = (ms / 60_000.0).floor().max(1.0) as u64;
    match (min / 60, min / 60 / 24) {
        (0, _) => format!("{min} min left"),
        (h, 0) => format!("{h} h left"),
        (_, 1) => "1 day left".into(),
        (_, d) => format!("{d} days left"),
    }
}

impl Row {
    /// `now`: by the server's clock.
    pub fn of(t: &Trade, me: &str, now: f64) -> Row {
        let mine = t.from == me;
        let (gets, gives) = if mine { (&t.get, &t.give) } else { (&t.give, &t.get) };
        let when = match t.state {
            State::Pending => time_left(t.expires_at - now),
            State::Accepted => "Done".into(),
            State::Declined => "Declined".into(),
            State::Cancelled => "Taken back".into(),
            State::Expired => "Ran out".into(),
        };
        Row {
            id: t.id,
            mine,
            open: t.state == State::Pending,
            who: if mine { t.to.clone() } else { t.from.clone() },
            note: t.note.clone(),
            when,
            sides: [Lot::of(gets), Lot::of(gives)],
        }
    }
}

pub fn line_of(ui: &mut Ui, r: &Row, you: &str, coins: u64, busy: bool) -> Option<Act> {
    let mut act = None;
    let face = Color::hex(0x241630).alpha(if r.open { 0.6 } else { 0.36 });
    let el = col().key(("trade", r.id)).width(WIDE).pads(16.0, 14.0, 16.0, 16.0).gap(12.0).rigid();
    el.corners(kit::ROUND).fill(face).show(ui, |ui| {
        let dim = if r.open { 1.0 } else { 0.75 };
        row().opacity(dim).gap(18.0).align(Align::Center).justify(Justify::Between).show(ui, |ui| {
            col().expand(1.0).show(ui, |ui| {
                kit::on_picture(&r.who, TextStyle { line_height: 1.15, ..kit::MID }).show(ui);
                if !r.note.is_empty() {
                    kit::on_picture(&r.note, TextStyle { line_height: 1.3, ..kit::TEXT })
                        .color(kit::CREAM.fade(0.85))
                        .max_lines(0)
                        .show(ui);
                }
            });
            kit::on_picture(&r.when, SMALL).color(kit::CREAM.fade(0.85)).show(ui);
        });
        row().opacity(dim).gap(18.0).align(Align::Stretch).show(ui, |ui| {
            let swap = row().expand(1.0).gap(16.0).align(Align::Start);
            swap.show(ui, |ui| {
                lot(ui, "You get", &r.sides[0], you);
                col().height(Len::Pct(100.0)).justify(Justify::Center).rigid().show(ui, |ui| {
                    icon(symbols::TRADES.0[0], 24.0).color(kit::CREAM).show(ui);
                });
                lot(ui, "You give", &r.sides[1], you);
            });
            if r.open {
                let el = row().gap(12.0).align(Align::End).margin_bottom(7.0).rigid();
                el.show(ui, |ui| act = buttons(ui, r, coins, busy));
            } else {
                // Nothing is under the words of the line above, as in a table.
                line(&r.when, SMALL).color(Color::TRANSPARENT).show(ui);
            }
        });
    });
    act
}

fn buttons(ui: &mut Ui, r: &Row, coins: u64, busy: bool) -> Option<Act> {
    let small = |words| slab(words).small().center().busy(busy);
    if r.mine {
        return small("Take back").show(ui).clicked.then_some(Act::Cancel(r.id));
    }
    let id = Id::global(("trade-yes", r.id));
    let yes = accept(ui, id, r.sides[1].coins > coins, busy);
    let no = small("Decline").show(ui).clicked;
    match (yes, no) {
        (true, _) => Some(Act::Accept(r.id)),
        (_, true) => Some(Act::Decline(r.id)),
        _ => None,
    }
}

fn lot(ui: &mut Ui, label: &str, l: &Lot, you: &str) {
    col().key(label).grow(1.0).min_width(0.0).gap(7.0).show(ui, |ui| {
        kit::on_picture(label, TextStyle { line_height: 1.0, ..kit::TEXT }).color(kit::CREAM.fade(0.85)).show(ui);
        row().wrap().gaps(14.0, 10.0).align(Align::End).show(ui, |ui| {
            for (i, t) in l.things.iter().enumerate() {
                bit(ui, i, t, you);
            }
            if l.coins > 0 {
                Coins::bare(l.coins, kit::MID).show(ui);
            }
            if l.things.is_empty() && l.coins == 0 {
                kit::on_picture("Nothing", TextStyle { line_height: 1.0, ..kit::MID }).show(ui);
            }
        });
    });
}

/// A thing with its name under it, and its rarity under that.
fn bit(ui: &mut Ui, i: usize, t: &Thing, you: &str) {
    col().key(i).width(BIT.wide).gap(5.0).align(Align::Center).rigid().show(ui, |ui| {
        let form = if crate::tile::flat(t.slot()) { PIECE } else { BIT };
        art(ui, block().size(BIT.wide, BIT.art).rigid(), t, &form, you);
        col().max_width(BIT.wide).pads(0.0, 0.0, 0.0, 8.0).show(ui, |ui| {
            kit::on_picture(&t.name, NAME).max_lines(0).center().show(ui);
            // Two of a name can be worth very different things.
            if let Some(note) = &t.note {
                kit::on_picture(note, NOTE).color(kit::YELLOW).max_lines(0).center().show(ui);
            }
            if let Some(lip) = known().lip(t.tier) {
                block().inset(0.0, Len::Auto, 0.0, 0.0).height(4.0).fill(lip).leaf(ui);
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn how_long_an_offer_is_still_good() {
        let min = 60_000.0;
        for (ms, words) in [
            (0.0, "1 min left"),
            (59.9 * min, "59 min left"),
            (60.0 * min, "1 h left"),
            (23.9 * 60.0 * min, "23 h left"),
            (47.9 * 60.0 * min, "1 day left"),
            (48.0 * 60.0 * min, "2 days left"),
        ] {
            assert_eq!(time_left(ms), words);
        }
    }

    #[test]
    fn who_gets_what_depends_on_who_asked() {
        // What the town said to tester, with less in it.
        let t = r#"{ "id": 4, "fromId": "a", "from": "pal", "toId": "b", "to": "tester",
            "give": { "items": [{ "uid": "aYPpYnxut31V", "def": "hat.crown", "mint": 2, "quality": [],
                "attrs": {}, "origin": "admin", "tradable": true, "state": "owned", "createdAt": 1 }], "credits": 250 },
            "get": { "items": [], "credits": 0 }, "note": "For your hat?", "state": "pending",
            "createdAt": 1000, "expiresAt": 7200000, "resolvedAt": 0 }"#;
        let t: Trade = serde_json::from_str(t).unwrap();
        let theirs = Row::of(&t, "tester", 0.0);
        assert_eq!((theirs.who.as_str(), theirs.mine, theirs.when.as_str()), ("pal", false, "2 h left"));
        assert_eq!((theirs.sides[0].coins, theirs.sides[0].things[0].name.as_str()), (250, "Crown"));
        let ours = Row::of(&t, "pal", 0.0);
        assert_eq!((ours.who.as_str(), ours.mine, ours.sides[1].coins), ("tester", true, 250));
        let over = Row::of(&Trade { state: State::Expired, ..t }, "pal", 0.0);
        assert!(!over.open && over.when == "Ran out");
    }
}
