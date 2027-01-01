//! Somebody who presses, and a street that answers: what is said to the server, how often, and for which offer.

#[path = "../examples/show/lab.rs"]
mod lab;
#[path = "../examples/show/street.rs"]
#[allow(dead_code)]
mod street;

use aim_ui::input::{Event, KeyPress, MouseButton, NamedKey};
use aim_ui::prelude::*;
use ig_shell::Page;
use lab::Lab;
use serde_json::{Value, json};
use street::Street;

fn lab(size: (u32, u32)) -> Lab {
    let mut lab = Lab::new(Street::new(), size);
    lab.step(0.02);
    lab
}

impl Lab {
    /// What was said of this kind, and forgotten.
    fn said(&mut self, kind: &str) -> Vec<Value> {
        let (said, rest) = std::mem::take(&mut self.street.asked).into_iter().partition(|m| m["type"] == kind);
        self.street.asked = rest;
        said
    }

    fn reads(&mut self, words: &str) -> bool {
        self.words().iter().any(|w| w.eq_ignore_ascii_case(words))
    }

    fn press_down(&mut self, words: &str) {
        let at = self.place(words, 0).unwrap_or_else(|| panic!("no {words} in {:?}", self.ui.written()));
        self.down(at.x, at.y);
        self.answer();
    }
}

fn traded(what: &str) -> Lab {
    let mut lab = lab((1440, 810));
    lab.street.start(what);
    lab.run(4.0);
    lab.street.asked.clear();
    lab
}

#[test]
fn ready_is_said_once_and_for_the_offer_that_is_shown() {
    let mut lab = traded("good");
    assert!(lab.click_words("Ready"));
    lab.click_words("Ready");
    lab.key("r");
    let said = lab.said("hub-ready");
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(said[0]["no"], 1);
    assert_eq!(said[0]["on"], true);

    // They change something: a new number, and for a moment nobody can be ready.
    lab.street.does("out");
    lab.run(0.2);
    lab.key("r");
    assert!(lab.said("hub-ready").is_empty(), "before one has seen it");
    lab.run(4.0);
    lab.key("r");
    assert_eq!(lab.said("hub-ready")[0]["no"], 2);
}

#[test]
fn each_tab_has_the_things_of_its_owner() {
    let mut lab = traded("good");
    assert!(lab.reads("Biohazard") && !lab.reads("Katana"));
    assert!(lab.click_words("Juniper"));
    lab.run(0.5);
    assert!(lab.reads("Katana") && !lab.reads("Biohazard"), "{:?}", lab.words());
    // One of theirs is only wished for.
    assert!(lab.click_words("Katana"));
    lab.run(0.5);
    let (wished, offered) = (lab.said("hub-wish"), lab.said("hub-offer"));
    assert!(wished.len() == 1 && offered.is_empty(), "{wished:?} {offered:?}");
    assert!(lab.click_words("Yours"));
    lab.run(0.5);
    assert!(lab.reads("Biohazard") && !lab.reads("Katana"), "{:?}", lab.words());
}

#[test]
fn a_trade_is_held_to_its_end_and_said_once() {
    let mut lab = traded("good");
    lab.street.does("both");
    lab.run(3.0);
    lab.street.asked.clear();

    lab.press_down("Hold to trade");
    lab.run(0.3);
    lab.up();
    lab.run(1.0);
    assert!(lab.said("hub-confirm").is_empty(), "let go too early");

    lab.press_down("Hold to trade");
    lab.run(3.0);
    lab.up();
    lab.run(0.5);
    let said = lab.said("hub-confirm");
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(said[0]["no"], 1);
}

#[test]
fn what_changes_under_the_finger_is_not_agreed_to() {
    let mut lab = traded("good");
    lab.street.does("both");
    lab.run(3.0);
    lab.street.asked.clear();
    lab.press_down("Hold to trade");
    lab.run(0.25);
    lab.street.does("fell");
    lab.run(3.0);
    lab.up();
    lab.run(0.5);
    assert!(lab.said("hub-confirm").is_empty());
    assert!(!lab.reads("Hold to trade"), "back at the offer");
}

