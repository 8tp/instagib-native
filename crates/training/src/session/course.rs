//! The course: gates, falls, and the track of it that a ghost runs.

use ig_sim::maths::round;
use serde::{Deserialize, Serialize};

use super::{Event, Phase, STEP, Session, inside};
use crate::robots::Me;
use crate::tables::tables;

const SAMPLE: f64 = 1.0 / 16.0;
/// Numbers in a track: five minutes. Nobody races against one that took longer.
const MOST: usize = 5 * 60 * 16 * 3;

/// A run to race against: where it was every `step` seconds, x, y, z one after the other, and when it
/// passed each gate.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Ghost {
    pub step: f64,
    pub xyz: Vec<f64>,
    pub splits: Vec<f64>,
}

impl Ghost {
    /// It can be run after: written by us, and by nobody's hand.
    pub fn is_sound(&self) -> bool {
        (1.0 / 64.0..=1.0).contains(&self.step) && self.xyz.len().is_multiple_of(3) && self.xyz.len() <= MOST
    }

    /// Where it is, `i` samples after the start.
    pub fn at(&self, i: usize) -> Option<[f64; 3]> {
        self.xyz.as_chunks::<3>().0.get(i).copied()
    }
}

impl Session {
    pub(super) fn step_course(&mut self, me: &Me) {
        let c = &tables().course;
        if self.phase == Phase::Ready {
            if !inside(me.pos, &c.line, STEP) {
                return;
            }
            self.phase = Phase::Live;
            self.t = 0.0;
            self.events.push(Event::Go);
        }
        if self.t >= self.next_sample {
            self.next_sample += SAMPLE;
            if self.track.len() < MOST {
                self.track.extend(me.pos.map(|v| round(v * 100.0) / 100.0));
            }
        }
        let Some(g) = c.gates.get(self.gate) else {
            if inside(me.pos, &c.finish, STEP) {
                self.end();
            }
            return;
        };
        let last = self.gate == c.gates.len() - 1;
        if inside(me.pos, &g.zone, STEP) && (last || me.on_ground) {
            self.splits.push(self.t);
            self.events.push(Event::Gate(self.gate));
            self.gate += 1;
        } else if me.pos[1] < g.low {
            self.falls += 1;
            self.events.push(Event::Back { pos: g.back, yaw: None });
        }
    }

    pub fn ghost(&self) -> Ghost {
        Ghost { step: SAMPLE, xyz: self.track.clone(), splits: self.splits.clone() }
    }
}
