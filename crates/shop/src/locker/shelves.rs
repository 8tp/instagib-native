//! The locker's shelves, from what the server says one has: everything there is, whose it is, what
//! it costs, and for what has to be earned how. `src/screens/live/shelves.ts`.

use std::collections::{HashMap, HashSet};

use aim_ui::prelude::Color;
use ig_items::{Attrs, Instance, Item, Look, Quality, Slot, Tier, all};
use ig_shell::portrait::Person;
use serde::Deserialize;

use crate::known::known;
use crate::locker::card::{Sheet, badges, numbers};
use crate::thing::{Ranks, Thing};
use crate::wire::Inventory;

/// How many copies the server takes in one go.
const MANY: usize = 100;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tab {
    Robot,
    Name,
    Card,
    #[default]
    Hat,
    Face,
    Back,
    Gun,
    Beam,
    Finisher,
    Spawn,
    Taunt,
    Intro,
    Parting,
    Car,
}

impl Tab {
    pub const ALL: [Tab; 14] = [
        Tab::Robot,
        Tab::Name,
        Tab::Card,
        Tab::Hat,
        Tab::Face,
        Tab::Back,
        Tab::Gun,
        Tab::Beam,
        Tab::Finisher,
        Tab::Spawn,
        Tab::Taunt,
        Tab::Intro,
        Tab::Parting,
        Tab::Car,
    ];
}

/// How the things on a shelf look. Stand: on its slab. Tall: a whole robot. Bust: a robot's head in
/// a colour. Sheet: a piece of a card. Flat: words only. Paint: a slab in the colour itself. Dot: a
/// small one without words. Wide: a row for one that grows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Stand,
    Tall,
    Bust,
    Sheet,
    Flat,
    Paint,
    Dot,
    Wide,
}

#[derive(Debug)]
pub struct Shelf {
    /// Shelves with a label are shown one at a time.
    pub label: Option<&'static str>,
    pub shape: Shape,
    pub things: Vec<Thing>,
    /// Keep this order.
    pub as_is: bool,
    /// The case these come from.
    pub case: Option<&'static CaseBox>,
}

impl Shelf {
    fn new(shape: Shape, things: Vec<Thing>) -> Shelf {
        Shelf { label: None, shape, things, as_is: false, case: None }
    }

    fn unsorted(self) -> Shelf {
        Shelf { as_is: true, ..self }
    }
}

/// Every second copy of something, without what is worn, for sale or special.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spares {
    pub uids: Vec<String>,
    pub coins: u64,
    pub tiers: Vec<(Tier, usize)>,
}

#[derive(Debug, Deserialize)]
pub struct CaseBox {
    pub id: String,
    pub name: String,
    pub cost: u32,
    #[serde(default)]
    premium: bool,
    slots: Vec<Slot>,
}

pub fn cases() -> &'static [CaseBox] {
    static ALL: std::sync::OnceLock<Vec<CaseBox>> = std::sync::OnceLock::new();
    // It is part of the program, and a test reads it.
    ALL.get_or_init(|| all().part("cases").expect("content.json has the cases"))
}

/// What the shelves are made of.
pub struct Have<'a> {
    pub inv: &'a Inventory,
    /// Copies not looked at yet.
    pub fresh: &'a HashSet<String>,
    /// None: not known yet.
    pub sheet: Option<&'a Sheet>,
    pub you: &'a Person,
}

// --- things

fn can_turn_in(i: &Instance) -> bool {
    let once = i.is(Quality::Founder) || i.is(Quality::Admin);
    i.state == "owned" && i.origin != "feat" && !on_shelf(&i.def) && !once && i.tier() != Tier::Unobtainable
}

fn on_shelf(id: &str) -> bool {
    crate::shelf::stands(id)
}

/// Nothing on it that another copy hasn't got.
fn is_plain(i: &Instance) -> bool {
    let bare = Attrs { seed: i.attrs.seed, ..Attrs::default() };
    i.state == "owned" && i.quality.is_empty() && i.tier.is_none() && i.attrs == bare
}

