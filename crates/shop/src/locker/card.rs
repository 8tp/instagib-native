//! The player's own card: what the server knows of it, which numbers and badges are on it, and how
//! it would look. `src/profile/use-card-editor.ts`, `src/game/card-stats.ts`.

use std::sync::{Arc, OnceLock};

use ig_desk::{Desk, Method, Ticket};
use ig_items::{Loadout, Slot, Tier, all, count};
use serde::{Deserialize, Serialize};

use crate::face::Face;
use crate::known::known;
use crate::thing::{Kind, Thing};

/// Other pages ask for it, too, each with a type of its own.
pub const CARD: &str = "/card?for=shop";
/// So many of those not earned yet are shown: the nearest.
const NEXT: usize = 6;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub stats: Vec<String>,
    pub pins: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Numbers {
    kills: f64,
    deaths: f64,
    wins: f64,
    games: f64,
    streak: f64,
    headshots: f64,
    accuracy: f64,
    /// None: never played ranked, or not placed yet.
    rating: Option<f64>,
    placing: Option<f64>,
    far: f64,
    metres: f64,
    speed: f64,
    boost_kills: f64,
    feats: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Earned {
    pub id: String,
    pub at: Option<f64>,
    pub have: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
struct Feats {
    list: Vec<Earned>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
struct Shown {
    name: String,
    level: u32,
    title: String,
    verified: bool,
    admin: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Sheet {
    pub prefs: Prefs,
    numbers: Numbers,
    feats: Feats,
    card: Shown,
}

// --- what the catalog says

#[derive(Deserialize)]
struct Stat {
    key: String,
    name: String,
}

#[derive(Deserialize)]
struct Stats {
    stats: Vec<Stat>,
    most: usize,
}

#[derive(Deserialize)]
struct Feat {
    id: String,
    name: String,
    how: String,
    #[serde(default)]
    goal: f64,
    #[serde(default)]
    hidden: bool,
}

#[derive(Deserialize)]
struct AllFeats {
    pins: usize,
    all: Vec<Feat>,
}

fn stats() -> &'static Stats {
    static ALL: OnceLock<Stats> = OnceLock::new();
    // Both are part of the program, and a test reads them.
    ALL.get_or_init(|| all().part("card").expect("content.json has the card"))
}

fn feats() -> &'static AllFeats {
    static ALL: OnceLock<AllFeats> = OnceLock::new();
    ALL.get_or_init(|| all().part("feats").expect("content.json has the achievements"))
}

fn feat(id: &str) -> Option<&'static Feat> {
    feats().all.iter().find(|f| f.id == id)
}

// --- numbers

fn standing(rating: f64) -> &'static str {
    let k = known();
    let tier = k.ranked.iter().find(|t| rating >= t.min).or(k.ranked.last());
    tier.map_or("", |t| &t.name)
}

impl Numbers {
    fn text(&self, key: &str) -> String {
        let int = |n: f64| count(n.max(0.0) as u64);
        let of = |n: f64| format!("{} of {}", n as u32, known().placements);
        match key {
            "kills" => int(self.kills),
            "deaths" => int(self.deaths),
            "wins" => int(self.wins),
            "games" => int(self.games),
            "kd" if self.deaths > 0.0 => format!("{:.2}", self.kills / self.deaths),
            "kd" => int(self.kills),
            "streak" => int(self.streak),
            "headshots" => int(self.headshots),
            // The server keeps 0 until there was a match with enough shots.
            "accuracy" if self.accuracy.round() > 0.0 => format!("{}%", self.accuracy.round()),
            "accuracy" => "–".into(),
            "rating" => match (self.rating, self.placing) {
                (Some(r), _) => int(r),
                (None, Some(n)) if n > 0.0 => of(n),
                _ => "Unranked".into(),
            },
            "far" => int(self.far),
            "boostkills" => int(self.boost_kills),
            "speed" => format!("{:.1} m/s", self.speed),
            "km" => format!("{:.1} km", self.metres / 1000.0),
            "feats" => int(self.feats),
            _ => String::new(),
        }
    }
}

/// What can be on the card, as tiles.
pub fn numbers(sheet: &Sheet) -> Vec<Thing> {
    let one = |s: &Stat| Thing {
        key: format!("stat:{}", s.key),
        own: true,
        on: sheet.prefs.stats.contains(&s.key),
        note: Some(sheet.numbers.text(&s.key)),
        ..Thing::plain(Kind::Stat, &s.key, &s.name, Tier::Common)
    };
    stats().stats.iter().map(one).collect()
}

