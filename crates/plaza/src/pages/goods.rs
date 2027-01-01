//! Things as the trade window shows them, from what the server sends: `screens/plaza/things.ts`.

use std::collections::{HashMap, HashSet};

use aim_ui::prelude::Color;
use ig_items::{Instance, Quality, Slot, Tier, all, count};
use ig_shell::kit::{Symbol, symbols};
use ig_shell::portrait;

use crate::wire::{Trade, Warning};

/// The small symbols over the shelf.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Hat,
    Face,
    Back,
    Color,
    Gun,
    Beam,
    Finisher,
    Spawn,
    Taunt,
    Intro,
    Parting,
    Name,
    More,
}

pub const KINDS: [(Kind, Symbol); 13] = [
    (Kind::Hat, symbols::HAT),
    (Kind::Face, symbols::FACE),
    (Kind::Back, symbols::WINGS),
    (Kind::Color, symbols::BRUSH),
    (Kind::Gun, symbols::GUN),
    (Kind::Beam, symbols::BEAM),
    (Kind::Finisher, symbols::FINISHER),
    (Kind::Spawn, symbols::SPAWN),
    (Kind::Taunt, symbols::TAUNT),
    (Kind::Intro, symbols::INTRO),
    (Kind::Parting, symbols::PARTING),
    (Kind::Name, symbols::NAME),
    (Kind::More, symbols::CRATE),
];

impl Kind {
    fn of(slot: Option<Slot>) -> Kind {
        match slot {
            Some(Slot::Hat) => Kind::Hat,
            Some(Slot::Face) => Kind::Face,
            Some(Slot::Back) => Kind::Back,
            Some(Slot::Dye) => Kind::Color,
            Some(Slot::Finish) => Kind::Gun,
            Some(Slot::Beam) => Kind::Beam,
            Some(Slot::Finisher) => Kind::Finisher,
            Some(Slot::Spawn) => Kind::Spawn,
            Some(Slot::Emote) => Kind::Taunt,
            Some(Slot::Intro) => Kind::Intro,
            Some(Slot::Parting) => Kind::Parting,
            Some(Slot::NameColor) => Kind::Name,
            _ => Kind::More,
        }
    }

    pub fn symbol(self) -> Symbol {
        KINDS.iter().find(|k| k.0 == self).map_or(symbols::CRATE, |k| k.1)
    }
}

/// One copy, ready to be shown.
#[derive(Clone, Debug, PartialEq)]
pub struct Good {
    pub uid: String,
    pub id: String,
    pub slot: Option<Slot>,
    pub name: String,
    /// What is special about it: "Tracked 241".
    pub note: Option<String>,
    pub tier: Tier,
    pub kind: Kind,
    pub mint: u32,
    /// The colour of what is special about it. None: a plain one.
    pub glow: Option<Color>,
    pub color: Option<Color>,
    pub picture: String,
    /// As somebody has it on.
    pub look: ig_items::Look,
}

/// The first of these it has gives the colour.
const BEST: [Quality; 7] = [
    Quality::Admin,
    Quality::Founder,
    Quality::Unusual,
    Quality::Professional,
    Quality::Killstreak,
    Quality::Strange,
    Quality::Festive,
];

impl Good {
    pub fn of(i: &Instance) -> Good {
        let best = BEST.into_iter().find(|q| i.is(*q)).and_then(|q| all().quality(q));
        let look = all().item(&i.def).map(|d| &d.look);
        let hex = look.and_then(|l| l.get("hex").or_else(|| l.get("color"))?.as_str());
        Good {
            uid: i.uid.clone(),
            id: i.def.clone(),
            slot: i.slot(),
            name: i.base_name().into(),
            note: note_of(i),
            tier: i.tier(),
            kind: Kind::of(i.slot()),
            mint: i.mint,
            glow: best.and_then(|q| Color::parse(&q.tone)),
            color: hex.and_then(Color::parse),
            picture: i.slot().map_or(String::new(), |slot| portrait::item(slot, &i.look(), None)),
            look: i.look(),
        }
    }

    /// What one sees of it beside its name, whatever else is the same.
    pub fn special(&self) -> &str {
        self.note.as_deref().unwrap_or("Plain")
    }
}

fn note_of(i: &Instance) -> Option<String> {
    use Quality::*;
    let (a, mut out) = (&i.attrs, Vec::<String>::new());
    if i.is(Unusual) {
        out.push(a.effect.as_deref().and_then(|e| all().effect(e)).map_or("Anomalous", |e| &e.name).into());
    }
    if i.is(Strange) {
        out.push(format!("Tracked {}", count(a.kills.unwrap_or(0).into())));
    }
    if i.is(Professional) {
        out.push("Blazing Streak".into());
    } else if i.is(Killstreak) {
        out.push("Hot Streak".into());
    }
    for (quality, words) in [(Festive, "Lights"), (Founder, "Founder"), (Admin, "Staff")] {
        if i.is(quality) {
            out.push(words.into());
        }
    }
    (!out.is_empty()).then(|| out.join(", "))
}

// --- the shelf

