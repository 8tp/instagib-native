//! What bodies sound like that run, jump and land: our own, and everybody else's where they are.
//! `localMove` and `remoteMove` of the web's engine.

use ig_audio::{Far, Play, Pool, Sound};

use super::{Ears, LITTLE, SOME};
use crate::play::Leap;
use crate::steps::Move;

const STEP: Far = Far { near: 2.5, falls: 1.5, ends: 30.0 };
const MOVE: Far = Far { near: 3.0, falls: 1.3, ends: 45.0 };

/// Grunts are this far apart, ours and all the others'.
const OUR_HUP: f32 = 1.6;
const THEIR_HUP: f32 = 0.6;

/// 0 for a soft landing, 1 for one from high up.
fn hardness(speed: f64) -> f32 {
    ((speed - 3.0) / 17.0).clamp(0.0, 1.0) as f32
}

fn landing(speed: f64) -> Sound {
    match speed {
        ..7.0 => Sound::LandSoft,
        7.0..14.0 => Sound::Land,
        _ => Sound::LandHard,
    }
}

/// How loud a step is at this speed, of the loudest.
fn pace(speed: f64) -> f32 {
    0.75 + 0.25 * (speed as f32 / 10.0).min(1.0)
}

impl Ears {
    pub(super) fn jumped(&mut self, leap: Leap) {
        let (sound, gain) = match leap {
            Leap::Ground if self.hup[0] >= OUR_HUP => {
                self.hup[0] = 0.0;
                (Sound::Hup, 0.42)
            }
            Leap::Ground => (Sound::Jump, 0.42),
            Leap::Air => (Sound::JumpAir, 0.36),
            Leap::Wall => (Sound::Kick, 0.4),
        };
        self.ours(sound, gain, LITTLE, Pool::Body);
    }

    pub(super) fn landed(&mut self, speed: f64) {
        if speed < 2.5 {
            return;
        }
        let hard = hardness(speed);
        self.ours(landing(speed), 0.28 + 0.22 * hard, if hard > 0.5 { SOME } else { LITTLE }, Pool::Body);
    }

    /// `right`: -1 to the left, 1 to the right.
    pub(super) fn dashed(&mut self, right: f64) {
        let side = 0.5 * right.clamp(-1.0, 1.0) as f32;
        let how = Play { gain: 0.4, echo: LITTLE, side, pool: Pool::Body, ..Play::default() };
        self.speaker.play(Sound::Dash, how);
    }

    pub(super) fn stepped(&mut self, speed: f64) {
        self.foot = -self.foot;
        let how = Play {
            gain: 0.113 * pace(speed),
            echo: LITTLE,
            side: 0.12 * self.foot,
            pool: Pool::Body,
            ..Play::default()
        };
        self.speaker.play(Sound::Step, how);
    }

    pub(super) fn boosted(&mut self) {
        self.ours(Sound::Boost, 0.42, SOME, Pool::Body);
    }

    /// Whoever a replay is about moves as we do.
    pub(super) fn moves(&mut self, what: Move, speed: f64) {
        match what {
            Move::Step => self.stepped(speed),
            Move::Jump => self.jumped(Leap::Ground),
            Move::AirJump => self.jumped(Leap::Air),
            Move::Land => self.landed(speed),
            Move::Dash => self.dashed(0.0),
            Move::Boost => self.boosted(),
        }
    }

    /// Somebody else.
    pub(super) fn moved(&mut self, what: Move, speed: f64, at: [f32; 3]) {
        let (sound, gain) = match what {
            Move::Step => (Sound::Step, 0.13 * pace(speed)),
            Move::Jump if self.hup[1] >= THEIR_HUP => {
                self.hup[1] = 0.0;
                (Sound::Hup, 0.36)
            }
            Move::Jump => (Sound::Jump, 0.36),
            Move::AirJump => (Sound::JumpAir, 0.32),
            Move::Land if speed < 3.0 => return,
            Move::Land => (landing(speed), 0.2 + 0.16 * hardness(speed)),
            Move::Dash => (Sound::DashFar, 0.34),
            Move::Boost => (Sound::BoostFar, 0.45),
        };
        let how = if what == Move::Step { (STEP, 0.08) } else { (MOVE, 0.15) };
        self.there(sound, at, gain, how, Pool::Others);
    }
}
