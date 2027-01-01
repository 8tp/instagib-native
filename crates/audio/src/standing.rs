//! What holds until it is changed: unlike a sound, none of it may get lost when the queue is full or
//! no device is open. The mixer looks at the whole of it with every buffer.

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use crate::speaker::{Far, Play};
use crate::voice::{Listener, Pool};

const NONE: u32 = u32::MAX;

/// A sound that goes round until it is let go. One of each kind at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// The bar that fills, on a page.
    Bar,
    /// The reels of the machine we sit at, and the coins of a jackpot.
    Reels,
    Coins,
    /// A pump in the world.
    Pump,
    /// Under water.
    Under,
}

pub(crate) const HOLDS: usize = 5;

impl Hold {
    pub(crate) const ALL: [Hold; HOLDS] = [Hold::Bar, Hold::Reels, Hold::Coins, Hold::Pump, Hold::Under];

    fn pool(self) -> Pool {
        match self {
            Hold::Bar => Pool::Page,
            Hold::Reels | Hold::Coins => Pool::Corner,
            Hold::Pump => Pool::Others,
            Hold::Under => Pool::Air,
        }
    }

    /// Seconds until it is mostly there, and mostly gone.
    pub(crate) fn comes(self) -> f32 {
        match self {
            Hold::Bar | Hold::Reels => 0.02,
            Hold::Coins => 0.01,
            Hold::Pump | Hold::Under => 0.1,
        }
    }

    pub(crate) fn leaves(self) -> f32 {
        match self {
            Hold::Bar => 0.025,
            Hold::Reels => 0.017,
            Hold::Coins | Hold::Under => 0.083,
            Hold::Pump => 0.13,
        }
    }

    /// Seconds at either end of its recording that are left out. The others have no seam as they are.
    pub(crate) fn ends(self) -> f32 {
        if matches!(self, Hold::Reels | Hold::Coins) { 0.1 } else { 0.0 }
    }

    /// Seconds until it begins.
    fn after(self) -> f32 {
        match self {
            Hold::Reels => 0.08,
            Hold::Coins => 0.25,
            _ => 0.0,
        }
    }
}

/// How something is held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Held {
    pub clip: u16,
    pub gain: f32,
    pub speed: f32,
    pub side: f32,
    pub echo: f32,
    pub at: Option<([f32; 3], Far)>,
}

impl Held {
    pub fn how(&self, kind: Hold) -> Play {
        let Held { gain, side, echo, at, .. } = *self;
        Play { gain, echo, side, at, pool: kind.pool(), after: kind.after(), speed: self.speed, from: 0.0 }
    }
}

pub(crate) struct Standing {
    /// Everything, the game, the announcer.
    volume: [AtomicU32; 3],
    /// Where we hear from, and the way we look. Each number may be a picture newer than the others.
    ears: [AtomicU32; 4],
    /// The clip that is heard when nothing happens, `NONE` for none.
    bed: AtomicU32,
    /// Seconds until it is all there.
    bed_comes: AtomicU32,
    /// How much of the second echo is heard instead of the first.
    far: AtomicU32,
    /// Odd while everything has fallen away, and another number each time it does.
    drop: AtomicU32,
    /// How much of it falls away, 1 being nearly all.
    drop_by: AtomicU32,
    /// How often the device has asked for more.
    beats: AtomicU32,
    /// 1 while our head is under water.
    under: AtomicU32,
    /// The same for a replay; the seconds it comes in, and how fast it runs.
    replay: [AtomicU32; 3],
    /// For each kind: the clip, then the numbers of [`Held`].
    holds: [[AtomicU32; 11]; HOLDS],
}

fn put<const N: usize>(to: &[AtomicU32; N], from: [f32; N]) {
    for (to, from) in to.iter().zip(from) {
        to.store(from.to_bits(), Relaxed);
    }
}

fn get<const N: usize>(from: &[AtomicU32; N]) -> [f32; N] {
    from.each_ref().map(|v| f32::from_bits(v.load(Relaxed)))
}

impl Standing {
    pub fn new() -> Standing {
        let standing = Standing {
            volume: [0.0f32, 1.0, 1.0].map(|v| AtomicU32::new(v.to_bits())),
            ears: std::array::from_fn(|_| AtomicU32::new(0)),
            bed: AtomicU32::new(NONE),
            bed_comes: AtomicU32::new(2.5f32.to_bits()),
            far: AtomicU32::new(0),
            drop: AtomicU32::new(0),
            drop_by: AtomicU32::new(1.0f32.to_bits()),
            beats: AtomicU32::new(0),
            under: AtomicU32::new(0),
            replay: [0, 0, 1.0f32.to_bits()].map(AtomicU32::new),
            holds: std::array::from_fn(|_| std::array::from_fn(|_| AtomicU32::new(0))),
        };
        for hold in &standing.holds {
            hold[0].store(NONE, Relaxed);
        }
        standing
    }

