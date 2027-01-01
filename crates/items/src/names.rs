//! What a thing is called, and what it is worth: `src/economy/display.ts`.

use crate::{Instance, Look, Quality, Slot, Tier, all};

/// 1234 as "1,234".
pub fn count(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// An amount in words: "1 coin", "1,234 coins".
pub fn coins(n: u64) -> String {
    if n == 1 { "1 coin".into() } else { format!("{} coins", count(n)) }
}

/// A word in a colour of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Tag {
    pub text: String,
    pub color: String,
}

fn tag(text: impl Into<String>, quality: Quality) -> Tag {
    Tag { text: text.into(), color: all().quality(quality).map_or_else(String::new, |q| q.tone.clone()) }
}

fn label(quality: Quality) -> &'static str {
    all().quality(quality).map_or("", |q| &q.label)
}

impl Instance {
    pub fn is(&self, quality: Quality) -> bool {
        self.quality.contains(&quality)
    }

    pub fn tier(&self) -> Tier {
        self.tier.or_else(|| Some(all().item(&self.def)?.tier)).unwrap_or_default()
    }

    /// None: a kind of thing this program does not know.
    pub fn slot(&self) -> Option<Slot> {
        Some(all().item(&self.def)?.slot)
    }

    pub fn base_name(&self) -> &str {
        let known = || all().item(&self.def).map_or(self.def.as_str(), |d| &d.name);
        self.attrs.custom_name.as_deref().unwrap_or_else(known)
    }

    pub fn blurb(&self) -> &str {
        let known = || all().item(&self.def).map_or("", |d| &d.blurb);
        self.attrs.custom_desc.as_deref().unwrap_or_else(known)
    }

    /// The words in front of its name, the rarest first.
    pub fn prefix(&self) -> Vec<Tag> {
        use Quality::*;
        let mut out = Vec::new();
        if self.is(Unusual) {
            out.push(tag(label(Unusual), Unusual));
        }
        if self.is(Strange) {
            out.push(tag(all().rank(self.attrs.kills.unwrap_or(0)), Strange));
        }
        if self.is(Festive) {
            out.push(tag(label(Festive), Festive));
        }
        if self.is(Professional) {
            out.push(tag(label(Professional), Professional));
        } else if self.is(Killstreak) {
            out.push(tag(label(Killstreak), Killstreak));
        }
        out
    }

    /// "Anomalous Top Hat".
    pub fn full_name(&self) -> String {
        let mut words: Vec<String> = self.prefix().into_iter().map(|t| t.text).collect();
        words.push(self.base_name().into());
        words.join(" ")
    }

    /// What makes this copy another one than the rest, in a few words each.
    pub fn tags(&self) -> Vec<Tag> {
        use Quality::*;
        let (a, mut out) = (&self.attrs, Vec::new());
        let sheen = a.sheen.as_deref().and_then(|s| all().sheen(s));
        let shining = |mut t: Tag| {
            if let Some(s) = sheen {
                t.color = s.color.clone();
            }
            t
        };
        if self.is(Unusual) {
            let effect = a.effect.as_deref().and_then(|e| all().effect(e));
            out.push(tag(effect.map_or(label(Unusual), |e| &e.name), Unusual));
        }
        if self.is(Strange) {
            let kills = a.kills.unwrap_or(0);
            out.push(tag(format!("{}, {} kills", all().rank(kills), count(kills.into())), Strange));
        }
        if self.is(Professional) {
            let eyes = a.ks_effect.as_deref().and_then(|e| all().streak_effect(e));
            let words =
                eyes.map_or_else(|| label(Professional).into(), |e| format!("{}, {}", label(Professional), e.name));
            out.push(shining(tag(words, Professional)));
        } else if self.is(Killstreak) {
            let words = format!("{}, {}", label(Killstreak), sheen.map_or("Sheen", |s| &s.name));
            out.push(shining(tag(words, Killstreak)));
        }
        for plain in [Festive, Founder, Admin] {
            if self.is(plain) {
                out.push(tag(label(plain), plain));
            }
        }
        out
    }

    pub fn look(&self) -> Look {
        let a = &self.attrs;
        Look {
            id: self.def.clone(),
            effect: a.effect.clone(),
            sheen: a.sheen.clone(),
            streak: a.ks_effect.clone(),
            festive: (a.festive || self.is(Quality::Festive)).then_some(1),
            seed: a.seed,
            tint: a.tint.clone(),
            rank: None,
        }
    }

    pub fn salvage(&self) -> u32 {
        all().tier(self.tier()).salvage
    }
}

/// JavaScript's way to round, which the server uses.
fn round(x: f64) -> u32 {
    (x + 0.5).floor() as u32
}

impl crate::MarketRules {
    /// Nothing of this tier is offered for less.
    pub fn floor(&self, tier: Tier) -> u32 {
        self.min_price.max((f64::from(all().tier(tier).salvage) * self.floor_mult).ceil() as u32)
    }

    /// For offering it. It is gone, sold or not.
    pub fn fee(&self, price: u32) -> u32 {
        round(f64::from(price) * self.listing_fee_pct).max(1)
    }

    /// What is left of a price for whoever sold it. `saleTax` of `server/market.ts`, which takes at least
    /// one coin and never half of one.
    pub fn net(&self, price: u32) -> u32 {
        price.saturating_sub(((f64::from(price) * self.sale_tax_pct).ceil() as u32).max(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Attrs;

    #[test]
    fn names_are_the_web_games() {
        let mut one: Instance = serde_json::from_str(r#"{ "uid": "a", "def": "gun.gold" }"#).unwrap();
        assert_eq!(one.full_name(), crate::item("gun.gold").unwrap().name);
        one.quality = vec![Quality::Professional, Quality::Strange];
        one.attrs = Attrs {
            kills: Some(1500),
            sheen: Some("sheen.gold".into()),
            ks_effect: Some("ks.fire".into()),
            ..Attrs::default()
        };
        assert_eq!(one.full_name(), format!("Molten Blazing Streak {}", one.base_name()));
        let tags = one.tags();
        assert_eq!(tags[0].text, "Molten, 1,500 kills");
        assert_eq!((tags[1].text.as_str(), tags[1].color.as_str()), ("Blazing Streak, Ember Crown", "#ffd24a"));
    }

    #[test]
    fn prices_are_the_servers() {
        let rules = all().market();
        assert_eq!(rules.floor(Tier::Common), 30);
        assert_eq!((rules.fee(10), rules.fee(125)), (1, 3));
        assert_eq!((rules.net(100), rules.net(5)), (90, 4));
        assert_eq!([0, 1, 14, 101].map(|p| rules.net(p)), [0, 0, 12, 90]);
        assert_eq!([count(7), count(1234), count(1234567)], ["7", "1,234", "1,234,567"]);
    }
}