#[test]
fn on_a_lost_line_nothing_is_agreed_to() {
    let mut lab = traded("good");
    lab.street.does("both");
    lab.run(3.0);
    lab.street.asked.clear();
    lab.press_down("Hold to trade");
    lab.run(0.25);
    lab.plaza.lost();
    lab.run(3.0);
    lab.up();
    assert!(!lab.reads("Hold to trade"), "{:?}", lab.words());
    assert!(!lab.plaza.points() && !lab.plaza.inside().talk.people.is_empty(), "the lot is still there");
    assert!(lab.said("hub-confirm").is_empty());
}

#[test]
fn a_battle_is_held_and_said_once() {
    let mut lab = lab((1440, 810));
    lab.street.battle("battle", 0.0);
    lab.run(6.0);
    lab.street.asked.clear();
    lab.press_down("Hold to battle");
    lab.run(3.0);
    lab.up();
    lab.run(0.5);
    let said = lab.said("hub-battle-agree");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0]["no"].is_i64(), "{said:?}");
}

#[test]
fn a_thing_on_a_car_is_bought_in_two_presses() {
    let mut lab = lab((1440, 810));
    lab.booth(false);
    lab.run(1.0);
    assert!(lab.click_words("Midas"));
    lab.run(0.5);
    assert!(!lab.reads("Buy for 940?"));
    assert!(lab.click_words("Buy"), "{:?}", lab.words());
    lab.step(0.02);
    assert!(lab.reads("Buy for 940?"), "{:?}", lab.words());
    // It goes back by itself when nobody says yes.
    lab.run(6.0);
    assert!(!lab.reads("Buy for 940?"));
}

#[test]
fn a_price_is_typed_into_its_field() {
    let mut lab = lab((1440, 810));
    lab.booth(true);
    lab.run(1.0);
    assert!(lab.click_words("Kabuto") && lab.reads("Take back"));
    let price = lab.place("Price", 0).unwrap();
    lab.click(price.x, price.y + 43.0);
    // All of the old one is marked: what is typed takes its place.
    for n in ["3", "5", "0", "0"] {
        lab.write(n);
    }
    lab.step(0.02);
    assert!(lab.reads("New price") && !lab.reads("Take back"), "{:?}", lab.words());
    assert!(lab.reads("+3,150"), "{:?}", lab.words());
}

#[test]
fn somebody_near_is_asked_once() {
    let mut lab = lab((1440, 810));
    lab.near(true);
    lab.step(0.02);
    lab.key("e");
    lab.key("e");
    // The server's answer is there.
    lab.run(0.1);
    lab.key("e");
    let said = lab.said("hub-ask");
    assert_eq!(said.len(), 1, "{said:?}");
    // A trade is asked for without its name.
    assert_eq!(said[0], json!({ "type": "hub-ask", "to": "them" }));
}

/// The last page, and a second later.
fn last_page() -> Lab {
    let mut lab = traded("good");
    lab.street.does("both");
    lab.run(3.0);
    lab.street.asked.clear();
    lab
}

#[test]
fn a_key_has_to_be_held_as_long_as_the_mouse() {
    for name in ["Enter", "Space"] {
        let mut lab = last_page();
        lab.ui.focus(Id::global(("confirm", 1i64, 1i64)));
        lab.step(0.02);
        lab.key(name);
        lab.run(3.0);
        assert!(lab.said("hub-confirm").is_empty(), "{name}: tapped");
        // Let go before the next picture, and that one is late.
        lab.key_down(name);
        lab.ui.event(Event::Key(KeyPress { down: false, ..KeyPress::named(NamedKey::Enter) }));
        lab.step(5.0);
        assert!(lab.said("hub-confirm").is_empty(), "{name}: let go in a long frame");
        lab.key_up(name);
        // The same while the key still repeats itself.
        let held = Lab::press(name);
        lab.key_down(name);
        lab.ui.event(Event::Key(KeyPress { repeat: true, ..held.clone() }));
        lab.ui.event(Event::Key(KeyPress { down: false, ..held.clone() }));
        lab.step(5.0);
        assert!(lab.said("hub-confirm").is_empty(), "{name}: let go after a repeat");
        // Let go and pressed again between two pictures: it begins anew.
        lab.key_down(name);
        lab.run(0.7);
        lab.ui.event(Event::Key(KeyPress { down: false, ..held.clone() }));
        lab.ui.event(Event::Key(held.clone()));
        lab.run(0.7);
        assert!(lab.said("hub-confirm").is_empty(), "{name}: twice, and never long enough");
        lab.key_up(name);
        lab.run(1.0);
        lab.key_down(name);
        lab.run(3.0);
        lab.key_up(name);
        assert_eq!(lab.said("hub-confirm").len(), 1, "{name}: held");
    }
}