    pub fn volume(&self) -> [f32; 3] {
        get(&self.volume)
    }

    pub fn set_volume(&self, to: [f32; 3]) {
        put(&self.volume, to.map(|v| v.clamp(0.0, 1.0)));
    }

    pub fn ears(&self) -> Listener {
        let [x, y, z, yaw] = get(&self.ears);
        Listener { at: [x, y, z], yaw }
    }

    pub fn listen(&self, [x, y, z]: [f32; 3], yaw: f32) {
        put(&self.ears, [x, y, z, yaw]);
    }

    pub fn bed(&self) -> Option<u16> {
        u16::try_from(self.bed.load(Relaxed)).ok()
    }

    pub fn bed_comes(&self) -> f32 {
        f32::from_bits(self.bed_comes.load(Relaxed))
    }

    pub fn set_bed(&self, clip: Option<u16>, comes: f32) {
        self.bed_comes.store(comes.to_bits(), Relaxed);
        self.bed.store(clip.map_or(NONE, u32::from), Relaxed);
    }

    pub fn far(&self) -> f32 {
        f32::from_bits(self.far.load(Relaxed))
    }

    pub fn set_far(&self, share: f32) {
        self.far.store(share.to_bits(), Relaxed);
    }

    pub fn dropped(&self) -> u32 {
        self.drop.load(Relaxed)
    }

    /// Another number, odd for yes. Only the game thread writes these.
    fn turn(what: &AtomicU32, yes: bool) {
        what.store((what.load(Relaxed) | 1).wrapping_add(if yes { 2 } else { 1 }), Relaxed);
    }

    /// By so much: 1 is nearly all of it, 0 nothing, for it has come back.
    pub fn drop_all(&self, by: f32) {
        self.drop_by.store(by.to_bits(), Relaxed);
        Standing::turn(&self.drop, by > 0.0);
    }

    pub fn drop_by(&self) -> f32 {
        f32::from_bits(self.drop_by.load(Relaxed))
    }

    pub fn beat(&self) {
        self.beats.fetch_add(1, Relaxed);
    }

    pub fn beats(&self) -> u32 {
        self.beats.load(Relaxed)
    }

    pub fn under(&self) -> bool {
        self.under.load(Relaxed) == 1
    }

    pub fn dive(&self, yes: bool) {
        self.under.store(yes.into(), Relaxed);
    }

    pub fn replay(&self) -> u32 {
        self.replay[0].load(Relaxed)
    }

    pub fn replay_fade(&self) -> f32 {
        f32::from_bits(self.replay[1].load(Relaxed))
    }

    pub fn replay_speed(&self) -> f32 {
        f32::from_bits(self.replay[2].load(Relaxed))
    }

    pub fn set_replay(&self, yes: bool, fade: f32, speed: f32) {
        self.replay[1].store(fade.to_bits(), Relaxed);
        self.replay[2].store(speed.to_bits(), Relaxed);
        Standing::turn(&self.replay[0], yes);
    }

    /// What is to be held of this kind, if anything.
    pub fn held(&self, kind: Hold) -> Option<Held> {
        let hold = &self.holds[kind as usize];
        let clip = u16::try_from(hold[0].load(Relaxed)).ok()?;
        let [gain, speed, side, echo, x, y, z, near, falls, ends] =
            std::array::from_fn(|i| f32::from_bits(hold[i + 1].load(Relaxed)));
        let at = (near > 0.0).then_some(([x, y, z], Far { near, falls, ends }));
        Some(Held { clip, gain, speed, side, echo, at })
    }

    pub fn hold(&self, kind: Hold, what: Option<Held>) {
        let hold = &self.holds[kind as usize];
        let Some(Held { clip, gain, speed, side, echo, at }) = what else {
            return hold[0].store(NONE, Relaxed);
        };
        let ([x, y, z], Far { near, falls, ends }) = at.unwrap_or(([0.0; 3], Far { near: 0.0, falls: 0.0, ends: 0.0 }));
        for (to, v) in hold[1..].iter().zip([gain, speed, side, echo, x, y, z, near, falls, ends]) {
            to.store(v.to_bits(), Relaxed);
        }
        hold[0].store(clip.into(), Relaxed);
    }
}
