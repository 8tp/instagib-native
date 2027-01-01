//! Every recording there is, and which of them stand for a sound.

use std::collections::HashMap;
use std::ops::Range;

use ig_pack::{Pack, RoomShape, Sounds};

/// What the game can play. Some sound different on every map's floor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Fire,
    /// Somebody else's.
    FireFar,
    /// The coils until the next shot.
    Hum,
    Ready,
    Hit,
    HitHead,
    Gib,
    GibHead,
    GibFar,
    Death,
    Step,
    Jump,
    /// With a grunt.
    Hup,
    JumpAir,
    Kick,
    LandSoft,
    Land,
    LandHard,
    Dash,
    DashFar,
    Boost,
    BoostFar,
    /// Somebody's rail where it struck: upright things, and floors.
    Wall,
    Floor,
    /// A rail that went close by our head.
    Whip,
    /// A figure for what we did: the second to tenth kill of a chain, a streak of 1 to 5, and the rest.
    Multi(u8),
    Streak(u8),
    Sting(Sting),
    Say(Word),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sting {
    FirstBlood,
    Headshot,
    JumpShot,
    MatchPoint,
    Victory,
    Defeat,
}

/// What the announcer says. Not every pack has all of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    FirstBlood,
    DoubleKill,
    TripleKill,
    QuadKill,
    PentaKill,
    Overload,
    Meltdown,
    Blackout,
    Extinction,
    KillingSpree,
    Rampage,
    Dominating,
    Unstoppable,
    Godlike,
    Headshot,
    JumpShot,
    MatchPoint,
    Overtime,
    Victory,
    Defeat,
}

pub(crate) const SOUNDS: usize = 65;
/// The recordings' names, in the order of [`Sound::index`]. Those with an @ have one for each map.
const NAMES: [&str; SOUNDS] = [
    "fire",
    "fire.far",
    "hum",
    "ready",
    "hit",
    "hit.head",
    "gib",
    "gib.head",
    "gib.far",
    "death",
    "step@",
    "jump@",
    "jump.hup@",
    "jump.air",
    "kick@",
    "land.soft@",
    "land@",
    "land.hard@",
    "dash",
    "dash.far",
    "boost",
    "boost.far",
    "wall@",
    "floor@",
    "whip",
    "multi.2",
    "multi.3",
    "multi.4",
    "multi.5",
    "multi.6",
    "multi.7",
    "multi.8",
    "multi.9",
    "multi.10",
    "streak.1",
    "streak.2",
    "streak.3",
    "streak.4",
    "streak.5",
    "sting.first-blood",
    "sting.headshot",
    "sting.jump-shot",
    "sting.match-point",
    "sting.victory",
    "sting.defeat",
    "say.first-blood",
    "say.double-kill",
    "say.triple-kill",
    "say.quad-kill",
    "say.penta-kill",
    "say.overload",
    "say.meltdown",
    "say.blackout",
    "say.extinction",
    "say.killing-spree",
    "say.rampage",
    "say.dominating",
    "say.unstoppable",
    "say.godlike",
    "say.headshot",
    "say.jump-shot",
    "say.match-point",
    "say.overtime",
    "say.victory",
    "say.defeat",
];

impl Sound {
    pub(crate) fn index(self) -> usize {
        use Sound::*;
        match self {
            Fire => 0,
            FireFar => 1,
            Hum => 2,
            Ready => 3,
            Hit => 4,
            HitHead => 5,
            Gib => 6,
            GibHead => 7,
            GibFar => 8,
            Death => 9,
            Step => 10,
            Jump => 11,
            Hup => 12,
            JumpAir => 13,
            Kick => 14,
            LandSoft => 15,
            Land => 16,
            LandHard => 17,
            Dash => 18,
            DashFar => 19,
            Boost => 20,
            BoostFar => 21,
            Wall => 22,
            Floor => 23,
            Whip => 24,
            Multi(n) => 23 + usize::from(n.clamp(2, 10)),
            Streak(n) => 33 + usize::from(n.clamp(1, 5)),
            Sting(figure) => 39 + figure as usize,
            Say(word) => 45 + word as usize,
        }
    }
}

/// The takes of each sound, for one map.
pub(crate) type Table = [Range<u16>; SOUNDS];

pub(crate) struct Clip {
    /// Its first sample, and how many moments it lasts.
    at: usize,
    pub frames: usize,
    pub stereo: bool,
    pub rate: f32,
    /// Full scale stands for this.
    pub gain: f32,
}

