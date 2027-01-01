//! `src/game/training/bests.ts`: what this computer remembers of the range: the best of each drill, the
//! course's ghost, the level of the duel, the last flicks. None of it goes to the server and none of it
//! pays anything; the weekly challenge is apart from this.

use std::collections::HashMap;

use ig_shell::Keep;
use ig_sim::maths::round;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::session::Ghost;
use crate::shots::Flick;
use crate::tables::{Drill, tables};

const FILE: &str = "training";
const FIRST_LEVEL: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Best {
    /// The course: seconds. The duel: the level that was beaten.
    pub score: f64,
    pub per_hit: Option<f64>,
    /// When, in milliseconds since 1970.
    pub at: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Store {
    pub best: HashMap<Drill, Best>,
    pub ghost: Option<Ghost>,
    /// The bot one meets next in the duel, and the best that was beaten.
    pub level: u32,
    pub top: u32,
    pub flicks: Vec<Flick>,
    /// The sensitivity those were made with, and what it was before the last tip was taken.
    pub sens: Option<f64>,
    pub undo: Option<f64>,
    /// The first minute is over, or was left.
    pub first: bool,
}

impl Default for Store {
    fn default() -> Store {
        Store {
            best: HashMap::new(),
            ghost: None,
            level: FIRST_LEVEL,
            top: 0,
            flicks: Vec::new(),
            sens: None,
            undo: None,
            first: false,
        }
    }
}

impl Store {
    pub fn load(keep: &Keep) -> Store {
        Store::of(&keep.read::<Value>(FILE))
    }

    pub fn save(&self, keep: &Keep) {
        keep.write(FILE, &self.written());
    }

    /// Whatever is no good, from another version or by somebody's hand, is left out piece by piece.
    fn of(v: &Value) -> Store {
        let number = |name: &str| v[name].as_f64();
        let level =
            |name: &str, least: f64| number(name).map(|n| round(n).clamp(least, tables().levels.len() as f64) as u32);
        let ghost = Ghost::deserialize(&v["ghost"]).ok();
        let flick =
            |f: &Value| Some(Flick { size: f["size"].as_f64()?, got: f["got"].as_f64()?, hit: f["hit"].as_bool()? });
        Store {
            best: Drill::ALL.iter().filter_map(|d| Some((*d, Best::deserialize(&v["best"][d.id()]).ok()?))).collect(),
            ghost: ghost.filter(|g| g.step > 0.0 && g.xyz.len() % 3 == 0),
            level: level("level", 1.0).unwrap_or(FIRST_LEVEL),
            top: level("top", 0.0).unwrap_or(0),
            flicks: v["flicks"].as_array().into_iter().flatten().filter_map(flick).collect(),
            sens: number("sens"),
            undo: number("undo"),
            first: v["first"] == true,
        }
    }

    fn written(&self) -> Value {
        let to = |v: f64, parts: f64| round(v * parts) / parts;
        let flick = |f: &Flick| json!({ "size": to(f.size, 10.0), "got": to(f.got, 1000.0), "hit": f.hit });
        json!({
            "best": self.best.iter().map(|(d, b)| (d.id(), b)).collect::<HashMap<_, _>>(),
            "ghost": self.ghost,
            "level": self.level,
            "top": self.top,
            "flicks": self.flicks.iter().map(flick).collect::<Vec<_>>(),
            "sens": self.sens,
            "undo": self.undo,
            "first": self.first,
        })
    }
}

pub fn better(drill: Drill, run: &Best, old: Option<&Best>) -> bool {
    let Some(old) = old else { return true };
    if run.score != old.score {
        return if drill.is_timed() { run.score < old.score } else { run.score > old.score };
    }
    run.per_hit.is_some_and(|new| old.per_hit.is_none_or(|old| new < old))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_broken_is_left_out_piece_by_piece() {
        let store = Store::of(&json!({
            "best": {
                "flick": { "score": 21, "perHit": 0.61, "at": 1.7e12 },
                "air": { "score": "many", "at": 1 },
                "course": { "score": 27.25, "perHit": null, "at": 1.7e12 },
            },
            "ghost": { "step": 0.0625, "xyz": [1, 2], "splits": [] },
            "level": 99.4,
            "flicks": [{ "size": 20, "got": 0.9, "hit": true }, { "size": 20 }, 3],
            "sens": "fast",
            "first": "yes",
        }));
        let bests: Vec<f64> = Drill::ALL.iter().filter_map(|d| Some(store.best.get(d)?.score)).collect();
        assert_eq!((bests, store.ghost.is_none()), (vec![21.0, 27.25], true));
        assert_eq!((store.level, store.top, store.flicks.len()), (10, 0, 1));
        assert_eq!((store.sens, store.first), (None, false));
        assert_eq!(Store::of(&Value::Null), Store::default());
        assert_eq!(Store::of(&store.written()), store);
    }

    #[test]
    fn less_is_better_on_the_course_alone() {
        let run = |score, per_hit| Best { score, per_hit, at: 0.0 };
        assert!(better(Drill::Flick, &run(1.0, None), None));
        assert!(better(Drill::Flick, &run(21.0, None), Some(&run(20.0, Some(0.2)))));
        assert!(better(Drill::Course, &run(20.0, None), Some(&run(21.0, None))));
        // As many hits: the quicker ones.
        assert!(better(Drill::Air, &run(9.0, Some(0.5)), Some(&run(9.0, Some(0.6)))));
        assert!(!better(Drill::Air, &run(9.0, None), Some(&run(9.0, None))));
    }
}