/// What somebody has twice stands there once. A copy with something of its own is never in a pile.
#[derive(Clone, Debug, PartialEq)]
pub struct Pile {
    /// The item, or the one copy.
    pub key: String,
    pub good: Good,
    /// The first one goes first.
    pub copies: Vec<Instance>,
}

fn plain(i: &Instance) -> bool {
    let a = ig_items::Attrs { seed: None, ..i.attrs.clone() };
    i.quality.is_empty() && i.tier.is_none() && a == ig_items::Attrs::default()
}

/// `worn`: these go last. Of the others the highest number goes first: low ones are rarer.
pub fn piles_of(items: &[Instance], worn: &HashSet<String>) -> Vec<Pile> {
    let mut piles: HashMap<&str, Vec<&Instance>> = HashMap::new();
    for i in items.iter().filter(|i| i.tradable && i.state == "owned") {
        piles.entry(if plain(i) { &i.def } else { &i.uid }).or_default().push(i);
    }
    let pile = |(key, mut all): (&str, Vec<&Instance>)| {
        all.sort_by_key(|i| (worn.contains(&i.uid), std::cmp::Reverse(i.mint)));
        let copies: Vec<Instance> = all.into_iter().cloned().collect();
        Pile { key: key.into(), good: Good::of(&copies[0]), copies }
    };
    let mut out: Vec<Pile> = piles.into_iter().map(pile).collect();
    out.sort_by(|a, b| {
        let (a, b) = (&a.good, &b.good);
        let first = b.glow.is_some().cmp(&a.glow.is_some()).then(b.tier.cmp(&a.tier));
        first.then_with(|| a.name.cmp(&b.name)).then_with(|| a.uid.cmp(&b.uid))
    });
    out
}

/// Of what was taken out, as many as there is room for: the best ones, in the order they went.
pub fn shadows_of(taken: &[Instance], room: usize) -> Vec<Good> {
    let goods: Vec<Good> = taken.iter().map(Good::of).collect();
    let mut best: Vec<usize> = (0..goods.len()).collect();
    best.sort_by_key(|&i| std::cmp::Reverse((goods[i].glow.is_some(), goods[i].tier)));
    best.truncate(room);
    let keep = |(i, g): (usize, Good)| best.contains(&i).then_some(g);
    goods.into_iter().enumerate().filter_map(keep).collect()
}

// --- warnings

/// The worst ones.
pub fn worst(warn: &[Warning]) -> Vec<&Warning> {
    let first = |is: fn(&Warning) -> bool| warn.iter().find(|w| is(w));
    let swapped = first(|w| matches!(w, Warning::Swapped { .. }));
    let down = first(|w| matches!(w, Warning::CoinsDown { .. }));
    let nothing = first(|w| matches!(w, Warning::Nothing));
    let less = nothing.or_else(|| first(|w| matches!(w, Warning::MuchMore { .. })));
    [swapped, down, less].into_iter().flatten().collect()
}

/// The better one that lay there before, by the uid of what lies there now.
pub fn lesser(trade: &Trade) -> HashMap<String, Good> {
    let they = &trade.they;
    let one = |w: &Warning| {
        let Warning::Swapped { uid, was, was_quality, .. } = w else { return None };
        // Only the best that were taken out are sent. Of others we know what they were.
        let old = they.taken.iter().find(|i| i.uid == *was).cloned().or_else(|| {
            let now = they.items.iter().find(|i| i.uid == *uid)?.clone();
            Some(Instance { uid: was.clone(), quality: was_quality.clone(), attrs: Default::default(), ..now })
        })?;
        Some((uid.clone(), Good::of(&old)))
    };
    trade.warn.iter().filter_map(one).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn one(uid: &str, def: &str, mint: u32, more: serde_json::Value) -> Instance {
        let mut v = json!({ "uid": uid, "def": def, "mint": mint, "quality": [], "attrs": {}, "origin": "case",
            "tradable": true, "state": "owned", "createdAt": 1 });
        v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn the_same_things_lie_in_one_pile_and_the_worn_one_goes_last() {
        let items = [
            one("a", "hat.cap", 5, json!({ "attrs": { "seed": 7 } })),
            one("b", "hat.cap", 9, json!({})),
            one("c", "hat.cap", 30, json!({})),
            one("d", "hat.cap", 2, json!({ "quality": ["strange"], "attrs": { "kills": 1240 } })),
            one("e", "hat.crown", 1, json!({})),
            one("f", "hat.wizard", 1, json!({ "tradable": false })),
            one("g", "hat.wizard", 1, json!({ "state": "listed" })),
        ];
        let piles = piles_of(&items, &HashSet::from(["c".to_string()]));
        let uids = |p: &Pile| p.copies.iter().map(|c| c.uid.clone()).collect::<String>();
        assert_eq!(piles.iter().map(uids).collect::<Vec<_>>(), ["d", "e", "bac"]);
        assert_eq!(piles[0].good.note.as_deref(), Some("Tracked 1,240"));
        // Two free places: what glows, then what is rarer, in the order they were taken out.
        let left = shadows_of(&items[1..5], 2);
        assert_eq!(left.iter().map(|g| g.uid.as_str()).collect::<Vec<_>>(), ["d", "e"]);
    }
}