fn default_of(slot: Slot) -> &'static str {
    &all().slot(slot).bare
}

/// What the server has on in this place: a copy, or "def:" and an id.
pub fn worn_token(inv: &Inventory, slot: Slot) -> String {
    match inv.equipped.get(slot.name()) {
        Some(token) => token.clone(),
        None => format!("def:{}", inv.looks.id(slot)),
    }
}

/// Without anything in these there is nothing at all.
fn bare(slot: Slot) -> bool {
    matches!(slot, Slot::Hat | Slot::Face | Slot::Back | Slot::Dye | Slot::Trail | Slot::Mark)
}

fn things(slot: Slot, h: &Have) -> Vec<Thing> {
    let inv = h.inv;
    let worn = worn_token(inv, slot);
    // Copies with nothing special about them stand together.
    let mut keys: Vec<&str> = Vec::new();
    let mut copies: HashMap<&str, Vec<&Instance>> = HashMap::new();
    for i in &inv.items {
        if i.slot() != Some(slot) || !matches!(i.state.as_str(), "owned" | "listed") {
            continue;
        }
        let key = if is_plain(i) { &i.def } else { &i.uid };
        let same = copies.entry(key).or_insert_with(|| {
            keys.push(key);
            Vec::new()
        });
        same.push(i);
    }
    let mut out: Vec<Thing> = keys.iter().map(|key| of_copies(key, &mut copies, &worn, slot, h)).collect();

    let mine: HashSet<&str> = inv.items.iter().map(|i| i.def.as_str()).collect();
    for d in all().in_slot(slot) {
        if mine.contains(d.id.as_str()) || (d.free && d.id == default_of(slot) && bare(slot)) {
            continue;
        }
        let token = format!("def:{}", d.id);
        let base = Thing { on: worn == token, ..Thing::item(&d.id) };
        if d.free || inv.entitlements.contains(&d.id) {
            out.push(Thing { own: true, token: Some(token), keep: d.free || slot == Slot::Dye, ..base });
            continue;
        }
        let price = known().price(&d.id);
        let lock = if price.is_none() { known().way(&d.id).map(str::to_owned) } else { None };
        if price.is_some() || lock.is_some() {
            out.push(Thing { price, lock, ..base });
        }
    }
    out
}

fn of_copies(key: &str, copies: &mut HashMap<&str, Vec<&Instance>>, worn: &str, slot: Slot, h: &Have) -> Thing {
    let mut same = copies.remove(key).unwrap_or_default();
    // The worn one first: it is the one that stays.
    same.sort_by(|a, b| {
        let on = (b.uid == worn).cmp(&(a.uid == worn));
        on.then(a.tradable.cmp(&b.tradable)).then(a.created_at.total_cmp(&b.created_at))
    });
    let (first, rest) = (same[0], &same[1..]);
    let on = first.uid == worn;
    let base = Thing { key: key.into(), own: false, token: None, keep: slot == Slot::Dye, ..Thing::copy(first) };
    if first.state == "listed" {
        return Thing { lock: Some("On sale".into()), ..base };
    }
    let least = |ok: &dyn Fn(&Instance) -> bool| {
        let spare = rest.iter().rev().copied().find(|i| ok(i));
        spare.or_else(|| Some(first).filter(|i| !on && ok(i)))
    };
    let spare = least(&can_turn_in);
    Thing {
        own: true,
        on,
        token: Some(first.uid.clone()),
        copies: same.len(),
        many: if same.len() > 1 { format!("x{}", same.len()) } else { String::new() },
        fresh: same.iter().any(|i| h.fresh.contains(&i.uid)),
        sells: least(&|i| i.tradable).map(|i| i.uid.clone()),
        salvage: spare.map(Instance::salvage),
        spare: spare.map(|i| i.uid.clone()),
        ..base
    }
}

/// The case what goes here comes from.
fn case_for(slot: Slot) -> Option<&'static CaseBox> {
    cases().iter().find(|c| !c.premium && c.slots.contains(&slot))
}

