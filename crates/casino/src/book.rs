//! What is printed and painted beforehand: the rules' tables (`casino` in content.json) and the
//! pictures with their boxes and programs (`book.json`, both written by `tools/export/casino.ts`).

use std::collections::HashMap;
use std::sync::OnceLock;

use aim_ui::prelude::{Rect, rect};
use serde::Deserialize;

use crate::wire::{Choice, Film, Game, Risk};

// --- the tables

#[derive(Debug, Deserialize)]
struct Bets {
    popcorn: Vec<i64>,
    double: Vec<i64>,
    overcharge: Vec<i64>,
    poker: Vec<i64>,
    blackjack: Vec<i64>,
    /// By how many there are.
    mines: Vec<Vec<i64>>,
    drop: HashMap<Risk, HashMap<u32, Vec<i64>>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pace {
    pub bets: f64,
    pub bets_at_once: f64,
    pub moves: f64,
    pub moves_at_once: f64,
}

#[derive(Debug, Deserialize)]
pub struct Wild {
    pub is: char,
    pub times: i64,
}

#[derive(Debug, Deserialize)]
pub struct ShowRules {
    pub is: char,
    /// By how many film reels are in sight.
    pub rolls: HashMap<usize, u32>,
    pub more: u32,
    pub most: u32,
    pub pays: i64,
    pub films: HashMap<Film, Vec<String>>,
}

/// A machine with reels, as `slots.ts` has it.
#[derive(Debug, Deserialize)]
pub struct Machine {
    pub reels: Vec<String>,
    /// The row on each reel, 0 at the top.
    pub lines: Vec<Vec<usize>>,
    /// By letter, in hundredths of the bet, from two of a kind on.
    pub pays: HashMap<char, Vec<i64>>,
    pub wild: Option<Wild>,
    pub show: Option<ShowRules>,
}

#[derive(Debug, Deserialize)]
pub struct HandRow {
    pub id: String,
    pub pays: i64,
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct Seat {
    pub game: Game,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tables {
    bets: Bets,
    pub pace: Pace,
    machines: HashMap<Game, Machine>,
    /// The Late Show's letters and the names of their pictures.
    pub pictures: HashMap<char, String>,
    pub times_most: i64,
    /// The best first.
    pub hands: Vec<HandRow>,
    pub ends: HashMap<String, i64>,
    pub tiles: usize,
    /// By how many mines, then by how many spots are open.
    mine_pays: Vec<Vec<i64>>,
    pockets: HashMap<Risk, HashMap<u32, Vec<i64>>>,
    /// Seat number 7 is the eighth.
    pub seats: Vec<Seat>,
    #[cfg(test)]
    pub layout: serde_json::Value,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PotRules {
    one_in: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct House {
    /// Coins, from one round.
    most_won: i64,
    pots: HashMap<Game, PotRules>,
}

fn house() -> &'static House {
    static HOUSE: OnceLock<House> = OnceLock::new();
    #[derive(Deserialize)]
    struct Economy {
        #[serde(rename = "CASINO")]
        casino: House,
    }
    // It is part of the program, and a test reads it.
    HOUSE.get_or_init(|| ig_items::all().part::<Economy>("economy").expect("the house's numbers").casino)
}

pub fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    // The same.
    TABLES.get_or_init(|| ig_items::all().part("casino").expect("the machines' numbers"))
}

impl Tables {
    /// The bets there are for this choice, the smallest first.
    pub fn bets(&self, game: Game, how: Choice) -> &[i64] {
        let b = &self.bets;
        match game {
            Game::Popcorn => &b.popcorn,
            Game::Double => &b.double,
            Game::Overcharge => &b.overcharge,
            Game::Poker => &b.poker,
            Game::Blackjack => &b.blackjack,
            Game::Mines => how.mines.and_then(|n| b.mines.get(n as usize)).map_or(&[], |v| v),
            Game::Drop => {
                let rows = how.risk.zip(how.rows).and_then(|(risk, rows)| b.drop.get(&risk)?.get(&rows));
                rows.map_or(&[], |v| v)
            }
        }
    }

    /// The reels of a game that has some.
    pub fn machine(&self, game: Game) -> Option<&Machine> {
        self.machines.get(&game)
    }

    pub fn mine_pays(&self, mines: u32, open: usize) -> i64 {
        self.mine_pays.get(mines as usize).and_then(|m| m.get(open)).copied().unwrap_or(0)
    }

    pub fn pockets(&self, risk: Risk, rows: u32) -> &[i64] {
        self.pockets.get(&risk).and_then(|r| r.get(&rows)).map_or(&[], |v| v)
    }

    pub fn most_won(&self) -> i64 {
        house().most_won
    }

    /// One bet coin in so many takes the pot.
    pub fn pot_one_in(&self, game: Game) -> i64 {
        house().pots.get(&game).map_or(i64::MAX, |p| p.one_in)
    }
}

// --- the pictures

/// A picture as it is drawn: its box lies around the point it is put at.
#[derive(Debug)]
pub struct Pic {
    pub whole: Rect,
    /// Its files, by their keys. Two when it was too wide for one.
    pub parts: Vec<(String, Rect)>,
    /// The same in one colour.
    pub shades: Vec<(u32, String)>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Program {
    pub title: String,
    pub by: String,
    pub rows: Vec<(String, String)>,
    pub pics: Vec<String>,
    pub wide: bool,
    pub text: Vec<String>,
    pub facts: Vec<(String, String)>,
    pub check: String,
    /// The picture, its name, and what five, four and three of it pay.
    pub pays: Vec<(String, String, [f64; 3])>,
    pub lines: Vec<Vec<usize>>,
    pub rule: String,
    pub more: Vec<More>,
}

#[derive(Debug, Deserialize)]
pub struct More {
    pub pic: String,
    pub name: String,
    pub text: String,
}

#[derive(Debug, Deserialize)]
struct Printed {
    boxes: HashMap<String, [f32; 4]>,
    cut: Vec<String>,
    /// By game and bet.
    words: HashMap<Game, HashMap<i64, Program>>,
}

pub struct Book {
    pics: HashMap<String, Pic>,
    words: HashMap<Game, HashMap<i64, Program>>,
}

pub fn book() -> &'static Book {
    static BOOK: OnceLock<Book> = OnceLock::new();
    BOOK.get_or_init(|| {
        let text = include_str!("../../../assets/pictures/casino/book.json");
        // The same.
        Book::bind(serde_json::from_str(text).expect("book.json is what the exporter writes"))
    })
}

impl Book {
    fn bind(printed: Printed) -> Book {
        let Printed { boxes, cut, words } = printed;
        let key = |name: &str| format!("casino/{name}");
        let place = |b: &[f32; 4]| rect(b[0], b[1], b[2], b[3]);
        let mut pics: HashMap<String, Pic> = HashMap::new();
        for (name, b) in boxes.iter().filter(|(n, _)| !n.starts_with("shade-")) {
            let halves = [format!("{name}-0"), format!("{name}-1")];
            let parts = if cut.contains(name) {
                halves.iter().filter_map(|half| Some((key(half), place(boxes.get(half)?)))).collect()
            } else {
                vec![(key(name), place(b))]
            };
            pics.insert(name.clone(), Pic { whole: place(b), parts, shades: Vec::new() });
        }
        for name in boxes.keys() {
            // As "shade-0c0620-cart".
            let found = name.strip_prefix("shade-").and_then(|rest| rest.split_once('-'));
            let Some((color, of)) = found else { continue };
            if let (Ok(color), Some(pic)) = (u32::from_str_radix(color, 16), pics.get_mut(of)) {
                pic.shades.push((color, key(name)));
            }
        }
        Book { pics, words }
    }

    pub fn pic(&self, name: &str) -> Option<&Pic> {
        let pic = self.pics.get(name);
        debug_assert!(pic.is_some(), "there is no picture {name}");
        pic
    }

    /// The program of a game for somebody who bets so much.
    pub fn program(&self, game: Game, bet: i64) -> Option<&Program> {
        self.words.get(&game)?.get(&bet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_printed_can_be_read() {
        let (t, b) = (tables(), book());
        assert_eq!(t.bets(Game::Popcorn, Choice::default()), [5, 10, 25, 50]);
        assert_eq!(t.seats.len(), 18);
        assert!(t.pot_one_in(Game::Double) > 1000 && t.most_won() > 0);
        for game in Game::ALL {
            let program = b.program(game, 25).unwrap();
            assert!(!program.title.is_empty());
            assert!(!program.facts.is_empty());
            let pays = program.pays.iter().map(|p| &p.0);
            for pic in program.pics.iter().chain(program.more.iter().map(|m| &m.pic)).chain(pays) {
                assert!(b.pics.contains_key(pic), "{pic}");
            }
        }
    }

    #[test]
    fn every_picture_has_its_file() {
        let folder = ig_shell::files::assets().join("pictures");
        for (name, pic) in &book().pics {
            assert!(!pic.parts.is_empty(), "{name}");
            for key in pic.parts.iter().map(|p| &p.0).chain(pic.shades.iter().map(|s| &s.1)) {
                assert!(folder.join(format!("{key}.webp")).is_file(), "{key}");
            }
        }
        assert_eq!(book().pic("cart").unwrap().parts.len(), 2);
        assert_eq!(book().pic("cart").unwrap().shades[0].0, 0x0C0620);
    }
}