#[test]
fn let_go_in_a_long_frame_is_let_go() {
    let mut lab = last_page();
    lab.press_down("Hold to trade");
    lab.step(0.02);
    lab.ui.event(Event::PointerUp(MouseButton::Left));
    lab.step(5.0);
    lab.run(1.0);
    assert!(lab.said("hub-confirm").is_empty());
}

#[test]
fn what_is_held_has_to_stay_there() {
    let mut lab = lab((1440, 810));
    lab.street.battle("battle", 0.0);
    lab.run(6.0);
    lab.street.asked.clear();
    let terms = lab.street.sample["battles"]["battle"][0]["said"].clone();
    let mut stopped = terms.clone();
    stopped["stopped"] = json!({ "why": "credits", "whose": "they" });
    lab.ui.focus(Id::global(("agree", 1i64, 1i64)));
    lab.step(0.02);
    lab.key_down("Enter");
    lab.run(0.3);
    lab.hear(&stopped);
    lab.run(0.5);
    assert!(!lab.reads("Hold to battle"));
    lab.hear(&terms);
    lab.run(3.0);
    lab.key_up("Enter");
    assert!(lab.reads("Hold to battle"));
    assert!(lab.said("hub-battle-agree").is_empty());
}

#[test]
fn nothing_is_claimed_of_a_trade_whose_end_was_not_heard() {
    for sure in [false, true] {
        let mut lab = last_page();
        if sure {
            lab.press_down("Hold to trade");
            lab.run(1.5);
            lab.up();
            assert_eq!(lab.said("hub-confirm").len(), 1);
        }
        lab.plaza.lost();
        lab.run(0.1);
        let told = lab.told.last().cloned().unwrap_or_default();
        assert_eq!(told.contains("may have gone through"), sure, "{told}");
        assert_eq!(told.contains("Nothing changed hands"), !sure, "{told}");
    }
    // Heard just before it, it is done.
    let mut lab = last_page();
    lab.street.does("done");
    lab.run(0.5);
    lab.plaza.lost();
    lab.run(0.1);
    assert!(lab.told.iter().any(|t| t == "Traded with Juniper"), "{:?}", lab.told);
    assert!(!lab.told.iter().any(|t| t.contains("Connection lost")), "{:?}", lab.told);
}

#[test]
fn a_battle_whose_end_was_not_heard_promises_nothing() {
    for sure in [false, true] {
        let mut lab = lab((1440, 810));
        lab.street.battle("battle", 0.0);
        lab.run(6.0);
        if sure {
            lab.press_down("Hold to battle");
            lab.run(1.5);
            lab.up();
            assert_eq!(lab.said("hub-battle-agree").len(), 1);
        }
        lab.plaza.lost();
        lab.run(0.1);
        let told = lab.told.last().cloned().unwrap_or_default();
        assert_eq!(told.contains("may have begun"), sure, "{told}");
        assert_eq!(told.contains("Nobody paid"), !sure, "{told}");
        // Long after the longest one the Locker is looked through again, once.
        let mut looked = 0;
        for _ in 0..80 {
            lab.desk.forget("/inventory");
            lab.desk.put("/inventory", Value::Null);
            lab.step(1.0);
            looked += i32::from(lab.desk.get::<Value>("/inventory").busy);
        }
        assert_eq!(looked, i32::from(sure));
    }
}

