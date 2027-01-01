//! Whole rounds, pressed by somebody and answered by what the server's own rules dealt.

use serde_json::{Value, json};

use crate::Casino;
use crate::hall::Cabinet;
use crate::lab::{House, Lab, Line, rounds, said};
use crate::wire::{Choice, Film, Game, Round};
use ig_desk::Desk;

const WIDE: (u32, u32) = (1440, 810);
/// The machine's window is stepped like this, whatever it is drawn at.
const FRAME: f64 = 1.0 / 60.0;

/// The round that was answered last is kept, to be held against what is to be seen.
struct Kept {
    house: House,
    last: Option<Round>,
}

impl Line for Kept {
    fn say(&mut self, message: &Value, now: f64) {
        self.house.say(message, now);
    }

    fn heard(&mut self, now: f64) -> Vec<Value> {
        let all = self.house.heard(now);
        for m in &all {
            let m = if m["type"] == "casino" { &m["round"] } else { m };
            if m["type"] == "casino-round" {
                self.last = serde_json::from_value(m.clone()).ok();
            }
        }
        all
    }
}

fn desk() -> Desk {
    let promise = json!({ "yours": "00", "hash": "11", "next": 1 });
    Desk::pretend(said(json!({ "/api/casino/fair": promise })))
}

fn sat(game: Game) -> Lab<Kept> {
    let line = Kept { house: House::new(game), last: None };
    let mut lab = Lab::new(Casino::pretend(game), line, WIDE, desk());
    lab.open();
    lab.answer();
    settle(&mut lab, 3.0);
    lab
}

pub fn cabinet<L>(lab: &Lab<L>) -> &dyn Cabinet {
    lab.casino.at.as_ref().expect("a machine").cabinet.as_ref()
}

/// Until it is somebody's turn again. `most`: seconds on the machine's clock.
pub fn settle<L: Line>(lab: &mut Lab<L>, most: f64) {
    let end = lab.now + most;
    lab.tick(FRAME);
    while lab.casino.hall.table.waits() > 0 || !lab.casino.ready() || !cabinet(lab).rests() {
        assert!(lab.now < end, "it never ends");
        lab.tick(FRAME);
    }
    // The purse is not shown anew with every frame.
    for _ in 0..4 {
        lab.tick(FRAME);
    }
    lab.draw();
}

/// Presses what makes this move, as somebody would.
pub fn press<L: Line>(lab: &mut Lab<L>, game: Game, what: &str) {
    let (name, more) = what.split_once(':').unwrap_or((what, ""));
    match name {
        "open" => {
            let i: usize = more.parse().unwrap();
            lab.click(409.0 + (i % 5) as f32 * 98.0 - 98.0, 257.0 + (i / 5) as f32 * 82.0);
        }
        "draw" => {
            for c in more.chars() {
                lab.key(&(c.to_digit(10).unwrap() + 1).to_string());
            }
            lab.go();
        }
        "film" if more == Film::Western.name() => lab.click(494.0, 400.0),
        "film" => lab.click(946.0, 400.0),
        "stand" => lab.click(1130.0, 750.0),
        "double" => lab.click(767.0, 765.0),
        "split" => lab.click(831.0, 765.0),
        "hit" | "take" => lab.go(),
        _ => panic!("{game:?} has no {what}"),
    }
}

/// What is to be seen now is what the server said last, and so is the purse.
fn held_against(lab: &Lab<Kept>, name: &Value) {
    println!("{name}");
    let round = lab.line.last.as_ref().expect("a round");
    cabinet(lab).shows(round);
    assert_eq!(lab.casino.hall.purse(), Some(round.purse.coins), "the purse");
}

fn choose(lab: &mut Lab<Kept>, one: &Value) {
    let game = lab.casino.game().unwrap();
    let how: Choice = serde_json::from_value(one.clone()).unwrap();
    let hall = &mut lab.casino.hall;
    hall.keep_bet(game, one["bet"].as_i64().unwrap());
    hall.last.risk = how.risk.unwrap_or(hall.last.risk);
    hall.last.rows = how.rows.unwrap_or(hall.last.rows);
    hall.last.mines = how.mines.unwrap_or(hall.last.mines);
    lab.tick(FRAME);
}

/// Plays a recorded round to its end. `lost`: after so many answers the line is lost and comes back.
fn play(lab: &mut Lab<Kept>, one: &Value, lost: Option<usize>) {
    let game = lab.casino.game().unwrap();
    choose(lab, one);
    lab.line.house.next.push_back(one["name"].as_str().unwrap().to_owned());
    for (i, answer) in one["answers"].as_array().unwrap().iter().enumerate() {
        let said = lab.line.house.asked.len();
        match answer["move"].as_str() {
            None => lab.go(),
            Some(what) => press(lab, game, what),
        }
        // What was pressed goes out with the next step.
        lab.tick(FRAME);
        let asked = &lab.line.house.asked[said..];
        assert_eq!(asked.len(), 1, "one press, one message: {asked:?}");
        match answer["move"].as_str() {
            None => assert_eq!((&asked[0]["bet"], &asked[0]["game"]), (&one["bet"], &one["game"])),
            Some(what) => assert_eq!(asked[0]["move"], what),
        }
        if lost == Some(i) {
            lab.casino.sit(None);
            lab.casino.sit(Some(game));
        }
        settle(lab, 120.0);
        held_against(lab, &one["name"]);
    }
}

