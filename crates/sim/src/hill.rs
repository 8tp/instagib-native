//! `src/game/hill/{hills,rules,client}.ts`: King of the Hill. Which hill is in play, who holds it, and
//! when that is worth a point.
//!
//! One hill at a time. It moves every 45 s, and the next one shows 10 s before. Whoever is alone on
//! it, or alone with their team, gets a point for every full second; while two sides are on it nobody
//! does. A point goes to one person, whoever of that side has been on the hill longest, so a team's
//! points are the sum of its players' as in every other mode.
//!
//! Online the server plays this and says what came of it. How far a spawn is from a hill, and where a
//! bot wants to be, need the bots' map of the ground: `ig_bots::hill`.

use crate::boxes::Vec3;
use crate::maths::max;

/// A rectangle on a floor and the air over it: a jump on it still counts, a ledge below does not.
#[derive(Clone, Debug, PartialEq)]
pub struct Hill {
    pub id: String,
    /// The middle, on the floor.
    pub at: Vec3,
    /// Along x and along z.
    pub size: [f64; 2],
}

const UP: f64 = 3.7;
const DOWN: f64 = 0.7;

impl Hill {
    pub fn holds(&self, p: Vec3) -> bool {
        (p[0] - self.at[0]).abs() <= self.size[0] / 2.0
            && (p[2] - self.at[2]).abs() <= self.size[1] / 2.0
            && p[1] >= self.at[1] - DOWN
            && p[1] <= self.at[1] + UP
    }
}

/// In milliseconds.
pub const HILL_MS: f64 = 45_000.0;
pub const NEXT_MS: f64 = 10_000.0;
pub const POINT_MS: f64 = 1_000.0;
/// A match against bots lasts this long, and then until somebody leads.
pub const TIME_MS: f64 = 5.0 * 60_000.0;
/// With this many fighters when a match begins there are two teams.
pub const TEAMS_FROM: usize = 6;

/// The score that wins. The more people fight over the hill, the fewer seconds anybody gets.
pub fn hill_limit(fighters: usize, teams: bool) -> u32 {
    match fighters {
        _ if teams => 100,
        0..=2 => 100,
        3 => 75,
        4 => 50,
        _ => 40,
    }
}

/// Somebody alive. `side` is the team, or a number of their own where there are none.
#[derive(Clone, Copy, Debug)]
pub struct Fighter {
    pub id: usize,
    pub side: usize,
    pub pos: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HillEvent {
    /// Somebody has it now who did not before, or had it and nobody does.
    Taken {
        id: usize,
        side: usize,
    },
    Lost {
        id: usize,
        side: usize,
    },
    Contested,
    /// `held`: points in this one go.
    Point {
        id: usize,
        side: usize,
        held: u32,
    },
    /// The next hill shows.
    Next,
    Moved,
}

/// What a kill had to do with the hill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HillKill {
    /// It took somebody off it.
    Clear,
    /// Whoever is on it made it.
    Hold,
}

#[derive(Clone, Debug)]
pub struct HillRules {
    pub hills: Vec<Hill>,
    /// The hill in play, and the one after it, by number.
    pub at: usize,
    pub next: usize,
    /// On the caller's clock, in milliseconds.
    pub moves_at: f64,
    pub shows_next: bool,
    /// Who gets the points.
    pub holder: Option<usize>,
    /// Whose it is. Kept while it is fought over.
    pub side: Option<usize>,
    pub contested: bool,
    /// Everybody on it, whoever has been there longest first.
    pub on: Vec<usize>,
    /// Points in this one go.
    pub held: u32,
    /// While it is fought over, the first of the others on it.
    pub rival: Option<usize>,
    /// What the last step brought.
    pub events: Vec<HillEvent>,
    /// Toward the next point.
    alone_ms: f64,
    bag: Vec<usize>,
}

impl HillRules {
    /// None for a map without hills. `chance` gives 0 to 1.
    pub fn new(hills: &[Hill], starts_at: f64, chance: &mut dyn FnMut() -> f64) -> Option<HillRules> {
        if hills.is_empty() {
            return None;
        }
        let mut rules = HillRules {
            hills: hills.to_vec(),
            at: 0,
            next: 0,
            moves_at: starts_at + HILL_MS,
            shows_next: false,
            holder: None,
            side: None,
            contested: false,
            on: Vec::new(),
            held: 0,
            rival: None,
            events: Vec::new(),
            alone_ms: 0.0,
            bag: Vec::new(),
        };
        rules.at = rules.draw(None, chance);
        rules.next = rules.draw(Some(rules.at), chance);
        Some(rules)
    }

    pub fn hill(&self) -> &Hill {
        &self.hills[self.at]
    }

    /// The next one, while it shows.
    pub fn shown_next(&self) -> Option<&Hill> {
        self.shows_next.then(|| &self.hills[self.next])
    }