#[test]
fn one_number_is_drawn_with_for_the_same_terms() {
    let lab = {
        let mut lab = lab((1440, 810));
        lab.street.battle("battle", 0.0);
        lab.run(6.0);
        lab
    };
    let mut lab = lab;
    let terms = lab.street.sample["battles"]["battle"][0]["said"].clone();
    let agreed = json!({ "you": true });
    let with = |more: &Value| {
        let mut t = terms.clone();
        more.as_object().unwrap().iter().for_each(|(k, v)| t[k] = v.clone());
        t
    };
    lab.street.asked.clear();
    for _ in 0..2 {
        lab.plaza.inside().battle.agree(1);
        lab.run(0.1);
        lab.hear(&with(&agreed));
        lab.plaza.inside().battle.back();
        lab.run(0.1);
        lab.hear(&terms);
    }
    let said = lab.said("hub-battle-agree");
    assert!(said.len() == 2 && said[0]["mine"] == said[1]["mine"], "{said:?}");
    lab.hear(&with(&json!({ "no": 2 })));
    lab.run(6.0);
    lab.plaza.inside().battle.agree(2);
    lab.run(0.1);
    assert_ne!(lab.said("hub-battle-agree")[0]["mine"], said[0]["mine"], "other terms, another number");
    // We had agreed, so it may have begun.
    lab.plaza.lost();
    lab.run(0.1);
    assert!(lab.told.last().unwrap().contains("The battle may have begun"), "{:?}", lab.told);
}

#[test]
fn the_coins_that_are_read_are_those_that_are_given() {
    let mut lab = traded("good");
    lab.ui.focus(Id::global("coins we give"));
    lab.step(0.02);
    for n in ["9", "0", "0"] {
        lab.write(n);
    }
    lab.step(0.02);
    let typed = |lab: &mut Lab| lab.plaza.inside().talk.half().1;
    assert!(typed(&mut lab) >= 900);
    // The server takes only some of it.
    lab.run(0.5);
    let items = lab.street.you["items"].as_array().unwrap().clone();
    lab.street.change(true, items, 150);
    lab.run(0.2);
    assert_eq!(typed(&mut lab), 150);
    assert!(lab.reads("150") && !lab.reads("900"), "{:?}", lab.words());
}

#[test]
fn a_new_price_is_set_though_the_window_was_closed() {
    let mut lab = lab((1440, 810));
    let mut api = lab.street.api();
    api.extend(["/market/unlist", "/market/list"].map(|p| (p.to_owned(), json!({}))));
    lab.desk = ig_desk::Desk::pretend(api);
    lab.booth(true);
    lab.run(1.0);
    assert!(lab.click_words("Kabuto"));
    let price = lab.place("Price", 0).unwrap();
    lab.click(price.x, price.y + 43.0);
    for n in ["3", "5", "0", "0"] {
        lab.write(n);
    }
    lab.step(0.02);
    assert!(lab.click_words("New price"));
    // Before anything has come back.
    lab.plaza.leave();
    lab.run(0.2);
    assert!(lab.told.iter().any(|t| t == "Kabuto is on sale"), "{:?}", lab.told);
}

#[test]
fn whoever_goes_home_from_a_machine_is_not_sent_back() {
    let sits = json!({ "type": "hub-corner", "seats": [{ "seat": 0, "who": "you" }] });
    let seated = || {
        let mut lab = lab((1440, 810));
        lab.hear(&sits);
        lab.step(0.02);
        assert_eq!(lab.opened.pop(), Some(Page::Machine));
        lab.opened.clear();
        lab
    };
    // Whoever opens another page from there and comes back still sits.
    let mut again = seated();
    again.step(0.02);
    assert_eq!(again.opened, [Page::Machine]);
    let mut left = seated();
    left.plaza.leave();
    left.run(0.1);
    assert!(left.opened.is_empty(), "{:?}", left.opened);
    let mut out = seated();
    out.hear(&json!({ "type": "hub-out", "why": "asleep" }));
    out.run(0.1);
    assert!(out.opened.is_empty(), "{:?}", out.opened);
    // Whoever has only got up stands in the lot, and so does whoever comes back into it.
    let mut up = seated();
    up.hear(&json!({ "type": "hub-corner", "seats": [{ "seat": 0, "who": null }] }));
    assert_eq!(
        {
            up.answer();
            up.opened
        },
        [Page::Plaza]
    );
    let mut back = seated();
    for message in back.street.joined() {
        back.hear(&message);
    }
    back.answer();
    assert_eq!(back.opened, [Page::Plaza]);
}