pub struct Bank {
    samples: Vec<i16>,
    pub(crate) clips: Vec<Clip>,
    takes: HashMap<String, Range<u16>>,
    rooms: HashMap<String, RoomShape>,
}

impl Bank {
    /// Without a single sound.
    #[cfg(test)]
    pub(crate) fn silent() -> Bank {
        Bank { samples: Vec::new(), clips: Vec::new(), takes: HashMap::new(), rooms: HashMap::new() }
    }

    pub fn read(pack: &Pack<Sounds>) -> Result<Bank, String> {
        pack.check().map_err(|e| e.to_string())?;
        let mut bank =
            Bank { samples: Vec::new(), clips: Vec::new(), takes: HashMap::new(), rooms: pack.head.rooms.clone() };
        for clip in &pack.head.clips {
            let samples = pack.shorts(clip.data);
            let nth = bank.clips.len() as u16;
            bank.clips.push(Clip {
                at: bank.samples.len(),
                frames: samples.len() / usize::from(clip.channels.max(1)),
                stereo: clip.channels == 2,
                rate: clip.rate as f32,
                gain: clip.peak / 32767.0,
            });
            bank.samples.extend_from_slice(samples);
            bank.takes.entry(clip.name.clone()).or_insert(nth..nth).end = nth + 1;
        }
        let maps: Vec<String> = bank.rooms.keys().cloned().collect();
        for map in &maps {
            let table = bank.table(map);
            let missing = |(i, t): (usize, &Range<u16>)| t.is_empty() && !NAMES[i].starts_with("say.");
            if let Some(i) = table.iter().enumerate().position(missing) {
                return Err(format!("no sound {}{map}", NAMES[i]));
            }
        }
        Ok(bank)
    }

    /// A map without sounds of its own has none that depend on it.
    pub(crate) fn table(&self, map: &str) -> Table {
        std::array::from_fn(|i| {
            let name = NAMES[i];
            let found =
                if name.ends_with('@') { self.takes.get(&format!("{name}{map}")) } else { self.takes.get(name) };
            found.cloned().unwrap_or(0..0)
        })
    }

    pub(crate) fn bed(&self, map: &str) -> Option<u16> {
        self.takes.get(&format!("bed@{map}")).map(|r| r.start)
    }

    pub(crate) fn room(&self, map: &str) -> RoomShape {
        self.rooms.get(map).copied().unwrap_or(RoomShape { seconds: 1.1, predelay: 0.015, damp: 0.45, wet: 0.22 })
    }

    /// One ear's sample, 0 before the beginning and after the end.
    #[inline]
    pub(crate) fn sample(&self, clip: &Clip, i: isize, ear: usize) -> f32 {
        if i < 0 || i as usize >= clip.frames {
            return 0.0;
        }
        let i = i as usize;
        let at = clip.at + if clip.stereo { i * 2 + ear } else { i };
        f32::from(self.samples[at])
    }

    /// Between two samples, a cubic through the four around.
    #[inline]
    pub(crate) fn read_at(&self, clip: &Clip, at: f64, ear: usize) -> f32 {
        let floor = at.floor();
        let (i, t) = (floor as isize, (at - floor) as f32);
        if t == 0.0 {
            return self.sample(clip, i, ear);
        }
        let [a, b, c, d] = [-1, 0, 1, 2].map(|k| self.sample(clip, i + k, ear));
        let slope = [(c - a) * 0.5, (d - b) * 0.5];
        let (t2, t3) = (t * t, t * t * t);
        (2.0 * t3 - 3.0 * t2 + 1.0) * b
            + (t3 - 2.0 * t2 + t) * slope[0]
            + (3.0 * t2 - 2.0 * t3) * c
            + (t3 - t2) * slope[1]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_has_a_name_of_its_own() {
        use Sound::*;
        let all = [
            (Multi(2), "multi.2"),
            (Multi(10), "multi.10"),
            (Streak(1), "streak.1"),
            (Streak(5), "streak.5"),
            (Sting(super::Sting::FirstBlood), "sting.first-blood"),
            (Sting(super::Sting::Defeat), "sting.defeat"),
            (Say(Word::FirstBlood), "say.first-blood"),
            (Say(Word::Headshot), "say.headshot"),
            (Say(Word::Defeat), "say.defeat"),
        ];
        for (sound, name) in all {
            assert_eq!(NAMES[sound.index()], name);
        }
        assert_eq!(NAMES[LandHard.index()], "land.hard@");
        assert_eq!(NAMES[BoostFar.index()], "boost.far");
    }
}
