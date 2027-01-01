//! What a match sounds like. It listens to the same news as the picture. The levels are those of
//! the web game (`src/game/sfx/engine.ts` and where `game.ts` calls it).

use std::collections::HashMap;

use ig_audio::{Far, Play, Pool, Sound, Speaker, Sting, Word};
use ig_sim::Vec3;

use crate::play::{Game, Leap, News, Who};
use crate::settings::Settings;
use crate::steps::{Move, Steps};

/// How much of a sound the room gives back.
const LITTLE: f32 = 0.08;
const SOME: f32 = 0.2;

const RAIL: Far = Far { near: 6.0, falls: 0.85, ends: 140.0 };
const GIB: Far = Far { near: 5.0, falls: 1.2, ends: 70.0 };
const WALL: Far = Far { near: 5.0, falls: 1.2, ends: 70.0 };
const WHIP: Far = Far { near: 3.0, falls: 1.0, ends: 12.0 };
const STEP: Far = Far { near: 2.5, falls: 1.5, ends: 30.0 };
const MOVE: Far = Far { near: 3.0, falls: 1.3, ends: 45.0 };

/// Somebody else's rail that goes by this close to our head whips past it.
const NEAR_MISS: f32 = 1.5;
/// Grunts are this far apart, ours and all the others'.
const OUR_HUP: f32 = 1.6;
const THEIR_HUP: f32 = 0.6;
/// The announcer has the word for about this long.
const LINE: f32 = 1.4;

pub struct Ears {
    speaker: Speaker,
    /// Where we hear from.
    at: [f32; 3],
    tracks: HashMap<Who, (Steps, bool)>,
    foot: f32,
    hup: [f32; 2],
    /// Seconds since a shot of ours that seemed to hit, and ticked.
    foretold: Option<f32>,
    loading: bool,
    announcer: bool,
}

fn small(v: Vec3) -> [f32; 3] {
    v.map(|v| v as f32)
}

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

/// Where a rail was nearest to our head, if it came close and did not hit it. One that started
/// beside us, or stopped before us, doesn't pass.
fn passes(from: [f32; 3], to: [f32; 3], head: [f32; 3]) -> Option<[f32; 3]> {
    let sub = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] { std::array::from_fn(|i| a[i] - b[i]) };
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let way = sub(to, from);
    let far = dot(way, way).sqrt();
    let along = dot(sub(head, from), way) / far.max(1e-3);
    if along < 1.0 || along > far {
        return None;
    }
    let at: [f32; 3] = std::array::from_fn(|i| from[i] + way[i] * along / far);
    let off = sub(at, head);
    (dot(off, off).sqrt() < NEAR_MISS).then_some(at)
}

impl Ears {
    /// A sound of a page, by the web game's name for it. Those that are not recorded here are silent.
    pub fn page(&mut self, _name: &str, _detail: f32) {}

    pub fn new(speaker: Speaker, settings: &Settings) -> Ears {
        let (tracks, announcer) = (HashMap::new(), true);
        let at = [0.0; 3];
        let mut ears =
            Ears { speaker, at, tracks, foot: 1.0, hup: [9.0; 2], foretold: None, loading: false, announcer };
        ears.settings(settings);
        ears
    }

    pub fn settings(&mut self, s: &Settings) {
        self.speaker.volume(s.volume as f32, s.effects as f32, s.announcer as f32);
        self.announcer = s.announcer > 0.0;
    }

    /// Another match, perhaps on another map, or none.
    pub fn enter(&mut self, game: Option<&Game>) {
        self.speaker.map(game.map_or("", |g| &g.world.map.head.id));
        self.speaker.stop(Sound::Hum);
        self.tracks.clear();
        (self.loading, self.foretold) = (false, None);
    }

    fn ours(&mut self, sound: Sound, gain: f32, echo: f32, pool: Pool) {
        self.speaker.play(sound, Play { gain, echo, pool, ..Play::default() });
    }

    fn there(&mut self, sound: Sound, at: [f32; 3], gain: f32, (far, echo): (Far, f32), pool: Pool) {
        self.speaker.play(sound, Play { gain, echo, at: Some((at, far)), pool, ..Play::default() });
    }