#[test]
fn a_pointer_that_lies_still_is_nobody() {
    let mut lab = traded("good");
    lab.hover(700.0, 700.0);
    lab.run(1.0);
    lab.street.asked.clear();
    lab.run(70.0);
    assert!(lab.said("hub-awake").is_empty());
    lab.hover(710.0, 700.0);
    lab.step(0.02);
    assert_eq!(lab.said("hub-awake").len(), 1);
}

#[test]
fn with_the_hall_shut_nobody_wins_there() {
    for shut in [true, false] {
        let mut lab = lab((1440, 810));
        lab.plaza.inside().hall = Some(!shut);
        let win = json!({ "seat": 0, "who": "them", "name": "Juniper", "what": "jackpot", "coins": 5000 });
        lab.hear(&json!({ "type": "hub-corner", "wins": [win] }));
        lab.run(0.1);
        assert_eq!((lab.told.is_empty(), lab.plaza.inside().happened.is_empty()), (shut, shut));
    }
}

#[test]
fn whoever_left_before_they_stood_anywhere_is_not_in_the_list() {
    let mut lab = lab((1440, 810));
    let here = |lab: &Lab| lab.plaza.inside().talk.people.contains_key("quick");
    lab.hear(&json!({ "type": "hub-meta", "players": [{ "id": "quick", "seat": 5, "name": "quick" }] }));
    assert!(here(&lab));
    lab.hear(&json!({ "type": "hub-left", "id": "quick" }));
    assert!(!here(&lab));
}

#[test]
fn a_battle_this_version_does_not_know_can_be_left() {
    for (key, value) in [("caseId", json!("moon")), ("rounds", json!(0)), ("rounds", json!(4_000_000))] {
        let mut lab = lab((1440, 810));
        let mut terms = lab.street.sample["battles"]["battle"][0]["said"].clone();
        terms[key] = value;
        lab.hear(&terms);
        lab.run(1.0);
        assert!(lab.reads("This battle needs a newer version of the game"), "{:?}", lab.words());
        lab.street.asked.clear();
        lab.key("Escape");
        assert_eq!(lab.said("hub-battle-close").len(), 1);
        // And one without rounds is over before it begins.
        let mut show = lab.street.sample["battles"]["show"][1]["said"].clone();
        show["rounds"] = json!([]);
        lab.hear(&show);
        lab.run(0.2);
        assert!(!lab.plaza.points());
    }
    let mut lab = lab((1440, 810));
    let named = |id: &str| json!({ "id": id, "name": id });
    let seen = json!({ "id": 9, "a": named("a"), "b": named("b"), "at": { "x": 0, "y": 0, "z": 0 }, "yaw": 0,
        "caseId": "hat", "rounds": 0, "startAt": 0, "drops": [], "won": "a" });
    lab.hear(&json!({ "type": "hub-battles", "battles": [seen] }));
    assert!(lab.plaza.inside().battle.seen.is_empty());
}

#[test]
fn every_size_shows_the_last_page_whole() {
    for size in [(1024, 640), (1440, 810), (1920, 1080), (2560, 1080)] {
        let mut lab = lab(size);
        lab.street.start("many");
        lab.street.does("both");
        lab.run(3.0);
        let (window, one) = (lab.ui.window(), 1.0 / lab.ui.scale());
        for (words, r) in lab.ui.written() {
            let r = r.scale(one);
            let whole = r.x >= -1.0 && r.y >= -1.0 && r.x + r.w <= window.x + 1.0 && r.y + r.h <= window.y + 1.0;
            assert!(whole, "{words} at {size:?}: {r:?} of {window:?}");
        }
    }
}
