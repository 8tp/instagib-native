//! What the server says a match was worth: coins, experience, the way to a free case, and how the
//! rating moved. `src/screens/results/from-match.ts`.

use ig_items::Slot;
use serde::Deserialize;
use serde_json::Value;

use crate::known::{Rank, Reward, known};

/// An event doubled some of it: this much.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Twice {
    pub xp: u64,
    pub coins: u64,
}

/// Matches until the next free case.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meter {
    pub have: usize,
    pub of: usize,
    /// This match filled one.
    pub counted: bool,
}

impl Meter {
    pub fn full(&self) -> bool {
        self.have >= self.of
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gains {
    pub coins: u64,
    /// All experience there is, before and after.
    pub from: u64,
    pub to: u64,
    pub meter: Option<Meter>,
    pub twice: Option<Twice>,
    /// A free case came with it, whether from the meter or for something else.
    pub case: bool,
    /// What a new level gave, if there is a picture of it.
    pub gift: Option<String>,
    /// New on the Top Shelf.
    pub shelf: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Said {
    xp_gained: f64,
    #[serde(default)]
    credits_gained: f64,
    #[serde(default)]
    leveled_up: bool,
    new_unlocks: Option<Vec<String>>,
    #[serde(default)]
    partial: bool,
    /// False: nobody the server keeps anything for.
    saved: Option<bool>,
    meter: Option<MeterSaid>,
    extra_cases: Option<Vec<Value>>,
    road_rewards: Option<Vec<Step>>,
    twice: Option<Twice>,
    shelf: Option<Vec<String>>,
    progression: Total,
}

#[derive(Deserialize)]
struct MeterSaid {
    have: usize,
    of: usize,
    #[serde(default)]
    cases: u32,
    counted: Option<bool>,
}

#[derive(Deserialize)]
struct Step {
    rewards: Vec<Reward>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Total {
    total_xp: f64,
}

/// The pictures there are of things: everything one wears, and nothing of the card.
const SHOWN: [Slot; 8] =
    [Slot::Hat, Slot::Face, Slot::Back, Slot::Finish, Slot::Beam, Slot::Finisher, Slot::Spawn, Slot::Emote];

/// Out of a `progression`. None: it is none of this match, or nothing one can read. `Some(None)`: it
/// was all for nobody.
pub fn gains(message: &Value) -> Option<Option<Gains>> {
    let said = Said::deserialize(message).ok().filter(|s| !s.partial)?;
    if said.saved == Some(false) {
        return Some(None);
    }
    let (to, more) = (said.progression.total_xp.max(0.0) as u64, said.xp_gained.max(0.0) as u64);
    // It paid and begins again: it is shown full.
    let paid = said.meter.as_ref().is_some_and(|m| m.cases > 0);
    let meter = said.meter.filter(|m| m.of > 0).map(|m| Meter {
        have: if paid { m.of } else { m.have.min(m.of) },
        of: m.of,
        counted: m.counted != Some(false),
    });
    let on_road = said.road_rewards.iter().flatten().flat_map(|s| &s.rewards).any(|r| matches!(r, Reward::Case { .. }));
    let picture = |id: &String| ig_items::item(id).is_some_and(|i| SHOWN.contains(&i.slot));
    Some(Some(Gains {
        coins: said.credits_gained.max(0.0) as u64,
        from: to.saturating_sub(more),
        to,
        meter,
        twice: said.twice.filter(|t| t.xp + t.coins > 0),
        case: paid || on_road || said.extra_cases.is_some_and(|c| !c.is_empty()),
        gift: said.new_unlocks.into_iter().flatten().find(|id| said.leveled_up && picture(id)),
        shelf: said.shelf.unwrap_or_default(),
    }))
}

/// The achievements a message names, as `["first_frag"]` or `[{ "id": "first_frag" }]`.
pub fn feats(list: Option<&Value>) -> impl Iterator<Item = &str> {
    let all = list.and_then(Value::as_array).into_iter().flatten();
    let id = |v: &'_ Value| v.as_str().is_some() || v.get("id").is_some();
    all.filter(move |v| id(v))
        .filter_map(|v| v.as_str().or_else(|| v.get("id")?.as_str()))
        .filter(|id| known().feat(id).is_some())
}

// --- ranked

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Placing {
    pub n: usize,
    pub of: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Rated {
    /// Before, after, and which of the first matches it was.
    By { from: f64, to: f64, placement: Option<Placing>, worth: &'static str },
    /// It moved nothing, and why.
    Not(&'static str),
}

#[derive(Deserialize)]
struct Result {
    rating: Option<Sides>,
    counts: Option<f64>,
}

#[derive(Deserialize)]
struct Sides {
    winner: One,
    loser: One,
}

#[derive(Deserialize)]
struct One {
    rating: f64,
    delta: f64,
    placement: Option<Placing>,
}

/// Our side of a `ranked-result`.
pub fn rated(message: &Value, won: bool) -> Option<Rated> {
    let said = Result::deserialize(message).ok()?;
    let worth = known().worth(said.counts.unwrap_or(1.0));
    Some(match said.rating {
        Some(Sides { winner, loser }) => {
            let me = if won { winner } else { loser };
            let placement = me.placement.filter(|p| p.of > 0);
            Rated::By { from: me.rating - me.delta, to: me.rating, placement, worth }
        }
        None if worth.is_empty() => Rated::Not("Not rated"),
        None => Rated::Not(worth),
    })
}

/// How far a rating is within its rank, 0 to 1.
pub fn in_rank(rating: f64, rank: &Rank) -> f32 {
    let next = known().career.ranks.iter().rev().find(|r| r.min > rank.min);
    next.map_or(1.0, |n| ((rating - rank.min) / (n.min - rank.min)).clamp(0.0, 1.0) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn said(more: Value) -> Value {
        let mut all = json!({
            "type": "progression", "xpGained": 120, "creditsGained": 46, "leveledUp": false, "newUnlocks": [],
            "saved": true, "progression": { "totalXp": 5950, "level": 13 }
        });
        all.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        all
    }

    #[test]
    fn a_meter_that_paid_is_shown_full() {
        let g = gains(&said(json!({ "meter": { "have": 0, "of": 5, "cases": 1 } }))).unwrap().unwrap();
        assert_eq!((g.coins, g.from, g.to, g.case), (46, 5830, 5950, true));
        assert_eq!(g.meter, Some(Meter { have: 5, of: 5, counted: true }));
        let g =
            gains(&said(json!({ "meter": { "have": 3, "of": 5, "cases": 0, "counted": false } }))).unwrap().unwrap();
        assert_eq!((g.meter, g.case), (Some(Meter { have: 3, of: 5, counted: false }), false));
    }

    #[test]
    fn a_new_level_brings_what_can_be_shown_and_maybe_a_case() {
        let road = json!([{ "level": 13, "rewards": [{ "type": "case" }] }]);
        let g = said(json!({ "leveledUp": true, "newUnlocks": ["title.rookie", "hat.tophat"], "roadRewards": road }));
        let g = gains(&g).unwrap().unwrap();
        assert_eq!((g.gift.as_deref(), g.case), (Some("hat.tophat"), true));
    }

    #[test]
    fn a_guest_gets_nothing_and_a_match_one_left_is_another() {
        assert_eq!(gains(&said(json!({ "saved": false }))), Some(None));
        assert_eq!(gains(&said(json!({ "partial": true }))), None);
        assert_eq!(gains(&json!({ "type": "progression" })), None);
        let list = json!([{ "id": "first_frag" }, "win_50", "made_up", 7]);
        assert_eq!(feats(Some(&list)).collect::<Vec<_>>(), ["first_frag", "win_50"]);
    }

    #[test]
    fn our_side_of_a_ranked_match() {
        let one =
            |rating: f64, delta: f64| json!({ "id": "", "userName": "", "rating": rating, "delta": delta, "rank": 1 });
        let all = json!({ "counts": 0.5, "rating": { "winner": one(1302.0, 18.0), "loser": one(1266.0, -18.0) } });
        let by = |from, to| Some(Rated::By { from, to, placement: None, worth: "Half rating today" });
        assert_eq!((rated(&all, true), rated(&all, false)), (by(1284.0, 1302.0), by(1284.0, 1266.0)));
        assert_eq!(rated(&json!({ "rating": null, "counts": 1 }), true), Some(Rated::Not("Not rated")));
        assert_eq!(rated(&json!({ "rating": null, "counts": 0 }), true), Some(Rated::Not("Unrated today")));
        assert!((in_rank(1284.0, known().rank(1284.0)) - 0.42).abs() < 1e-5);
        assert_eq!(in_rank(2600.0, known().rank(2600.0)), 1.0);
    }
}