fn every(game: Game, calm: bool) {
    let mut lab = sat(game);
    lab.calm = calm;
    for one in rounds().iter().filter(|r| r["game"] == game.name()) {
        play(&mut lab, one, None);
    }
}

#[test]
fn what_reels_show_is_what_was_dealt() {
    every(Game::Popcorn, false);
    every(Game::Overcharge, false);
}

#[test]
fn a_film_ends_with_what_was_dealt() {
    every(Game::Double, false);
}

#[test]
fn what_lies_on_the_tables_is_what_was_dealt() {
    for game in [Game::Blackjack, Game::Poker, Game::Mines, Game::Drop] {
        every(game, false);
    }
}

#[test]
fn without_motion_it_says_the_same() {
    for game in Game::ALL {
        every(game, true);
    }
}

/// In the middle of a round the line goes and comes back: the same round lies there, and ends as it would
/// have.
#[test]
fn a_lost_line_comes_back_to_the_open_round() {
    for one in rounds() {
        let game: Game = serde_json::from_value(one["game"].clone()).unwrap();
        for i in 0..one["answers"].as_array().unwrap().len() - 1 {
            play(&mut sat(game), &one, Some(i));
        }
    }
}

/// Somebody who hits the button and everything else ten times before the answer is there.
#[test]
fn nobody_bets_twice() {
    struct Silent(Vec<Value>, Option<Value>);
    impl Line for Silent {
        fn say(&mut self, message: &Value, _now: f64) {
            self.0.push(message.clone());
        }
        fn heard(&mut self, _now: f64) -> Vec<Value> {
            self.1.take().into_iter().collect()
        }
    }
    for game in Game::ALL {
        let mut house = House::new(game);
        let mut lab = Lab::new(Casino::pretend(game), Silent(Vec::new(), Some(house.state())), WIDE, desk());
        lab.open();
        settle(&mut lab, 3.0);
        lab.line.0.clear();
        for _ in 0..5 {
            lab.click(1087.0, 750.0);
            lab.go();
            lab.key("Enter");
            lab.tick(FRAME);
        }
        let bets = &lab.line.0;
        // Only Drop takes the next one while one falls: each is a bet of its own, with its own number.
        let most = if game == Game::Drop { 12 } else { 1 };
        assert!((1..=most).contains(&bets.len()), "{game:?}: {bets:?}");
        let mut numbers: Vec<_> = bets.iter().map(|b| b["n"].as_i64().unwrap()).collect();
        numbers.dedup();
        assert_eq!(numbers.len(), bets.len());
    }
}

#[test]
fn a_refusal_says_why_and_takes_nothing() {
    for game in Game::ALL {
        let mut lab = sat(game);
        let coins = lab.casino.hall.purse();
        for (why, words) in [
            ("limit", "2,000 left today"),
            ("coins", "Not enough coins"),
            ("error", "That didn’t work. Nothing was taken"),
            ("open", ""),
        ] {
            lab.line.house.no = Some(why.to_owned());
            lab.go();
            lab.tick(FRAME);
            assert_eq!(lab.told.join(" "), words, "{game:?}");
            lab.told.clear();
            settle(&mut lab, 3.0);
            assert_eq!(lab.casino.hall.purse(), coins);
        }
        // And the next one is played.
        let before = lab.line.house.asked.len();
        lab.go();
        lab.tick(FRAME);
        assert!(lab.line.house.asked.len() > before && lab.line.last.is_some(), "{game:?}");
    }
}

/// Nobody is asked to press what the server would refuse.
#[test]
fn who_has_too_little_cannot_press() {
    for (coins, left, words) in [(3, 2000, "Not enough coins"), (900, 4, "4 left today"), (900, 0, "Enough for today")]
    {
        let mut lab = sat(Game::Popcorn);
        (lab.line.house.coins, lab.line.house.left) = (coins, left);
        let state = lab.line.house.state();
        lab.hear(&state);
        settle(&mut lab, 1.0);
        assert_eq!(lab.casino.hall.why(5).as_deref(), Some(words));
        let before = lab.line.house.asked.len();
        lab.go();
        lab.click(1087.0, 750.0);
        lab.tick(FRAME);
        assert_eq!(lab.line.house.asked.len(), before);
    }
}
