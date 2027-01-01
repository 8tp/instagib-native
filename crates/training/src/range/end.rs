//! The end of a drill: the bests, the level of the duel, the sensitivity, and what the page shows.

use super::Range;
use crate::bests::{Best, better};
use crate::pattern::{Pattern, pattern};
use crate::sens;
use crate::session::ShotMark;
use crate::tables::{Drill, tables};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Split {
    /// Of the course: "hop".
    pub part: &'static str,
    pub time: f64,
    /// In our best run.
    pub best: Option<f64>,
}

/// What came of a drill.
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    /// Another number for each.
    pub n: u32,
    pub drill: Drill,
    /// Hits; on the course seconds; in a duel our points, and `against` those of the bot.
    pub score: f64,
    pub against: u32,
    /// The level we fought, and the one that comes now.
    pub level: Option<(u32, u32)>,
    pub shots: u32,
    pub landed: u32,
    pub lost: u32,
    pub falls: u32,
    pub per_hit: Option<f64>,
    pub marks: Vec<ShotMark>,
    /// What most misses have in common.
    pub pattern: Option<Pattern>,
    pub splits: Vec<Split>,
    pub medal: u8,
    pub limits: [f64; 4],
    /// Before this run.
    pub best: Option<f64>,
    pub is_best: bool,
    /// For the sensitivity: 0.08 is 8 % faster.
    pub tip: Option<f64>,
    /// It is on, and can be taken back.
    pub tried: bool,
}

/// What of the times at the gates belongs to each part: that of its last one.
fn parts(splits: &[f64]) -> Vec<f64> {
    let gates = &tables().course.gates;
    let last = |i: usize| gates.get(i + 1).is_none_or(|next| next.part != gates[i].part);
    (0..gates.len().min(splits.len())).filter(|i| last(*i)).map(|i| splits[i]).collect()
}

fn split(now: &[f64], then: &[f64]) -> Vec<Split> {
    let mut names: Vec<&'static str> = Vec::new();
    for gate in &tables().course.gates {
        if !names.contains(&gate.part.as_str()) {
            names.push(&gate.part);
        }
    }
    let (now, then) = (parts(now), parts(then));
    let took = |all: &[f64], i: usize| Some(all.get(i)? - if i == 0 { 0.0 } else { all[i - 1] });
    let one = |(i, part)| Some(Split { part, time: took(&now, i)?, best: took(&then, i) });
    names.into_iter().enumerate().filter_map(one).collect()
}

impl Range {
    pub(super) fn finish(&mut self) {
        let Some(drill) = self.run.id else { return };
        self.since = 0.0;
        // Of the weekly the robots are always the same: no match for one's best at the drill.
        let (week, old) = (self.week, self.store.best.get(&drill).copied().filter(|_| self.week.is_none()));
        let mut saving = false;
        if let (Some(week), Some(weekly)) = (week, &mut self.weekly) {
            // It may have come late.
            self.best = self.best.or_else(|| weekly.best(&week));
            if let Some(tape) = self.tape.take() {
                saving = weekly.ended(&week, tape.end(), &self.run);
            }
        }
        self.tape = None;

        let (s, st) = (&self.run, &mut self.store);
        let duel = drill == Drill::Duel && week.is_none();
        let won = duel && s.duel[0] > s.duel[1];
        let fought = st.level;
        if duel {
            let most = tables().levels.len() as u32;
            st.level = if won { (st.level + 1).min(most) } else { st.level.saturating_sub(1).max(1) };
            if won {
                st.top = st.top.max(fought);
            }
        }
        let score = match drill {
            Drill::Course => s.t,
            _ if duel => f64::from(if won { fought } else { 0 }),
            _ => s.score.into(),
        };
        let run = Best { score, per_hit: s.per_hit(), at: self.clock };
        let is_best = match week {
            Some(_) => saving,
            None => (!duel || won) && score > 0.0 && better(drill, &run, old.as_ref()),
        };
        let then = st.ghost.as_ref().map_or(Vec::new(), |g| g.splits.clone());
        if is_best && week.is_none() {
            st.best.insert(drill, run);
            if drill == Drill::Course {
                st.ghost = Some(s.ghost());
            }
        }

        // The flicks count for as long as the sensitivity stays the same.
        let mut tip = None;
        if !s.flicks.is_empty() && week.is_none() {
            if st.sens != Some(self.sensitivity) {
                st.flicks.clear();
                st.undo = None;
            }
            st.sens = Some(self.sensitivity);
            st.flicks.extend(&s.flicks);
            st.flicks.drain(..st.flicks.len().saturating_sub(sens::KEEP));
            if drill != Drill::Warmup {
                tip = sens::tip(&st.flicks);
            }
        }
        self.errands.save = true;

        self.result = Some(Outcome {
            n: self.runs,
            drill,
            score: if drill == Drill::Duel { s.duel[0].into() } else { score },
            against: s.duel[1],
            level: duel.then_some((fought, st.level)),
            shots: s.shots,
            landed: s.landed,
            lost: s.lost,
            falls: s.falls,
            per_hit: s.per_hit(),
            marks: s.marks.clone(),
            pattern: pattern(drill, &s.marks),
            splits: if drill == Drill::Course { split(&s.splits, &then) } else { Vec::new() },
            medal: week.map_or_else(|| drill.medal(score), |w| w.medal(score)),
            limits: week.map_or(drill.info().limits, |w| w.turn.limits),
            best: if week.is_some() { self.best } else { old.map(|o| o.score) },
            is_best,
            tip,
            tried: false,
        });
        self.sound(if is_best { "sting.victory" } else { "sting.reward" });
    }
}