    /// Every hill once before any comes twice, and never the same one in a row.
    fn draw(&mut self, not: Option<usize>, chance: &mut dyn FnMut() -> f64) -> usize {
        if !self.bag.iter().any(|i| Some(*i) != not) {
            let from = self.bag.len();
            self.bag.extend(0..self.hills.len());
            let all = &mut self.bag[from..];
            for i in (1..all.len()).rev() {
                let k = (chance() * (i + 1) as f64).floor() as usize;
                all.swap(i, k.min(i));
            }
        }
        let i = self.bag.iter().position(|h| Some(*h) != not).unwrap_or(0);
        self.bag.remove(i)
    }

    pub fn kill(&self, shooter: usize, victim: usize) -> Option<HillKill> {
        if self.on.contains(&victim) {
            Some(HillKill::Clear)
        } else {
            self.on.contains(&shooter).then_some(HillKill::Hold)
        }
    }

    /// After everybody moved. What it brought is in `events`. `scoring`: not while there is nobody to
    /// play against.
    pub fn step(&mut self, now: f64, dt_ms: f64, up: &[Fighter], scoring: bool, chance: &mut dyn FnMut() -> f64) {
        self.events.clear();
        if now >= self.moves_at {
            self.at = self.next;
            self.next = self.draw(Some(self.at), chance);
            self.moves_at = now + HILL_MS;
            self.shows_next = false;
            self.drop_it(false);
            self.on.clear();
            self.events.push(HillEvent::Moved);
        } else if !self.shows_next && now >= self.moves_at - NEXT_MS {
            self.shows_next = true;
            self.events.push(HillEvent::Next);
        }

        let hill = &self.hills[self.at];
        let here = |id: usize| up.iter().find(|f| f.id == id && hill.holds(f.pos));
        let side_of = |id: &usize| here(*id).map(|f| f.side);
        self.on.retain(|id| here(*id).is_some());
        for f in up {
            if hill.holds(f.pos) && !self.on.contains(&f.id) {
                self.on.push(f.id);
            }
        }
        let first = self.on.first().and_then(side_of);
        let Some(side) = first else {
            if let (Some(id), Some(side)) = (self.holder, self.side) {
                self.events.push(HillEvent::Lost { id, side });
            }
            self.drop_it(false);
            return;
        };
        if self.on.iter().any(|id| side_of(id) != first) {
            if !self.contested {
                self.events.push(HillEvent::Contested);
            }
            self.contested = true;
            // Whoever had it keeps what they were at while one of them is still on it. Else the
            // winner of the fight starts from nothing.
            self.holder = self.on.iter().copied().find(|id| self.side.is_some() && side_of(id) == self.side);
            // (As in the web game: with nobody left of those who had it, the first on it is the rival.)
            let had = self.side.filter(|_| self.holder.is_some());
            let rival = self.on.iter().copied().find(|id| had.is_none() || side_of(id) != had);
            if self.holder.is_none() {
                self.drop_it(true);
            }
            self.rival = rival;
            return;
        }
        let id = self.on[0];
        let taken = self.side != Some(side);
        if taken {
            self.alone_ms = 0.0;
            self.held = 0;
        }
        self.side = Some(side);
        self.holder = Some(id);
        self.contested = false;
        self.rival = None;
        if taken {
            self.events.push(HillEvent::Taken { id, side });
        }
        if scoring {
            self.alone_ms += dt_ms;
        }
        while self.alone_ms >= POINT_MS {
            self.alone_ms -= POINT_MS;
            self.held += 1;
            self.events.push(HillEvent::Point { id, side, held: self.held });
        }
    }

    fn drop_it(&mut self, contested: bool) {
        self.holder = None;
        self.side = None;
        self.contested = contested;
        self.rival = None;
        self.alone_ms = 0.0;
        self.held = 0;
    }
}

/// A match for the hill against bots.
#[derive(Clone, Debug)]
pub struct HillMatch {
    pub rules: HillRules,
    pub limit: u32,
    pub teams: bool,
    pub overtime: bool,
    /// Milliseconds since it began.
    pub now: f64,
}

impl HillMatch {
    /// `fighters`: with the player.
    pub fn new(hills: &[Hill], fighters: usize, teams: bool, chance: &mut dyn FnMut() -> f64) -> Option<HillMatch> {
        let rules = HillRules::new(hills, 0.0, chance)?;
        Some(HillMatch { rules, limit: hill_limit(fighters, teams), teams, overtime: false, now: 0.0 })
    }

    /// One tick, after everybody moved. Each `HillEvent::Point` in `rules.events` is one for its `id`.
    pub fn step(&mut self, dt_ms: f64, up: &[Fighter], chance: &mut dyn FnMut() -> f64) {
        self.now += dt_ms;
        self.rules.step(self.now, dt_ms, up, true, chance);
    }

    /// Whether that is the end. The best score, and the best of the others.
    pub fn over(&mut self, best: u32, second: u32) -> bool {
        if best >= self.limit {
            return true;
        }
        if self.now < TIME_MS {
            return false;
        }
        self.overtime = best == second;
        !self.overtime
    }

    pub fn seconds_left(&self) -> f64 {
        max(0.0, ((TIME_MS - self.now) / 1000.0).ceil())
    }
}
