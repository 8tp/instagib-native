//! The music of the games hall: behind its wall, inside, at a machine, and what some machines play of
//! their own. The second half of `src/game/hub/corner-ears.ts`.

use std::collections::HashMap;

use serde::Deserialize;

use crate::music::Knob;
use crate::speaker::Speaker;

/// A box in the world, by two of its corners.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Block {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl Block {
    /// How far outside of its walls somebody stands.
    fn outside(&self, [x, _, z]: [f32; 3]) -> f32 {
        let way = |v: f32, i: usize| (self.min[i] - v).max(v - self.max[i]).max(0.0);
        way(x, 0).hypot(way(z, 2))
    }
}

/// Where the hall is, and its openings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HallPlace {
    pub room: Block,
    pub shutters: Vec<Block>,
}

/// `HALL` there, which says what each of them is.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Carries {
    far: f32,
    from: f32,
    wall_hz: f32,
    door_hz: f32,
    door: f32,
    wall: f32,
    inside: f32,
    seat: f32,
    pub win: HashMap<String, f32>,
}

/// How loud and how dull it is, and how much is left of the lot's own songs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Heard {
    pub gain: f32,
    pub hz: f32,
    pub songs: f32,
}

impl Carries {
    pub fn inside(&self, at: [f32; 3], hall: &HallPlace) -> bool {
        hall.room.outside(at) == 0.0
    }

    pub fn heard(&self, at: [f32; 3], hall: &HallPlace, seated: bool) -> Heard {
        let off = if seated { 0.0 } else { hall.room.outside(at) };
        if off == 0.0 {
            return Heard { gain: if seated { self.seat } else { self.inside }, hz: 20_000.0, songs: 0.0 };
        }
        // 0 in an opening, 1 far enough from all of them.
        let door = hall.shutters.iter().map(|s| s.outside(at)).fold(self.door, f32::min) / self.door;
        Heard {
            gain: (self.inside + (self.wall - self.inside) * door) * (1.0 - off / self.from).max(0.0),
            hz: self.door_hz * (self.wall_hz / self.door_hz).powf(door),
            songs: ((off - self.from) / (self.far - self.from)).clamp(0.0, 1.0),
        }
    }
}

const SHIFT: &str = "night-shift";
/// The jackpot's band, to the bar line after its last chord.
pub(super) const BAND: f64 = 11.25;

#[derive(Default)]
pub(super) struct Hall {
    heard: Option<Heard>,
    /// What is to play, what does, and on which deck.
    wants: Option<String>,
    plays: Option<String>,
    deck: usize,
    /// No music until then.
    quiet: f64,
    /// It makes room for something until then.
    room: f64,
    /// The music's volume, 0 for none in here.
    volume: f32,
    /// A deck that goes.
    due: Option<(usize, f64)>,
}

impl Hall {
    /// How much is left of the lot's own songs: never both.
    pub fn songs(&self, now: f64) -> f32 {
        let here = self.plays.is_some() || now < self.quiet;
        self.heard.filter(|_| here).map_or(1.0, |h| (h.songs * 10.0).round() / 10.0)
    }

    pub fn volume(&mut self, volume: f32) {
        self.volume = volume;
    }

    /// Where we stand. None: we left, or the hall is shut.
    pub fn step(&mut self, speaker: &mut Speaker, heard: Option<Heard>, now: f64) {
        let out = heard.is_none();
        self.heard = heard.filter(|h| h.songs < 1.0);
        let Heard { gain, hz, .. } = self.heard.unwrap_or(Heard { gain: 0.0, hz: 250.0, songs: 1.0 });
        speaker.hall.glide(Knob::Level, self.volume * gain, 0.15, 0.15);
        speaker.hall.glide(Knob::Hz, hz, 0.12, 0.12);
        if self.room > 0.0 && now >= self.room {
            self.room = 0.0;
            speaker.hall.turn(Knob::Share, 1.0, 0.5);
        }
        if let Some((deck, _)) = self.due.take_if(|(_, at)| *at <= now) {
            speaker.hall.drop(deck);
        }
        if self.heard.is_some() {
            self.wants.get_or_insert_with(|| SHIFT.into());
            self.follow(speaker, 1.2, now);
        } else if out && self.wants.take().is_some() {
            self.stop(speaker, 0.6, now);
        }
        speaker.hall.tend();
    }