/// Every second copy of something: one stays, and never what is worn or special.
fn spares(shelves: &HashMap<Tab, Vec<Shelf>>, inv: &Inventory) -> Option<Spares> {
    let mut out = Spares::default();
    let things = Tab::ALL.iter().filter_map(|t| shelves.get(t)).flatten().flat_map(|s| &s.things);
    for t in things.filter(|t| t.own && t.copies > 1) {
        for i in &inv.items {
            let stays = t.token.as_ref() == Some(&i.uid) || !is_plain(i) || !can_turn_in(i);
            if i.def != t.id || stays || out.uids.len() >= MANY {
                continue;
            }
            out.uids.push(i.uid.clone());
            out.coins += u64::from(i.salvage());
            match out.tiers.iter_mut().find(|(tier, _)| *tier == i.tier()) {
                Some((_, n)) => *n += 1,
                None => out.tiers.push((i.tier(), 1)),
            }
        }
    }
    (!out.uids.is_empty()).then_some(out)
}

// --- what one earns

/// One look with several ranks: the rank one has is the one shown, and the first while there is none.
fn grown(slot: Slot, h: &Have) -> Vec<Thing> {
    let one = |d: &Item| {
        let steps = known().grown.get(&d.id).map_or(&[][..], Vec::as_slice);
        let have = (h.inv.ranks.get(&d.id).copied().unwrap_or(0) as usize).min(steps.len());
        let next = steps.get(have).map(|s| s.how.clone());
        let token = format!("def:{}", d.id);
        let own = have > 0;
        Thing {
            look: Some(Look { id: d.id.clone(), rank: Some(have.max(1) as u8), ..Look::default() }),
            own,
            on: own && worn_token(h.inv, slot) == token,
            token: own.then_some(token),
            lock: next.clone().filter(|_| !own),
            ranks: Some(Ranks { id: d.id.clone(), have, next }),
            ..Thing::item(&d.id)
        }
    };
    all().in_slot(slot).filter(|d| !d.free).map(one).collect()
}

fn robots(h: &Have) -> Vec<Thing> {
    let worn = h.inv.looks.id(Slot::Body);
    let one = |b: &crate::known::Body| {
        let own = b.free || h.inv.entitlements.contains(&b.id);
        Thing {
            own,
            on: b.id == worn,
            keep: true,
            token: own.then(|| format!("def:{}", b.id)),
            lock: (!own).then(|| b.how.clone()),
            ..Thing::item(&b.id)
        }
    };
    known().bodies.iter().map(one).collect()
}

// --- name and card

/// What one has first, then the rest in the order they come.
fn pieces(slot: Slot, h: &Have) -> Vec<Thing> {
    let keep = matches!(slot, Slot::Card | Slot::NameFont | Slot::NameColor);
    let worn = h.inv.looks.id(slot);
    let Some(part) = known().part(slot) else { return Vec::new() };
    let one = |p: &crate::known::Piece| {
        let copy = h.inv.items.iter().find(|i| i.def == p.id && i.state == "owned");
        let free = h.inv.entitlements.contains(&p.id) || p.id == default_of(slot);
        let own = free || copy.is_some();
        if !own && (!p.shown || (p.hall && h.inv.hall_shut)) || (!keep && p.id == default_of(slot)) {
            return None;
        }
        let price = p.price.filter(|_| !own);
        Some(Thing {
            own,
            on: p.id == worn,
            keep,
            token: copy.map(|i| i.uid.clone()).or_else(|| free.then(|| format!("def:{}", p.id))),
            price,
            lock: (!own && price.is_none()).then(|| p.how.clone()),
            ..Thing::item(&p.id)
        })
    };
    let (mine, rest): (Vec<Thing>, Vec<Thing>) = part.all.iter().filter_map(one).partition(|t| t.own);
    mine.into_iter().chain(rest).collect()
}

// --- all of it

