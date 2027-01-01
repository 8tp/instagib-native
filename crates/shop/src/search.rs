//! What is for sale and looked for: the words, the kind, the rarity and the order, and the pages of
//! answers that came.

use std::collections::HashSet;
use std::sync::{Arc, OnceLock};

use ig_desk::{Desk, Trouble};
use ig_items::{Slot, Tier};

use crate::known::known;
use crate::thing::Thing;
use crate::tile::Form;
use crate::wall::Laid;
use crate::wire::{Found, Listing};

/// Seconds after the last letter before the server is asked.
const TYPED: f64 = 0.26;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rare {
    #[default]
    Any,
    Tier(Tier),
    /// Something special about the copy, in the server's word.
    Special(&'static str),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    #[default]
    Newest,
    Cheap,
    Dear,
}

pub const KINDS: [(Option<Slot>, &str); 12] = [
    (None, "Everything"),
    (Some(Slot::Hat), "Hats"),
    (Some(Slot::Face), "Faces"),
    (Some(Slot::Back), "Backs"),
    (Some(Slot::Dye), "Colors"),
    (Some(Slot::Finish), "Guns"),
    (Some(Slot::Beam), "Beams"),
    (Some(Slot::Finisher), "Finishers"),
    (Some(Slot::Spawn), "Spawns"),
    (Some(Slot::Emote), "Taunts"),
    (Some(Slot::Intro), "Intros"),
    (Some(Slot::Parting), "Parting Shots"),
];
pub const ORDERS: [(Order, &str); 3] =
    [(Order::Newest, "Newest"), (Order::Cheap, "Lowest price"), (Order::Dear, "Highest price")];

pub fn rarities() -> &'static [(Rare, &'static str)] {
    static ALL: OnceLock<Vec<(Rare, &str)>> = OnceLock::new();
    ALL.get_or_init(|| {
        use Tier::*;
        let tiers = [Common, Uncommon, Rare, Epic, Legendary, Relic].map(|t| (self::Rare::Tier(t), known().word(t)));
        let special = [
            ("unusual", "Anomalous"),
            ("strange", "Tracked"),
            ("killstreak", "Hot Streak"),
            ("professional", "Blazing Streak"),
            ("festive", "Lights"),
        ];
        let special = special.map(|(q, words)| (self::Rare::Special(q), words));
        std::iter::once((self::Rare::Any, "Any rarity")).chain(tiers).chain(special).collect()
    })
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Query {
    pub words: String,
    pub kind: Option<Slot>,
    pub rare: Rare,
    pub order: Order,
}

impl Query {
    /// Something is left out.
    pub fn narrow(&self) -> bool {
        !self.words.is_empty() || self.kind.is_some() || self.rare != Rare::Any
    }

    fn path(&self, page: usize) -> String {
        let order = match self.order {
            Order::Newest => "newest",
            Order::Cheap => "price_asc",
            Order::Dear => "price_desc",
        };
        let mut path = format!("/market?sort={order}&page={page}");
        if let Some(kind) = self.kind {
            path += &format!("&slot={}", kind.name());
        }
        match self.rare {
            Rare::Any => {}
            Rare::Tier(t) => path += &format!("&tier={}", format!("{t:?}").to_lowercase()),
            Rare::Special(q) => path += &format!("&quality={q}"),
        }
        if !self.words.trim().is_empty() {
            path += &format!("&q={}", escaped(self.words.trim()));
        }
        path
    }
}

/// As part of an address.
pub fn escaped(words: &str) -> String {
    let mut out = String::new();
    for b in words.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => out.push(b.into()),
            _ => out += &format!("%{b:02X}"),
        }
    }
    out
}

/// One thing for sale.
pub struct Row {
    pub listing: Listing,
    pub thing: Thing,
}

impl Row {
    pub fn of(listing: &Listing) -> Row {
        Row { thing: Thing::copy(&listing.item), listing: listing.clone() }
    }
}

pub fn laid(rows: &[Row]) -> Laid {
    Laid::four(rows.iter().map(|r| Form::for_slot(r.thing.slot()).high))
}

#[derive(Default)]
pub struct Search {
    /// What is typed, and when it was last touched.
    pub text: String,
    pub touched: Option<f64>,
    pub query: Query,
    /// One address for each page that was asked for, and how many of them are in `rows`.
    paths: Vec<String>,
    taken: usize,
    /// What came. It stays while something else is looked for. None: nothing came yet.
    pub rows: Option<Vec<Row>>,
    pub laid: Laid,
    pub total: u32,
    pub trouble: Option<Trouble>,
    /// Bought or taken back here; the answer that still has them is older.
    gone: HashSet<u64>,
}

