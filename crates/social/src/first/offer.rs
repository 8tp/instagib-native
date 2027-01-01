//! What the server has for somebody new: a case to open for nothing, and the robots and colours that
//! are everybody's.

use std::collections::HashMap;

use ig_items::{Quality, Slot, Tier};
use serde::Deserialize;

use crate::known::{Body, Skin, known};

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Box {
    pub id: String,
    premium: bool,
    slots: Vec<String>,
    odds: HashMap<Tier, f64>,
    quality_odds: HashMap<String, f64>,
}

#[derive(Debug, Default)]
pub struct Offer {
    pub case: Option<Box>,
    pub bodies: Vec<&'static Body>,
    pub colors: Vec<&'static Skin>,
}

impl Offer {
    /// `free`: what somebody without anything may wear.
    pub fn of(cases: &[Box], free: &[String]) -> Offer {
        let hat = |c: &&Box| !c.premium && c.slots.iter().any(|s| s == Slot::Hat.name());
        Offer {
            case: cases.iter().find(hat).cloned(),
            // In the server's order.
            bodies: free.iter().filter_map(|id| known().bodies().iter().find(|b| b.id == *id)).collect(),
            colors: known().skins().iter().filter(|s| free.contains(&s.id)).collect(),
        }
    }
}

/// One line of the chances: its colour, what it is, for which of them, and how often.
pub type Chance = (String, String, &'static str, String);

impl Box {
    /// The server's own published numbers, before anything is opened. `src/screens/case/Chances.tsx`.
    pub fn chances(&self) -> Vec<Chance> {
        let all = ig_items::all();
        let share = |p: f64| format!("{}%", (p * 10_000.0).round() / 100.0);
        let tiers = all.tiers().iter().filter_map(|t| {
            let p = self.odds.get(&t.id).filter(|p| **p > 0.0)?;
            Some((t.color.clone(), t.label.clone(), "", share(*p)))
        });
        let more = [("unusualHat", ""), ("unusualHatLegendaryPlus", "Legendary and up")];
        let more = more.iter().filter_map(|(key, which)| {
            let p = self.quality_odds.get(*key).filter(|p| **p > 0.0)?;
            let q = all.quality(Quality::Unusual)?;
            Some((q.tone.clone(), q.label.clone(), *which, share(*p)))
        });
        tiers.chain(more).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_newcomer_gets_the_hat_case_and_the_free_robots() {
        // From the running town, shortened.
        let cases: Vec<Box> = serde_json::from_str(
            r#"[{ "id": "vault", "premium": true, "slots": ["hat"] }, { "id": "weapon", "premium": false, "slots": ["finish"] },
                { "id": "hat", "name": "Hat Case", "cost": 100, "premium": false, "slots": ["hat"],
                  "odds": { "common": 0.5, "uncommon": 0.27, "rare": 0.125, "epic": 0.065, "legendary": 0.03, "relic": 0.01, "unobtainable": 0 },
                  "qualityOdds": { "unusualHat": 0.05, "unusualHatLegendaryPlus": 0.12 } }]"#,
        )
        .unwrap();
        let free = ["hat.none", "skin.sky", "skin.blaze", "body.classic", "body.dart"].map(String::from);
        let offer = Offer::of(&cases, &free);
        let case = offer.case.unwrap();
        assert_eq!(case.id, "hat");
        assert_eq!(offer.bodies.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["Classic", "Dart"]);
        assert_eq!(offer.colors.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["skin.blaze", "skin.sky"]);
        let rows = case.chances();
        let said: Vec<_> = rows.iter().map(|(_, name, which, p)| (name.as_str(), *which, p.as_str())).collect();
        assert_eq!(said[2], ("Rare", "", "12.5%"));
        assert_eq!(said[6..], [("Anomalous", "", "5%"), ("Anomalous", "Legendary and up", "12%")]);
    }
}