/// Everything there is, by tab, and what could be turned in.
pub fn shelves(h: &Have) -> (HashMap<Tab, Vec<Shelf>>, Option<Spares>) {
    let items = |slot| vec![Shelf { case: case_for(slot), ..Shelf::new(Shape::Stand, things(slot, h)) }];
    let growing = |slot, then| {
        let mut all = vec![Shelf::new(Shape::Wide, grown(slot, h))];
        all.extend(items(then));
        all
    };
    let (mut free, dyes): (Vec<Thing>, Vec<Thing>) =
        things(Slot::Dye, h).into_iter().partition(|t| t.id.starts_with("skin."));
    // Without a dye one wears the colour of the name, which is one of the ten.
    let bare = h.inv.looks.id(Slot::Dye) == default_of(Slot::Dye);
    for t in &mut free {
        t.on |= bare && t.color == Some(Color::hex(h.you.color));
    }
    let labelled = |slot, shape| Shelf {
        label: known().part(slot).map(|p| p.label.as_str()),
        ..Shelf::new(shape, pieces(slot, h))
    };
    let mut card = vec![
        labelled(Slot::Card, Shape::Sheet),
        labelled(Slot::CardBorder, Shape::Sheet),
        labelled(Slot::CardFx, Shape::Sheet),
        labelled(Slot::Emblem, Shape::Sheet),
        labelled(Slot::Title, Shape::Flat),
    ];
    if let Some(sheet) = h.sheet {
        card.push(Shelf { label: Some("Badges"), ..Shelf::new(Shape::Sheet, badges(sheet)).unsorted() });
        card.push(Shelf { label: Some("Numbers"), ..Shelf::new(Shape::Flat, numbers(sheet)).unsorted() });
    }
    let all = HashMap::from([
        (
            Tab::Robot,
            vec![
                Shelf::new(Shape::Tall, robots(h)).unsorted(),
                Shelf::new(Shape::Dot, free).unsorted(),
                Shelf::new(Shape::Bust, dyes),
            ],
        ),
        (
            Tab::Name,
            vec![
                Shelf::new(Shape::Flat, pieces(Slot::NameFont, h)).unsorted(),
                Shelf::new(Shape::Paint, pieces(Slot::NameColor, h)).unsorted(),
            ],
        ),
        (Tab::Card, card),
        (Tab::Hat, items(Slot::Hat)),
        (Tab::Face, items(Slot::Face)),
        (Tab::Back, items(Slot::Back)),
        (Tab::Gun, growing(Slot::Mark, Slot::Finish)),
        (Tab::Beam, items(Slot::Beam)),
        (Tab::Finisher, items(Slot::Finisher)),
        (Tab::Spawn, growing(Slot::Trail, Slot::Spawn)),
        (Tab::Taunt, items(Slot::Emote)),
        (Tab::Intro, items(Slot::Intro)),
        (Tab::Parting, items(Slot::Parting)),
        (Tab::Car, items(Slot::Car)),
    ]);
    let spares = spares(&all, h.inv);
    let on = |s: Shelf| Shelf { things: s.things.into_iter().map(|t| t.on(h.you)).collect(), ..s };
    let all = all.into_iter().map(|(tab, all)| (tab, all.into_iter().map(on).collect())).collect();
    (all, spares)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn inventory(items: serde_json::Value, equipped: serde_json::Value) -> Inventory {
        serde_json::from_value(json!({
            "items": items, "equipped": equipped, "looks": {}, "credits": 1000, "freeRolls": 1,
            "entitlements": ["hat.none", "skin.sky", "body.crumb", "card.ember"], "ranks": { "mark.coil": 2 }
        }))
        .unwrap()
    }

    fn copy(uid: &str, def: &str, state: &str, more: serde_json::Value) -> serde_json::Value {
        let mut i = json!({ "uid": uid, "def": def, "mint": 1, "quality": [], "attrs": {}, "origin": "case",
            "tradable": true, "state": state, "createdAt": 1 });
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        i
    }

    fn of<'a>(all: &'a HashMap<Tab, Vec<Shelf>>, tab: Tab, key: &str) -> &'a Thing {
        all[&tab].iter().flat_map(|s| &s.things).find(|t| t.key == key).unwrap()
    }

    #[test]
    fn copies_stand_together_and_the_worn_one_stays() {
        let inv = inventory(
            json!([
                copy("a", "hat.cap", "owned", json!({})),
                copy("b", "hat.cap", "owned", json!({ "createdAt": 2 })),
                copy("c", "hat.cap", "owned", json!({ "createdAt": 3 })),
                copy("s", "hat.cap", "owned", json!({ "quality": ["strange"], "attrs": { "kills": 7 } })),
                copy("l", "hat.tophat", "listed", json!({})),
                copy("f", "hat.crown.paper", "owned", json!({ "origin": "feat", "tradable": false })),
            ]),
            json!({ "hat": "b" }),
        );
        let fresh = HashSet::from(["c".to_owned()]);
        let you = Person::of("tester", &inv.looks);
        let (all, spares) = shelves(&Have { inv: &inv, fresh: &fresh, sheet: None, you: &you });
        let cap = of(&all, Tab::Hat, "hat.cap");
        assert!(cap.on && cap.own && cap.fresh);
        assert_eq!((cap.copies, cap.many.as_str(), cap.token.as_deref()), (3, "x3", Some("b")));
        // The newest goes first, and two can go: one stays.
        assert_eq!((cap.spare.as_deref(), cap.sells.as_deref()), (Some("c"), Some("c")));
        let special = of(&all, Tab::Hat, "s");
        assert_eq!((special.copies, special.note.as_deref()), (1, Some("Tracked 7")));
        let listed = of(&all, Tab::Hat, "l");
        assert!(!listed.own && listed.lock.as_deref() == Some("On sale"));
        let earned = of(&all, Tab::Hat, "hat.crown.paper");
        assert_eq!((earned.salvage, earned.sells.as_deref()), (None, None));
        let spares = spares.unwrap();
        assert_eq!(spares.uids, ["a", "c"]);
        assert_eq!(spares.tiers, [(Tier::Common, 2)]);
        assert_eq!(spares.coins, 2 * u64::from(inv.items[0].salvage()));
    }

    #[test]
    fn what_one_has_not_says_what_it_costs_or_how_to_get_it() {
        let inv = inventory(json!([]), json!({}));
        let you = Person::of("tester", &inv.looks);
        let (all, spares) = shelves(&Have { inv: &inv, fresh: &HashSet::new(), sheet: None, you: &you });
        assert!(spares.is_none());
        assert_eq!(of(&all, Tab::Hat, "hat.tophat").price, Some(300));
        assert_eq!(of(&all, Tab::Hat, "hat.beehive").lock.as_deref(), Some("On the Top Shelf"));
        assert!(all[&Tab::Hat][0].things.iter().all(|t| t.id != "hat.none" && t.id != "hat.firstwave"));
        assert_eq!(all[&Tab::Hat][0].case.unwrap().id, "hat");
        let marks = of(&all, Tab::Gun, "mark.coil");
        let ranks = marks.ranks.as_ref().unwrap();
        assert_eq!((marks.own, ranks.have, marks.look.as_ref().unwrap().rank), (true, 2, Some(2)));
        let robots = &all[&Tab::Robot];
        assert!(robots[0].things.iter().all(|t| t.own) && robots[0].things[0].on);
        // No dye: the colour of the name is the chosen one.
        let on: Vec<_> = robots[1].things.iter().filter(|t| t.on).map(|t| t.id.as_str()).collect();
        assert_eq!((robots[1].things.len(), on), (10, vec!["skin.sky"]));
        let card = &all[&Tab::Card][0];
        assert_eq!((card.label, card.things[1].id.as_str()), (Some("Picture"), "card.ember"));
        assert!(card.things[1].own && !card.things[2].own && card.things[2].lock.is_some());
        assert_eq!(all[&Tab::Card].len(), 5);
    }
}
