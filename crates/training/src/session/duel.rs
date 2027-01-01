//! Against one of the real bots, in the pit: `ig_bots` as the web's `BotBrain`.

use ig_bots::{Brain, Target, World};
use ig_sim::Vec3;
use ig_sim::maths::hypot;

use super::{Event, Phase, Session, Who, inside, to_middle};
use crate::places::Places;
use crate::robots::{Me, sees};
use crate::tables::{Drill, Mark, Rule, tables};

const DUEL_TO: u32 = 5;
/// Seconds until somebody shot in a duel is back.
const OUT: f64 = 1.0;
/// Their numbers among the fighters.
pub(super) const YOU: usize = 0;
const BOT: usize = 1;

/// How good the bot of a level from 1 to 10 is.
pub fn duel_skill(level: u32) -> f64 {
    let levels = &tables().levels;
    levels[(level.max(1) as usize).min(levels.len()) - 1]
}

impl Session {
    /// The bot walks into the pit.
    pub(super) fn meet(&mut self, level: u32, at: Vec3) {
        let places = self.places.clone();
        let chance = &mut || self.dice.roll();
        let mut brain = Brain::new(BOT, at, duel_skill(level), chance);
        brain.respawn(at, &places.pit, chance);
        self.brain = Some(brain);
        self.events.push(Event::Spawn(Who::Duel));
    }

    fn far_from(&mut self, p: Vec3, places: &Places) -> Mark {
        let far = |s: &Mark| {
            let seen = if sees(&places.pit.boxes, p, s.at) { 25.0 } else { 0.0 };
            hypot(s.at[0] - p[0], s.at[2] - p[2]) - seen
        };
        let mut list: Vec<(Mark, f64)> = tables().duel.spawns.iter().map(|s| (*s, far(s))).collect();
        list.sort_by(|a, b| b.1.total_cmp(&a.1));
        self.dice.pick(&list[..3]).0
    }

    pub(super) fn step_duel(&mut self, dt: f64, me: &Me, places: &Places) {
        let Some(mut brain) = self.brain.take() else { return };
        let another = self.fight(&mut brain, dt, me, places);
        if !another {
            self.brain = Some(brain);
        }
    }

    /// True: another bot has taken its place.
    fn fight(&mut self, brain: &mut Brain, dt: f64, me: &Me, places: &Places) -> bool {
        if self.phase == Phase::Ready {
            brain.freeze();
            return false;
        }
        if self.down > 0.0 {
            self.down -= dt;
            if self.down <= 0.0 {
                let at = self.far_from(brain.pos, places).at;
                self.safe = 0.8;
                self.events.push(Event::Back { pos: at, yaw: Some(to_middle(at)) });
                return false;
            }
        }
        if self.brain_back > 0.0 {
            self.brain_back -= dt;
            if self.brain_back <= 0.0 {
                let at = self.far_from(me.pos, places).at;
                if self.rule == Some(Rule::Climb) {
                    self.meet(self.level + self.score, at);
                    return true;
                }
                brain.respawn(at, &places.pit, &mut || self.dice.roll());
                self.events.push(Event::Spawn(Who::Duel));
            }
        }
        if self.brain_back > 0.0 {
            return false;
        }
        let up = self.down <= 0.0;
        if up && !inside(me.pos, &tables().duel.area, 1.0) {
            let pos = self.far_from(brain.pos, places).at;
            self.events.push(Event::Back { pos, yaw: None });
        }
        let you = [Target { id: YOU, pos: me.pos, team: None, invuln: self.safe > 0.0 }];
        let there = if up { &you[..] } else { &[] };
        let world = World::new(&places.pit, &places.nav, 0.0);
        let Some(shot) = brain.tick(dt, &world, there, None, &mut || self.dice.roll()) else { return false };
        let safe = self.down > 0.0 || self.safe > 0.0;
        let body = if safe { [0.0, -99.0, 0.0] } else { me.pos };
        if self.beam(Who::Duel, shot.from, shot.dir, body, false, &places.pit.boxes) {
            self.duel[1] += 1;
            self.lost += 1;
            self.down = OUT;
            let over = if self.rule.is_some() { self.lives() == Some(0) } else { self.duel[1] >= DUEL_TO };
            if self.id == Some(Drill::Duel) && over {
                self.end();
            }
        }
        false
    }

    /// We shot the bot.
    pub(super) fn beat(&mut self) {
        self.duel[0] += 1;
        self.brain_back = OUT;
        if self.id == Some(Drill::Duel) && self.rule.is_none() && self.duel[0] >= DUEL_TO {
            self.end();
        }
    }
}