    pub fn news(&mut self, news: &News) {
        match news {
            News::Shot { by: Who::Me, .. } => {
                self.ours(Sound::Fire, 0.55, SOME, Pool::Own);
                self.speaker.stop(Sound::Hum);
                self.ours(Sound::Hum, 1.0, 0.0, Pool::Hud);
                self.loading = true;
            }
            News::Shot { from, to, normal, .. } => {
                let (from, to) = (small(*from), small(*to));
                self.there(Sound::FireFar, from, 0.25, (RAIL, 0.38), Pool::Rail);
                if let Some(n) = normal {
                    let what = if n[1].abs() > 0.5 { Sound::Floor } else { Sound::Wall };
                    self.there(what, to, 0.45, (WALL, 0.3), Pool::Impact);
                }
                if let Some(at) = passes(from, to, self.at) {
                    self.there(Sound::Whip, at, 0.6, (WHIP, 0.05), Pool::Impact);
                }
            }
            News::Hit { headshot } => {
                // Only that: whether somebody died the server says, and then it sounds like it.
                self.tick(*headshot);
                self.foretold = Some(0.0);
            }
            News::Kill { victim: Who::Me, .. } => {
                self.speaker.stop(Sound::Hum);
                self.loading = false;
                self.ours(Sound::Death, 0.44, 0.0, Pool::Blow);
                self.speaker.drop_all(true);
            }
            News::Kill { killer: Who::Me, headshot, .. } => {
                let burst = if *headshot { Sound::GibHead } else { Sound::Gib };
                self.ours(burst, 0.7, LITTLE, Pool::Own);
                if self.foretold.is_none() {
                    self.tick(*headshot);
                }
            }
            News::Kill { at, .. } => {
                let at = [at[0], at[1] + 0.9, at[2]];
                self.there(Sound::GibFar, small(at), 0.6, (GIB, 0.3), Pool::Impact);
            }
            News::Medal(medal, chain) => {
                self.ours(medal.sting(*chain), 1.0, 0.0, Pool::Hud);
                self.say(medal.said());
            }
            News::Point => {
                self.ours(Sound::Sting(Sting::MatchPoint), 1.0, 0.0, Pool::Hud);
                self.say(Word::MatchPoint);
            }
            News::Over { won } => {
                let (figure, word) = if *won { (Sting::Victory, Word::Victory) } else { (Sting::Defeat, Word::Defeat) };
                self.ours(Sound::Sting(figure), 1.0, 0.0, Pool::Hud);
                self.say(word);
            }
            News::Respawned => self.speaker.drop_all(false),
            News::Jumped(leap) => {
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
            News::Boosted(_) => self.ours(Sound::Boost, 0.42, SOME, Pool::Body),
            News::Landed(speed) if *speed >= 2.5 => {
                let hard = hardness(*speed);
                let echo = if hard > 0.5 { SOME } else { LITTLE };
                self.ours(landing(*speed), 0.28 + 0.22 * hard, echo, Pool::Body);
            }
            News::Dashed { right, .. } => {
                let side = 0.5 * right.clamp(-1.0, 1.0) as f32;
                let how = Play { gain: 0.4, echo: LITTLE, side, pool: Pool::Body, ..Play::default() };
                self.speaker.play(Sound::Dash, how);
            }
            News::Stepped(speed) => {
                self.foot = -self.foot;
                let gain = 0.113 * (0.75 + 0.25 * (*speed as f32 / 10.0).min(1.0));
                let how = Play { gain, echo: LITTLE, side: 0.12 * self.foot, pool: Pool::Body, ..Play::default() };
                self.speaker.play(Sound::Step, how);
            }
            News::Map => self.speaker.drop_all(false),
            News::Landed(_) | News::Chat { .. } | News::Said(_) | News::Paid(_) | News::Refused(_) => {}
        }
    }

    /// Not without the announcer, nor when this one never learned the word.
    fn say(&mut self, word: Word) {
        let line = Sound::Say(word);
        if self.announcer && self.speaker.has(line) {
            self.ours(line, 1.0, 0.0, Pool::Voice);
            self.speaker.duck(LINE);
        }
    }

    fn tick(&mut self, headshot: bool) {
        self.ours(if headshot { Sound::HitHead } else { Sound::Hit }, 0.5, 0.0, Pool::Hud);
    }

    /// Once a frame, after the match. `from`: where the camera is, and which way it looks.
    pub fn step(&mut self, game: &Game, dt: f32, (eye, yaw): ([f32; 3], f32)) {
        self.speaker.listen(eye, yaw);
        self.at = eye;
        self.hup = self.hup.map(|h| h + dt);
        self.foretold = self.foretold.map(|t| t + dt).filter(|t| *t < 1.0);
        if self.loading && game.reload <= 0.0 {
            self.loading = false;
            self.ours(Sound::Ready, 0.6, 0.0, Pool::Hud);
        }
        for (_, seen) in self.tracks.values_mut() {
            *seen = false;
        }
        let mut heard = Vec::new();
        for p in game.people() {
            let (steps, seen) = self.tracks.entry(p.who).or_insert((Steps::new(p.feet), true));
            *seen = true;
            steps.see(p.feet, f64::from(dt), |what, speed| heard.push((what, speed, small(p.feet))));
        }
        self.tracks.retain(|_, (_, seen)| *seen);
        for (what, speed, at) in heard {
            self.moved(what, speed, at);
        }
    }

    fn moved(&mut self, what: Move, speed: f64, at: [f32; 3]) {
        let (sound, gain) = match what {
            Move::Step => (Sound::Step, 0.13 * (0.75 + 0.25 * (speed as f32 / 10.0).min(1.0))),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_rail_that_goes_by_whips() {
        let head = [0.0, 1.6, 0.0];
        assert_eq!(passes([10.0, 1.6, 1.0], [-20.0, 1.6, 1.0], head), Some([0.0, 1.6, 1.0]));
        assert!(passes([10.0, 1.6, 2.0], [-20.0, 1.6, 2.0], head).is_none(), "too far beside");
        assert!(passes([10.0, 1.6, 1.0], [3.0, 1.6, 1.0], head).is_none(), "a wall was before us");
        assert!(passes([0.5, 1.6, 1.0], [-20.0, 1.6, 1.0], head).is_none(), "it began here");
    }
}