/// The badges one has, the newest first, and those one is nearest to.
pub fn badges(sheet: &Sheet) -> Vec<Thing> {
    let list = &sheet.feats.list;
    let mut mine: Vec<&Earned> = list.iter().filter(|f| f.at.is_some()).collect();
    mine.sort_by(|a, b| b.at.unwrap_or(0.0).total_cmp(&a.at.unwrap_or(0.0)));
    let near = |f: &Earned| f.have / feat(&f.id).map_or(1.0, |a| if a.goal > 0.0 { a.goal } else { 1.0 });
    let open = |f: &&Earned| f.at.is_none() && feat(&f.id).is_none_or(|a| !a.hidden);
    let mut next: Vec<&Earned> = list.iter().filter(open).collect();
    next.sort_by(|a, b| near(b).total_cmp(&near(a)));
    let one = |f: &Earned| {
        let a = feat(&f.id)?;
        let own = f.at.is_some();
        Some(Thing {
            key: format!("pin:{}", a.id),
            own,
            on: sheet.prefs.pins.contains(&a.id),
            lock: (!own).then(|| a.how.clone()),
            ..Thing::plain(Kind::Pin, &a.id, &a.name, Tier::Common)
        })
    };
    mine.into_iter().chain(next.into_iter().take(NEXT)).filter_map(one).collect()
}

// --- the card itself

/// Takes it off the list, or puts it there, and then the oldest goes.
fn swap(list: &mut Vec<String>, id: &str, most: usize) {
    if let Some(i) = list.iter().position(|x| x == id) {
        list.remove(i);
        return;
    }
    list.push(id.into());
    let over = list.len().saturating_sub(most);
    list.drain(..over);
}

#[derive(Deserialize)]
struct Saved {
    prefs: Prefs,
}

/// The sheet as it is shown: a change counts at once, and is taken back if the server says no.
#[derive(Debug, Default)]
pub struct Book {
    pub sheet: Option<Arc<Sheet>>,
    from: Option<Arc<Sheet>>,
    /// The newest change, and what was there before it.
    sent: Option<(Ticket, Prefs)>,
    /// It was answered, and nobody has looked since.
    new: bool,
}

impl Book {
    /// True: it is another one now.
    pub fn step(&mut self, desk: &mut Desk) -> bool {
        let seen = desk.get::<Sheet>(CARD).now;
        let mut new = std::mem::take(&mut self.new);
        if let Some(now) = seen
            && self.from.as_ref().is_none_or(|from| !Arc::ptr_eq(from, &now))
        {
            (self.from, new) = (Some(now.clone()), true);
            // What was just changed stays until it is answered.
            let mut next = Sheet::clone(&now);
            if let (Some(_), Some(here)) = (&self.sent, &self.sheet) {
                next.prefs = here.prefs.clone();
            }
            self.sheet = Some(Arc::new(next));
        }
        new
    }

    /// Once a frame, whatever page is shown. True: the newest change is saved.
    pub fn saved(&mut self, desk: &mut Desk) -> bool {
        let Some((ticket, _)) = &self.sent else { return false };
        let Some(answer) = desk.answer::<Saved>(*ticket) else { return false };
        let before = self.sent.take().map(|(_, before)| before);
        let (is_saved, prefs) = (answer.is_ok(), answer.ok().map(|s| s.prefs.clone()).or(before));
        if let (Some(sheet), Some(prefs)) = (&self.sheet, prefs) {
            self.sheet = Some(Arc::new(Sheet { prefs, ..Sheet::clone(sheet) }));
            self.new = true;
        }
        is_saved
    }

    /// A number or a badge on the card, or off it.
    pub fn toggle(&mut self, desk: &mut Desk, t: &Thing) {
        let Some(sheet) = &self.sheet else { return };
        let mut prefs = sheet.prefs.clone();
        match t.kind {
            Kind::Stat => swap(&mut prefs.stats, &t.id, stats().most),
            Kind::Pin if t.own => swap(&mut prefs.pins, &t.id, feats().pins),
            _ => return,
        }
        let ticket = desk.send::<Saved>(Method::Post, "/card", &prefs);
        // Of several in a row, the state before the first is the last one the server agreed to.
        let before = self.sent.take().map_or_else(|| sheet.prefs.clone(), |(_, before)| before);
        self.sent = Some((ticket, before));
        self.sheet = Some(Arc::new(Sheet { prefs, ..Sheet::clone(sheet) }));
    }