    /// A machine's own from now on. None: the hall's again.
    pub fn film(&mut self, speaker: &mut Speaker, name: Option<&str>, now: f64) {
        self.wants = Some(name.map_or(SHIFT.into(), |n| format!("film-{n}")));
        if self.heard.is_some() {
            self.follow(speaker, if name.is_some() { 0.02 } else { 1.2 }, now);
        }
    }

    /// The tune that is wanted plays, unless it has to be quiet.
    fn follow(&mut self, speaker: &mut Speaker, fade: f32, now: f64) {
        let Some(wants) = self.wants.clone() else { return };
        if self.plays.as_ref() == Some(&wants) || now < self.quiet || self.volume <= 0.0 {
            return;
        }
        let book = speaker.book();
        let (Some(long), Some(folder)) = (book.corner.tunes.get(&wants), speaker.folder("corner/music")) else {
            return;
        };
        self.stop(speaker, if wants == SHIFT { 0.8 } else { 0.4 }, now);
        self.deck = 1 - self.deck;
        if self.due.is_some_and(|(deck, _)| deck == self.deck) {
            self.due = None;
        }
        let hall = &mut speaker.hall;
        hall.at(folder);
        hall.load(self.deck, &wants, 0.0, Some(*long));
        hall.fade(self.deck, 1.0, fade);
        hall.play(self.deck);
        self.plays = Some(wants);
    }

    fn stop(&mut self, speaker: &mut Speaker, seconds: f32, now: f64) {
        if self.plays.take().is_some() {
            speaker.hall.fade(self.deck, 0.0, seconds);
            self.due = Some((self.deck, now + f64::from(seconds)));
        }
    }

    /// Like a hand on the record, and nothing more until then.
    pub fn hush(&mut self, speaker: &mut Speaker, until: f64, now: f64) {
        self.stop(speaker, 0.05, now);
        self.quiet = until;
    }

    /// Whoever stood up does not wait for the end of it.
    pub fn sooner(&mut self, until: f64) {
        self.quiet = self.quiet.min(until);
    }

    pub fn make_room(&mut self, speaker: &mut Speaker, share: f32, seconds: f32, now: f64) {
        speaker.hall.turn(Knob::Share, share, 0.04);
        self.room = now + f64::from(seconds);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn behind_the_wall_only_its_bass_and_at_the_door_all_of_it() {
        let carries = Carries {
            far: 15.0,
            from: 9.0,
            wall_hz: 250.0,
            door_hz: 8000.0,
            door: 5.0,
            wall: 0.2,
            inside: 0.126,
            seat: 0.2,
            win: HashMap::new(),
        };
        let block = |x: [f32; 2], z: [f32; 2]| Block { min: [x[0], 0.0, z[0]], max: [x[1], 4.0, z[1]] };
        let hall = HallPlace { room: block([0.0, 20.0], [0.0, 10.0]), shutters: vec![block([-0.2, 0.0], [4.0, 6.0])] };
        let at = |x: f32, z: f32| carries.heard([x, 1.6, z], &hall, false);
        assert_eq!(at(5.0, 5.0), Heard { gain: 0.126, hz: 20_000.0, songs: 0.0 });
        assert_eq!(carries.heard([-30.0, 1.6, 5.0], &hall, true).gain, 0.2);
        let (door, wall) = (at(-0.3, 5.0), at(10.0, -0.3));
        assert!(door.hz > 7000.0 && wall.hz < 251.0 && wall.gain > door.gain, "{door:?} {wall:?}");
        assert!(at(-9.5, 5.0).gain == 0.0 && at(-9.5, 5.0).songs > 0.0 && at(-16.0, 5.0).songs == 1.0);
    }
}