impl Search {
    /// Everything anew. What is shown stays until the answer is there.
    pub fn ask(&mut self, desk: &mut Desk) {
        desk.forget("/market?");
        self.paths = vec![self.query.path(0)];
        (self.taken, self.trouble) = (0, None);
    }

    pub fn more(&mut self) {
        if !self.waiting() {
            self.paths.push(self.query.path(self.paths.len()));
        }
    }

    /// A page is on its way.
    pub fn waiting(&self) -> bool {
        self.taken < self.paths.len()
    }

    /// Once a frame while it is shown. True: what was typed is looked for now.
    pub fn step(&mut self, desk: &mut Desk, now: f64) -> bool {
        let typed = self.touched.is_some_and(|t| now - t >= TYPED);
        let other = typed && self.text != self.query.words;
        if typed {
            self.touched = None;
        }
        if other {
            self.query.words = self.text.clone();
        }
        if other || self.paths.is_empty() {
            self.ask(desk);
        }
        while self.taken < self.paths.len() {
            let seen = desk.get::<Found>(&self.paths[self.taken]);
            if let Some(found) = seen.now {
                self.trouble = None;
                self.take(&found);
                continue;
            }
            self.trouble = seen.trouble;
            // What is there stays, and more of it can be asked for again.
            if self.taken > 0 && self.trouble.is_some() {
                desk.forget(&self.paths[self.taken]);
                self.paths.truncate(self.taken);
            }
            break;
        }
        other
    }

    fn take(&mut self, found: &Arc<Found>) {
        let rows = self.rows.get_or_insert_default();
        if self.taken == 0 {
            rows.clear();
        }
        for l in &found.listings {
            // When something was sold meanwhile, the next page begins with what we already have.
            if !self.gone.contains(&l.id) && rows.iter().all(|r| r.listing.id != l.id) {
                rows.push(Row::of(l));
            }
        }
        let before = self.gone.iter().filter(|id| found.listings.iter().any(|l| l.id == **id)).count();
        (self.total, self.taken) = (found.total.saturating_sub(before as u32), self.taken + 1);
        if found.listings.is_empty() {
            self.total = rows.len() as u32;
        }
        self.laid = laid(rows);
    }

    /// There are more than those shown.
    pub fn has_more(&self) -> bool {
        self.rows.as_ref().is_some_and(|r| (r.len() as u32) < self.total)
    }

    /// It is not for sale any more.
    pub fn drop(&mut self, id: u64) {
        self.gone.insert(id);
        if let Some(rows) = &mut self.rows {
            let before = rows.len();
            rows.retain(|r| r.listing.id != id);
            self.total = self.total.saturating_sub((before - rows.len()) as u32);
            self.laid = laid(rows);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[test]
    fn it_asks_as_the_web_game_does() {
        let q = Query {
            words: " top hat & co ".into(),
            kind: Some(Slot::NameColor),
            rare: Rare::Special("unusual"),
            order: Order::Cheap,
        };
        assert_eq!(q.path(2), "/market?sort=price_asc&page=2&slot=nameColor&quality=unusual&q=top%20hat%20%26%20co");
        let q = Query { rare: Rare::Tier(Tier::Relic), ..Query::default() };
        assert_eq!(q.path(0), "/market?sort=newest&page=0&tier=relic");
        assert!(q.narrow() && !Query::default().narrow());
    }

    #[test]
    fn pages_follow_each_other_and_what_is_sold_stays_away() {
        let listing = |id: u64| {
            serde_json::json!({ "id": id, "price": 100, "seller": "pal", "sellerId": "x", "tier": "rare", "suggested": null,
                "item": { "uid": format!("u{id}"), "def": "hat.cap", "mint": 2, "quality": [], "attrs": {},
                    "origin": "admin", "tradable": true, "state": "listed", "createdAt": 1 } })
        };
        let page = |ids: &[u64]| serde_json::json!({ "listings": ids.iter().map(|id| listing(*id)).collect::<Vec<_>>(), "total": 4 });
        let mut desk = Desk::pretend(HashMap::from([
            ("/market?sort=newest&page=0".into(), page(&[4, 3])),
            ("/market?sort=newest&page=1".into(), page(&[3, 2, 1])),
        ]));
        let mut s = Search::default();
        settle(&mut s, &mut desk);
        assert!(s.has_more());
        s.drop(4);
        s.more();
        settle(&mut s, &mut desk);
        let ids: Vec<_> = s.rows.as_ref().unwrap().iter().map(|r| r.listing.id).collect();
        assert_eq!(ids, [3, 2, 1]);
    }

    fn settle(s: &mut Search, desk: &mut Desk) {
        for _ in 0..50 {
            desk.step();
            s.step(desk, 0.0);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
}