    /// Our card with this on it.
    pub fn face(&self, name: &str, looks: &Loadout, t: Option<&Thing>) -> Face {
        let none = Sheet::default();
        let sheet = self.sheet.as_deref().unwrap_or(&none);
        let tried = |slot| t.filter(|t| t.slot() == Some(slot)).map_or_else(|| looks.id(slot), |t| &t.id).to_owned();
        let mut pins = sheet.prefs.pins.clone();
        if let Some(t) = t.filter(|t| t.kind == Kind::Pin) {
            pins.retain(|p| *p != t.id);
            pins.push(t.id.clone());
            pins.drain(..pins.len().saturating_sub(feats().pins));
        }
        let title = tried(Slot::Title);
        let look = |key: &str| Some(all().item(&title)?.look.get(key)?.as_str()?.to_owned());
        let title = if look("dynamic").as_deref() == Some("ranked") {
            let now = match (sheet.numbers.rating, sheet.numbers.placing) {
                (Some(r), _) => standing(r).to_owned(),
                (None, Some(n)) if n > 0.0 => format!("Placement {}", sheet.numbers.text("rating")),
                _ => String::new(),
            };
            let worn = looks.id(Slot::Title) == title && !sheet.card.title.is_empty() && !now.is_empty();
            if worn { sheet.card.title.clone() } else { now }
        } else {
            look("text").unwrap_or_default()
        };
        let named = |key: &String| stats().stats.iter().find(|s| s.key == *key);
        Face {
            name: if sheet.card.name.is_empty() { name.into() } else { sheet.card.name.clone() },
            level: sheet.card.level.max(1),
            picture: tried(Slot::Card),
            border: tried(Slot::CardBorder),
            effect: tried(Slot::CardFx),
            emblem: tried(Slot::Emblem),
            color: looks.id(Slot::NameColor).to_owned(),
            font: tried(Slot::NameFont),
            title,
            stats: sheet
                .prefs
                .stats
                .iter()
                .filter_map(named)
                .map(|s| (sheet.numbers.text(&s.key), s.name.clone()))
                .collect(),
            pins,
            verified: sheet.card.verified,
            admin: sheet.card.admin,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use serde_json::json;

    use super::*;

    /// What the town answers for `tester`, shortened.
    fn sheet() -> serde_json::Value {
        json!({ "ok": true, "prefs": { "stats": ["kills", "wins", "streak"], "pins": [] }, "saved": false,
            "numbers": { "kills": 1423, "deaths": 238, "wins": 8, "games": 24, "streak": 8, "headshots": 132,
                "accuracy": 0.48, "rating": null, "placing": 3, "far": 0, "metres": 2513.4, "speed": 9.96,
                "boostKills": 0, "feats": 13 },
            "feats": { "list": [
                { "id": "first_frag", "at": 1798076702444_f64, "have": 1, "share": 0.011 },
                { "id": "frags_100", "at": 1798249502444_f64, "have": 100, "share": 0.011 },
                { "id": "frags_2500", "have": 1423, "share": 0 },
                { "id": "frags_10000", "have": 1423, "share": 0 },
                { "id": "odd_fell", "have": 0, "share": 0 }
            ] },
            "card": { "name": "tester", "level": 88, "title": "" } })
    }

    #[test]
    fn numbers_read_as_on_the_web() {
        let sheet: Sheet = serde_json::from_value(sheet()).unwrap();
        let all = numbers(&sheet);
        let of = |id: &str| all.iter().find(|t| t.id == id).unwrap();
        let text = |id: &str| of(id).note.clone().unwrap();
        assert_eq!(all.len(), 14);
        assert!(of("wins").on && !of("kd").on);
        assert_eq!([text("kills"), text("kd"), text("accuracy")], ["1,423", "5.98", "–"]);
        assert_eq!([text("rating"), text("speed"), text("km")], ["3 of 5", "10.0 m/s", "2.5 km"]);
        assert_eq!(standing(1234.0), "Gold");
    }

    #[test]
    fn badges_come_newest_first_and_then_the_nearest() {
        let sheet: Sheet = serde_json::from_value(sheet()).unwrap();
        let ids: Vec<_> = badges(&sheet).into_iter().map(|t| (t.id, t.own)).collect();
        let want = [("frags_100", true), ("first_frag", true), ("frags_2500", false), ("frags_10000", false)];
        assert_eq!(ids, want.map(|(id, own)| (id.to_owned(), own)), "a hidden one stays hidden");
    }

    #[test]
    fn a_fourth_number_pushes_the_first_out() {
        let saved = json!({ "ok": true, "prefs": { "stats": ["wins", "streak", "kd"], "pins": [] } });
        let mut desk = Desk::pretend(HashMap::from([(CARD.to_owned(), sheet()), ("/card".to_owned(), saved)]));
        let mut book = Book::default();
        wait(&mut desk, |desk| book.step(desk));
        let kd = Thing::plain(Kind::Stat, "kd", "K/D", Tier::Common);
        book.toggle(&mut desk, &kd);
        assert_eq!(book.sheet.as_ref().unwrap().prefs.stats, ["wins", "streak", "kd"]);
        let face = book.face("?", &Loadout::default(), None);
        assert_eq!((face.name.as_str(), face.level, face.stats[2].0.as_str()), ("tester", 88, "5.98"));
        wait(&mut desk, |desk| book.saved(desk));
        assert!(book.sent.is_none() && book.step(&mut desk) && !book.step(&mut desk));
        assert_eq!(book.sheet.as_ref().unwrap().prefs.stats, ["wins", "streak", "kd"]);
    }

    /// The answers of a desk come from another thread.
    fn wait(desk: &mut Desk, mut done: impl FnMut(&mut Desk) -> bool) {
        for _ in 0..500 {
            desk.step();
            if done(desk) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        panic!("no answer");
    }
}
