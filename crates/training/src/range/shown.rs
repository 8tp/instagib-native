//! Numbers for the screen, as they are after the last tick.

use super::{Outcome, Range};
use crate::bests::Best;
use crate::runs::{Line, Next, WeekNews};
use crate::session::{Miss, Phase};
use crate::tables::Drill;
use crate::weekly::Weekly;

impl Range {
    /// None: free practice, or the first minute.
    pub fn drill(&self) -> Option<Drill> {
        self.run.id
    }

    pub fn phase(&self) -> Phase {
        self.run.phase
    }

    /// Of the run that is on: hits, our points in a duel, or the course's clock.
    pub fn score(&self) -> f64 {
        match self.drill() {
            Some(Drill::Course) => self.run.t.max(0.0),
            Some(Drill::Duel) if self.week.is_none() => self.run.duel[0].into(),
            _ => self.run.score.into(),
        }
    }

    /// The bot's points in a duel, and its level.
    pub fn against(&self) -> Option<(u32, u32)> {
        let duel = self.drill() == Some(Drill::Duel) && self.week.is_none();
        duel.then_some((self.run.duel[1], self.store.level))
    }

    /// Seconds until the drill is over, if it has an end.
    pub fn left(&self) -> Option<f64> {
        (self.run.length > 0.0).then(|| (self.run.length - self.run.t.max(0.0)).max(0.0))
    }

    /// Of a weekly challenge that has them.
    pub fn lives(&self) -> Option<u32> {
        self.run.lives()
    }

    /// Seconds we are behind our best run at the last gate, or before it.
    pub fn behind(&self) -> Option<f64> {
        let gate = self.run.gate.checked_sub(1).filter(|_| self.drill() == Some(Drill::Course))?;
        Some(self.run.splits.get(gate)? - self.store.ghost.as_ref()?.splits.get(gate)?)
    }

    /// The way our last miss went by.
    pub fn last_miss(&self) -> Option<Miss> {
        self.run.last_miss
    }

    /// How many runs there have been.
    pub fn number(&self) -> u32 {
        self.runs
    }

    /// What came of the drill, once it is over.
    pub fn result(&self) -> Option<&Outcome> {
        self.result.as_ref()
    }

    pub fn list_is_open(&self) -> bool {
        self.list
    }

    /// With a controller: the line of the list it is on.
    pub fn line(&self) -> Option<usize> {
        self.line
    }

    /// Our best in each drill, on this computer.
    pub fn best(&self, drill: Drill) -> Option<&Best> {
        self.store.best.get(&drill)
    }

    pub fn is_first_minute(&self) -> bool {
        self.first.is_some()
    }

    /// The run is a try at this week's challenge.
    pub fn week(&self) -> Option<&Weekly> {
        self.week.as_ref()
    }

    /// What became of the last try at it.
    pub fn week_news(&self) -> Option<&WeekNews> {
        self.weekly.as_ref()?.news()
    }

    /// Its board, as the list key shows it.
    pub fn week_lines(&self) -> &[Line] {
        self.weekly.as_ref().map_or(&[], |w| w.lines())
    }

    /// The next thing above us on it.
    pub fn next(&self) -> Option<Next> {
        self.weekly.as_ref()?.next(self.week()?, self.score())
    }
}
