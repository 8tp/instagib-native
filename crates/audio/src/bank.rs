//! Every recording there is, and which of them stand for a sound.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use ig_pack::{Pack, RoomShape};

use crate::book::{Book, Head};
use crate::clip::Clip;
use crate::ground::Place;

/// What the game can play. Some sound different on every floor.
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
    /// Two others the player can have instead.
    Bell,
    BellHead,
    Knock,
    KnockHead,
    Gib,
    GibHead,
    GibFar,
    Death,
    /// Under water.
    DeathWet,
    /// Our robot bursting before the camera.
    Burst,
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
    /// Somebody's rail where it struck.
    Wall(Stuff),
    /// A rail that went close by our head.
    Whip,
    /// A figure for what we did: the second to tenth kill of a chain, a streak of 1 to 5, and the rest.
    Multi(u8),
    Streak(u8),
    Sting(Sting),
}

/// What something is made of, in the order of the maps' own numbers for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stuff {
    #[default]
    Stone,
    Tile,
    Wood,
    Metal,
    Soft,
    Grass,
}

impl Stuff {
    pub fn of(number: u32) -> Stuff {
        use Stuff::*;
        [Stone, Tile, Wood, Metal, Soft, Grass].get(number as usize).copied().unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sting {
    FirstBlood,
    Headshot,
    JumpShot,
    MatchPoint,
    Victory,
    Defeat,
    Comeback,
    Objective,
    Reward,
}

pub(crate) const SOUNDS: usize = 58;
/// The recordings' names, in the order of [`Sound::index`]. Those with an @ have one for each floor.
const NAMES: [&str; SOUNDS] = [
    "fire",
    "fire.far",
    "hum",
    "ready",
    "hit",
    "hit.head",
    "hit.bell",
    "hit.bell.head",
    "hit.knock",
    "hit.knock.head",
    "gib",
    "gib.head",
    "gib.far",
    "death",
    "death.wet",
    "burst",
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
    "wall.stone",
    "wall.tile",
    "wall.wood",
    "wall.metal",
    "wall.soft",
    "wall.grass",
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
    "sting.comeback",
    "sting.objective",
    "sting.reward",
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
            Bell => 6,
            BellHead => 7,
            Knock => 8,
            KnockHead => 9,
            Gib => 10,
            GibHead => 11,
            GibFar => 12,
            Death => 13,
            DeathWet => 14,
            Burst => 15,
            Step => 16,
            Jump => 17,
            Hup => 18,
            JumpAir => 19,
            Kick => 20,
            LandSoft => 21,
            Land => 22,
            LandHard => 23,
            Dash => 24,
            DashFar => 25,
            Boost => 26,
            BoostFar => 27,
            Wall(stuff) => 28 + stuff as usize,
            Whip => 34,
            Multi(n) => 33 + usize::from(n.clamp(2, 10)),
            Streak(n) => 43 + usize::from(n.clamp(1, 5)),
            Sting(figure) => 49 + figure as usize,
        }
    }
}

/// The takes of each sound, on one floor.
pub(crate) type Table = [Range<u16>; SOUNDS];

pub struct Bank {
    pub(crate) clips: Vec<Arc<Clip>>,
    takes: HashMap<String, Range<u16>>,
    rooms: HashMap<String, RoomShape>,
    pub(crate) book: Arc<Book>,
}

impl Bank {
    /// Without a single sound.
    #[cfg(test)]
    pub(crate) fn silent() -> Bank {
        Bank { clips: Vec::new(), takes: HashMap::new(), rooms: HashMap::new(), book: Arc::default() }
    }

    pub fn read(pack: &Pack<Head>) -> Result<Bank, String> {
        let head = &pack.head;
        if head.clips.len() >= usize::from(u16::MAX) / 2 {
            return Err("more sounds than there are numbers for".into());
        }
        let book: Book = match head.book {
            Some(part) if pack.holds(part) => serde_json::from_slice(pack.bytes(part)).map_err(|e| e.to_string())?,
            _ => Book::default(),
        };
        if head.book.is_some() && !book.skull.is_whole() {
            return Err("nothing to tell directions with".into());
        }
        let mut bank =
            Bank { clips: Vec::new(), takes: HashMap::new(), rooms: head.rooms.clone(), book: Arc::new(book) };
        for clip in &head.clips {
            let fits = (1..=2).contains(&clip.channels) && (8_000..=192_000).contains(&clip.rate);
            if !fits || !clip.peak.is_finite() || !pack.holds(clip.data) {
                return Err(format!("{}: not a sound", clip.name));
            }
            let samples = pack.shorts(clip.data);
            let nth = bank.clips.len() as u16;
            bank.clips.push(Arc::new(Clip::new(samples, clip.channels == 2, clip.rate, clip.peak)));
            bank.takes.entry(clip.name.clone()).or_insert(nth..nth).end = nth + 1;
        }
        for ground in bank.book.maps.values().flat_map(|place| &place.grounds) {
            if let Some(i) = bank.table(ground).iter().position(|t| t.is_empty()) {
                return Err(format!("no sound {}{ground}", NAMES[i]));
            }
        }
        Ok(bank)
    }

    /// The takes of a sound by its name in the pack. None if there is none.
    pub(crate) fn named(&self, name: &str) -> Option<Range<u16>> {
        self.takes.get(name).cloned()
    }

    /// The sounds on a floor. One nobody knows has none that depend on it.
    pub(crate) fn table(&self, ground: &str) -> Table {
        std::array::from_fn(|i| {
            let name = NAMES[i];
            let found =
                if name.ends_with('@') { self.takes.get(&format!("{name}{ground}")) } else { self.takes.get(name) };
            found.cloned().unwrap_or(0..0)
        })
    }

    /// How a map sounds. Those without sounds of their own share one.
    pub(crate) fn place(&self, map: &str) -> Place {
        let maps = &self.book.maps;
        maps.get(map).or_else(|| maps.get("")).cloned().unwrap_or_default()
    }

    pub(crate) fn bed(&self, name: &str) -> Option<u16> {
        self.takes.get(&format!("bed@{name}")).map(|r| r.start)
    }

    pub(crate) fn room(&self, map: &str) -> RoomShape {
        let any = || RoomShape { seconds: 1.1, predelay: 0.015, damp: 0.45, wet: 0.22 };
        self.rooms.get(map).or_else(|| self.rooms.get("")).copied().unwrap_or_else(any)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_has_a_name_of_its_own() {
        use Sound::*;
        let all = [
            (KnockHead, "hit.knock.head"),
            (Burst, "burst"),
            (Wall(Stuff::Stone), "wall.stone"),
            (Wall(Stuff::Grass), "wall.grass"),
            (Whip, "whip"),
            (Multi(2), "multi.2"),
            (Multi(10), "multi.10"),
            (Streak(1), "streak.1"),
            (Streak(5), "streak.5"),
            (Sting(super::Sting::FirstBlood), "sting.first-blood"),
            (Sting(super::Sting::Defeat), "sting.defeat"),
            (Sting(super::Sting::Reward), "sting.reward"),
        ];
        for (sound, name) in all {
            assert_eq!(NAMES[sound.index()], name);
        }
        assert_eq!(NAMES[LandHard.index()], "land.hard@");
        assert_eq!(NAMES[BoostFar.index()], "boost.far");
    }
}
