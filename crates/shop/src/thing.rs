//! One thing as the pages show it, whoever owns it: `Thing` of `src/screens/locker-data.ts`.

use aim_ui::prelude::Color;
use ig_items::{Instance, Look, Quality, Slot, Tier, all, count};
use ig_shell::portrait::{self, Person};

/// What kind of thing it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Slot(Slot),
    /// A badge for the card, and a number on it.
    Pin,
    Stat,
}

/// A look that grows with what one does.
#[derive(Clone, Debug, PartialEq)]
pub struct Ranks {
    pub id: String,
    pub have: usize,
    /// How to get the next one.
    pub next: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    /// One copy, or the item itself.
    pub key: String,
    pub kind: Kind,
    pub id: String,
    /// The name of its picture. Empty: there is none.
    pub picture: String,
    /// How this copy looks, when it is more than its id.
    pub look: Option<Look>,
    pub name: String,
    pub tier: Tier,
    pub own: bool,
    /// It is worn.
    pub on: bool,
    /// How to get it, in a few words.
    pub lock: Option<String>,
    pub price: Option<u32>,
    /// What is special about this copy: "Tracked 241".
    pub note: Option<String>,
    /// Came since the last visit.
    pub fresh: bool,
    /// Can be swapped, not taken off.
    pub keep: bool,
    /// How many of these there are, and "x3" when it is more than one.
    pub copies: usize,
    pub many: String,
    /// What one copy gives back in coins, and which goes first.
    pub salvage: Option<u32>,
    pub spare: Option<String>,
    /// The copy that goes to the market or into a trade.
    pub sells: Option<String>,
    pub color: Option<Color>,
    pub ranks: Option<Ranks>,
    /// What the server puts on for it.
    pub token: Option<String>,
}

impl Thing {
    pub fn plain(kind: Kind, id: &str, name: &str, tier: Tier) -> Thing {
        Thing {
            key: id.into(),
            kind,
            id: id.into(),
            picture: if let Kind::Slot(_) = kind { format!("items/{id}") } else { String::new() },
            look: None,
            name: name.into(),
            tier,
            own: false,
            on: false,
            lock: None,
            price: None,
            note: None,
            fresh: false,
            keep: false,
            copies: 1,
            many: String::new(),
            salvage: None,
            spare: None,
            sells: None,
            color: None,
            ranks: None,
            token: None,
        }
    }

    /// An item of the catalog nobody in particular has.
    pub fn item(id: &str) -> Thing {
        match all().item(id) {
            Some(d) => Thing { color: own_color(id), ..Thing::plain(Kind::Slot(d.slot), id, &d.name, d.tier) },
            None => Thing::plain(Kind::Slot(Slot::Hat), id, id, Tier::Common),
        }
    }

    /// One copy on its own: for sale, in an offer.
    pub fn copy(i: &Instance) -> Thing {
        let kind = Kind::Slot(i.slot().unwrap_or(Slot::Hat));
        Thing {
            key: i.uid.clone(),
            picture: i.slot().map_or(String::new(), |slot| portrait::item(slot, &i.look(), None)),
            look: Some(i.look()),
            note: note_of(i),
            own: true,
            color: own_color(&i.def),
            token: Some(i.uid.clone()),
            ..Thing::plain(kind, &i.def, i.base_name(), i.tier())
        }
    }

    pub fn slot(&self) -> Option<Slot> {
        match self.kind {
            Kind::Slot(slot) => Some(slot),
            Kind::Pin | Kind::Stat => None,
        }
    }

    /// The same, as we would have it on.
    pub fn on(self, you: &Person) -> Thing {
        match self.slot().filter(|_| !self.picture.is_empty()) {
            Some(slot) => Thing { picture: portrait::item(slot, &self.seen_look(), Some(you)), ..self },
            None => self,
        }
    }

    pub fn seen_look(&self) -> Look {
        self.look.clone().unwrap_or_else(|| Look { id: self.id.clone(), ..Look::default() })
    }
}

/// Of a name's colour, or a free one of a robot.
fn own_color(id: &str) -> Option<Color> {
    let look = &all().item(id)?.look;
    let hex = look.get("hex").or_else(|| look.get("color"))?.as_str()?;
    Color::parse(hex)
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

/// From here on nobody buys or gives it away by one careless click.
pub fn precious(tier: Tier) -> bool {
    tier >= Tier::Epic
}

/// Worn, new, yours from the rarest down, then what can be bought from the cheapest up, then what
/// has to be earned.
pub fn in_order(things: &mut [Thing]) {
    let group = |t: &Thing| match t {
        t if t.on => 0,
        t if t.own && t.fresh => 1,
        t if t.own => 2,
        t if t.price.is_some() => 3,
        _ => 4,
    };
    things.sort_by(|a, b| {
        let g = group(a);
        g.cmp(&group(b)).then_with(|| match g {
            3 => a.price.cmp(&b.price),
            4 => std::cmp::Ordering::Equal,
            _ => b.tier.cmp(&a.tier),
        })
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_says_what_is_special_about_it() {
        let text = r#"{ "uid": "u1", "def": "gun.gold", "quality": ["strange", "killstreak", "festive"],
            "attrs": { "kills": 1241, "sheen": "sheen.gold" }, "tradable": true, "state": "owned" }"#;
        let t = Thing::copy(&serde_json::from_str(text).unwrap());
        assert_eq!(t.note.as_deref(), Some("Tracked 1,241, Hot Streak, Lights"));
        assert_eq!(
            (t.key.as_str(), t.slot(), t.tier),
            ("u1", Some(Slot::Finish), all().item("gun.gold").unwrap().tier)
        );
        assert_eq!(t.seen_look().sheen.as_deref(), Some("sheen.gold"));
    }

    #[test]
    fn what_is_worn_and_new_stands_first() {
        let thing = |key: &str, tier, own, on, fresh, price| Thing {
            key: key.into(),
            own,
            on,
            fresh,
            price,
            ..Thing::plain(Kind::Slot(Slot::Hat), key, key, tier)
        };
        use Tier::*;
        let mut all = vec![
            thing("earn", Relic, false, false, false, None),
            thing("dear", Epic, false, false, false, Some(800)),
            thing("cheap", Common, false, false, false, Some(75)),
            thing("mine", Common, true, false, false, None),
            thing("rare", Rare, true, false, false, None),
            thing("new", Common, true, false, true, None),
            thing("worn", Common, true, true, false, None),
        ];
        in_order(&mut all);
        let keys: Vec<_> = all.iter().map(|t| t.key.as_str()).collect();
        assert_eq!(keys, ["worn", "new", "rare", "mine", "cheap", "dear", "earn"]);
    }
}
