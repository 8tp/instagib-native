//! What Home knows about us: level and coins, goals, free cases, mail, this week's challenge, events.
//! `use-me.ts`, `unseen.ts`.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use ig_items::Loadout;
use ig_shell::{Ask, Cx};
use serde::Deserialize;

use crate::first::Offer;

const PROFILE: &str = "/profile";
const CASES: &str = "/cases";
const GOALS: &str = "/challenges";
const WEEKLY: &str = "/weekly";
const EVENTS: &str = "/events";
const THINGS: &str = "/inventory";
pub const MAIL: &str = "/inbox?summary=1";

/// What the Locker has shown by name of the player: written by the Locker.
const SEEN: &str = "seen";
/// After the goals or the week roll over the server gets this long, in milliseconds.
const ROLLS: f64 = 1500.0;

#[derive(Debug, Default, Deserialize)]
struct Profile {
    profile: Option<Standing>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Standing {
    pub level: u32,
    pub xp_into_level: f64,
    pub xp_for_next: f64,
    pub credits: u64,
    /// Levels whose rewards it had forgotten, and gives us with this answer.
    catch_up: Vec<Paid>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
struct Paid {
    level: u32,
}

/// Ours, once the server has said it.
pub fn level(cx: &mut Cx) -> Option<u32> {
    let known = cx.desk.me().user.is_some().then(|| cx.desk.get::<Profile>(PROFILE).now)?;
    known?.profile.as_ref().map(|p| p.level)
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Cases {
    pub credits: u64,
    free_rolls: u32,
    daily_available: bool,
    meter: Option<Meter>,
    cases: Vec<crate::first::Box>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct Meter {
    have: u32,
    of: u32,
}

impl Cases {
    pub fn free(&self) -> u32 {
        self.free_rolls + u32::from(self.daily_available)
    }

    /// Matches until the next free one.
    pub fn until(&self) -> Option<u32> {
        self.meter.as_ref().map(|m| m.of.saturating_sub(m.have)).filter(|n| *n > 0)
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Goals {
    challenges: Periods<Vec<Goal>>,
    resets_at: Periods<f64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Periods<T: Default> {
    daily: T,
    weekly: T,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Goal {
    complete: bool,
    claimed: bool,
}

impl Goals {
    /// Done, and not collected.
    pub fn ready(&self) -> u32 {
        let all = self.challenges.daily.iter().chain(&self.challenges.weekly);
        all.filter(|g| g.complete && !g.claimed).count() as u32
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct Week {
    pub id: String,
    pub ends: f64,
    #[serde(default)]
    board: Vec<Run>,
    last: Option<Last>,
}

#[derive(Debug, Default, Deserialize)]
struct Last {
    id: String,
    #[serde(default)]
    top: Vec<Run>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Run {
    pub name: String,
    pub score: f64,
    pub looks: Loadout,
}

impl Week {
    /// Last week's best until this week has three, with the challenge theirs was.
    pub fn top(&self) -> (&[Run], &str, bool) {
        match &self.last {
            Some(last) if !last.top.is_empty() => (&last.top[..last.top.len().min(3)], &last.id, true),
            _ => (&self.board[..self.board.len().min(3)], &self.id, false),
        }
    }
}

/// What we have on. A guest who never opened anything wears nothing.
pub fn worn(cx: &mut Cx) -> Loadout {
    cx.desk.get::<Things>(THINGS).now.map(|t| t.looks.clone()).unwrap_or_default()
}

/// "34.21" on the course, "3:20.0" in the race there once was, else a number.
pub fn score(challenge: &str, score: f64) -> String {
    match challenge {
        "race" => {
            let tenths = (score * 10.0).round() as u64;
            format!("{}:{:04.1}", tenths / 600, (tenths % 600) as f64 / 10.0)
        }
        "course" => ig_shell::when::run(score),
        _ => format!("{score:.0}"),
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct Events {
    #[serde(default)]
    pub events: Vec<super::event::Event>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Mail {
    /// Letters to read or to collect.
    pub waiting: u32,
    /// The newest nobody has read.
    pub newest: u64,
}

#[derive(Debug, Default, Deserialize)]
struct Things {
    items: Vec<Thing>,
    #[serde(default)]
    looks: Loadout,
    /// What everybody may wear, and what we have reached.
    #[serde(default)]
    entitlements: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct Thing {
    uid: String,
}

/// All of it, as far as it is known.
#[derive(Default)]
pub struct Known {
    pub me: Option<Standing>,
    pub cases: Option<Arc<Cases>>,
    pub goals: Option<Arc<Goals>>,
    pub week: Option<Arc<Week>>,
    pub events: Option<Arc<Events>>,
    pub mail: Mail,
    /// What we wear.
    pub looks: Loadout,
}

impl Known {
    pub fn coins(&self) -> u64 {
        let paid = self.cases.as_ref().map(|c| c.credits);
        paid.or(self.me.as_ref().map(|m| m.credits)).unwrap_or(0)
    }
}

#[derive(Default)]
pub struct Data {
    /// What the Locker has shown us, as far as it says so.
    seen: Option<HashSet<String>>,
    /// The goals or the week that are over were asked for again.
    rolled: f64,
    /// The levels that were said to have paid late.
    paid: Vec<Paid>,
}

impl Data {
    pub fn known(&self, cx: &mut Cx) -> Known {
        let account = cx.desk.me().signed_in();
        Known {
            me: cx.desk.get::<Profile>(PROFILE).now.and_then(|p| p.profile.clone()),
            cases: cx.desk.get(CASES).now,
            goals: cx.desk.get(GOALS).now,
            week: cx.desk.get(WEEKLY).now,
            events: cx.desk.get(EVENTS).now,
            mail: if account { cx.desk.get::<Mail>(MAIL).now.map_or(Mail::default(), |m| *m) } else { Mail::default() },
            looks: worn(cx),
        }
    }

    /// What there is for somebody new. None: the server has not said all of it yet.
    pub fn offer(&self, cx: &mut Cx) -> Option<Offer> {
        let (cases, things) = (cx.desk.get::<Cases>(CASES), cx.desk.get::<Things>(THINGS));
        if (cases.now.is_none() && cases.busy) || (things.now.is_none() && things.busy) {
            return None;
        }
        let free = things.now.as_ref().map_or(&[][..], |t| &t.entitlements);
        Some(Offer::of(cases.now.as_ref().map_or(&[][..], |c| &c.cases), free))
    }

    /// What we own and the Locker has not shown yet. Before the first visit there nothing is new.
    pub fn fresh(&self, cx: &mut Cx) -> u32 {
        let Some(seen) = &self.seen else { return 0 };
        let things = cx.desk.get::<Things>(THINGS).now;
        things.map_or(0, |t| t.items.iter().filter(|i| !seen.contains(&i.uid)).count() as u32)
    }

    /// Home is shown: whatever was open may have changed any of it.
    pub fn opened(&mut self, cx: &mut Cx) {
        for path in [PROFILE, CASES, GOALS, WEEKLY, EVENTS, THINGS, MAIL] {
            cx.desk.refresh(path);
        }
    }

    pub fn read_seen(&mut self, cx: &mut Cx) {
        let all: HashMap<String, Vec<String>> = cx.keep.read(SEEN);
        let name = cx.desk.me().name().unwrap_or_default();
        self.seen = all.get(name).map(|uids| uids.iter().cloned().collect());
    }

    pub fn step(&mut self, cx: &mut Cx) {
        let us = cx.desk.get::<Profile>(PROFILE).now;
        let paid = us.as_ref().and_then(|p| p.profile.as_ref()).map_or(&[][..], |p| &p.catch_up);
        if let Some(last) = paid.last().filter(|_| *paid != self.paid) {
            cx.ask(Ask::Tell(format!("Level {} rewards", last.level)));
            self.paid = paid.to_vec();
        }
        let (goals, week) = (cx.desk.get::<Goals>(GOALS).now, cx.desk.get::<Week>(WEEKLY).now);
        let goals = goals.iter().flat_map(|g| [g.resets_at.daily, g.resets_at.weekly]);
        let ends = goals.chain(week.iter().map(|w| w.ends)).filter(|t| *t > self.rolled);
        let Some(next) = ends.min_by(f64::total_cmp).filter(|t| *t > 0.0) else { return };
        if cx.clock > next + ROLLS {
            self.rolled = next;
            cx.desk.refresh(GOALS);
            cx.desk.refresh(WEEKLY);
            cx.desk.refresh(PROFILE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ig_shell::{Keep, Lobby};

    #[test]
    fn the_servers_answers_are_read() {
        // Shortened from the running town.
        let cases: Cases = serde_json::from_str(
            r#"{ "cases": [], "credits": 1017110, "freeRolls": 2, "dailyAvailable": true, "meter": { "have": 1, "of": 3 } }"#,
        )
        .unwrap();
        assert_eq!((cases.free(), cases.until(), cases.credits), (3, Some(2), 1_017_110));
        let goals: Goals = serde_json::from_str(
            r#"{ "challenges": { "daily": [{ "id": "daily:kills", "complete": true, "claimed": false }],
                 "weekly": [{ "complete": true, "claimed": true }, { "complete": false, "claimed": false }] },
                 "resetsAt": { "daily": 1798848000000, "weekly": 1799020800000 }, "steps": [] }"#,
        )
        .unwrap();
        assert_eq!((goals.ready(), goals.resets_at.daily), (1, 1_798_848_000_000.0));
        let week: Week = serde_json::from_str(
            r#"{ "now": 1, "week": 2973, "id": "course", "ends": 1799020800000, "board": [
                 { "id": "a", "name": "Brisket", "score": 51.256, "medal": 4, "looks": {} }, { "name": "b", "score": 50 },
                 { "name": "c", "score": 49 }, { "name": "d", "score": 48 }] }"#,
        )
        .unwrap();
        let (top, id, past) = week.top();
        assert_eq!((top.len(), id, past), (3, "course", false));
        assert_eq!([score(id, top[0].score), score("flick", 31.0), score("race", 200.04)], ["51.26", "31", "3:20.0"]);
    }

    #[test]
    fn what_a_level_pays_late_is_said_once() {
        let us = r#"{ "profile": { "level": 7, "credits": 50, "catchUp": [{ "level": 5, "rewards": [] }, { "level": 6 }] } }"#;
        let mut desk = ig_desk::Desk::pretend([(PROFILE.into(), serde_json::from_str(us).unwrap())].into());
        let (mut data, mut all, mut dolls) = (Data::default(), Vec::new(), Vec::new());
        let (keep, lobby, calm, fine, online, name) = (Keep(None), Lobby::default(), false, true, true, "pal");
        for now in [0.0, 1.0, 2.0] {
            let (desk, asks, dolls, keep, lobby) = (&mut desk, &mut all, &mut dolls, &keep, &lobby);
            let mut cx = Cx { desk, asks, dolls, keep, now, clock: 0.0, calm, fine, online, name, lobby };
            data.step(&mut cx);
            cx.desk.step();
        }
        assert_eq!(all, [Ask::Tell("Level 6 rewards".into())]);
    }

    #[test]
    fn last_weeks_best_stand_there_while_the_server_says_so() {
        let week = Week {
            id: "flick".into(),
            last: Some(Last { id: "course".into(), top: vec![Run::default()] }),
            ..Week::default()
        };
        let (top, id, past) = week.top();
        assert_eq!((top.len(), id, past), (1, "course", true));
    }
}
