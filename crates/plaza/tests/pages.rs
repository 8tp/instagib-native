//! Somebody who presses, and a street that answers: what is said to the server, how often, and for which offer.

#[path = "../examples/show/lab.rs"]
mod lab;
#[path = "../examples/show/street.rs"]
#[allow(dead_code)]
mod street;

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
