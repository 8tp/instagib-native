//! Hands with fingers (`gun/hands/` of the web game). In a match a robot has plain hands; those on
//! our own gun, and those of a robot that is shown large, have a thumb and three thick fingers.

use std::sync::OnceLock;

use ig_pack::{Pack, Part};
use serde::Deserialize;

use super::{BODIES, Hold, People, bone, hold, people};
use crate::math::{Mat4, Quat, V3, about, both, cross, long, minus, plus, rows, set, smooth, turned, unit};

/// Of one arm: upper arm, forearm and hand, the thumb's two, and three for each finger.
pub const ARM: usize = 3 + 2 + FINGERS * 3;
const FINGERS: usize = 3;
pub(super) const HAND: usize = 2;
const THUMB: usize = 3;
const FINGER: usize = 5;

/// How a hand is bent: three joints for each finger, how far they are spread, and for the thumb how
/// far it lies across the palm, how far it opens, its roll and the bend of its last joint.
pub type Bend = [f32; FINGERS * 3 + 5];
const SPREAD: usize = FINGERS * 3;
pub(super) const ACROSS: usize = SPREAD + 1;

/// Three rows a bone, from the resting arms; the left one comes first.
pub type Arms = [f32; 2 * ARM * 12];

/// Where a hand holds a gun: its palm in the gun's space, its turn and its fingers.
#[derive(Clone, Copy, Debug)]
pub(super) struct Grip {
    pub at: V3,
    pub turn: Quat,
    pub bend: Bend,
}

/// How a hand closes round what a taunt puts in it.
#[derive(Debug, Deserialize)]
struct Around {
    hand: Bend,
    /// From the palm to the middle of the thing, and how far on it is towards the fingertips.
    out: f32,
    on: f32,
}

#[derive(Debug, Deserialize)]
pub(super) struct Bends {
    /// With the finger off the trigger.
    pub rest: Bend,
    pub open: Bend,
    pub flat: Bend,
    loose: Bend,
}

/// As `tools/export/hands.ts` writes it.
#[derive(Debug, Deserialize)]
struct Head {
    rest: [V3; ARM],
    thumb: V3,
    palm_at: [f32; 2],
    palms: [f32; BODIES],
    arm: [f32; 2],
    base: V3,
    pitch: f32,
    yaw: f32,
    scale: f32,
    pump: f32,
    slaps: Vec<bool>,
    poses: Bends,
    held: Vec<Around>,
    grips: Part,
    holds: Part,
}

pub struct Fingers {
    /// Of the right arm of a resting robot; the left one is its mirror image.
    rest: [V3; ARM],
    thumb: V3,
    pub(super) palm_at: [f32; 2],
    palms: [f32; BODIES],
    /// How long the upper arm and the forearm are.
    pub(super) arm: [f32; 2],
    /// The gun in the camera's space while nothing moves it.
    pub(super) base: V3,
    lies: Mat4,
    /// How far the front hand goes back with the pump.
    pub(super) pump: f32,
    /// The guns whose recharge ends with a slap from below.
    slaps: Vec<bool>,
    pub(super) bends: Bends,
    held: Vec<Around>,
    grips: Vec<[[Grip; 2]; BODIES]>,
    holds: Vec<[Hold; BODIES]>,
}

static ALL: OnceLock<Fingers> = OnceLock::new();
static LIST: &[u8] = include_bytes!("../../../../assets/looks/hands.pack");

pub fn fingers() -> &'static Fingers {
    // It is part of the program, and a test reads it.
    ALL.get_or_init(|| Fingers::read().expect("the list is what the exporter writes"))
}

/// -1 for the left one.
pub(super) fn side(which: usize) -> f32 {
    if which == 0 { -1.0 } else { 1.0 }
}

pub(super) fn mixed(a: &Bend, b: &Bend, k: f32) -> Bend {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

/// A shot: the first finger draws the trigger back.
pub(super) fn squeeze(bend: &mut Bend, pull: f32) {
    bend[1] += 0.06 * pull;
    bend[2] += 0.1 * pull;
}

impl Fingers {
    fn read() -> Result<Fingers, String> {
        let pack = Pack::<Head>::read(LIST).map_err(|e| e.to_string())?;
        let grip = |n: &[f32; 21]| Grip {
            at: [n[0], n[1], n[2]],
            turn: [n[3], n[4], n[5], n[6]],
            bend: std::array::from_fn(|i| n[7 + i]),
        };
        let grips = pack.floats(pack.head.grips).as_chunks::<21>().0;
        let hands = grips.as_chunks::<2>().0.as_chunks::<BODIES>().0;
        let holds = pack.floats(pack.head.holds).as_chunks::<24>().0.as_chunks::<BODIES>().0;
        Ok(Fingers {
            grips: hands.iter().map(|four| four.each_ref().map(|two| two.each_ref().map(grip))).collect(),
            holds: holds.iter().map(|four| four.each_ref().map(hold)).collect(),
            lies: crate::math::placed(pack.head.base, [pack.head.pitch, pack.head.yaw, 0.0], pack.head.scale),
            rest: pack.head.rest,
            thumb: pack.head.thumb,
            palm_at: pack.head.palm_at,
            palms: pack.head.palms,
            arm: pack.head.arm,
            base: pack.head.base,
            pump: pack.head.pump,
            slaps: pack.head.slaps,
            bends: pack.head.poses,
            held: pack.head.held,
        })
    }

    pub(super) fn rest(&self, side: f32, joint: usize) -> V3 {
        let [x, y, z] = self.rest[joint];
        [x * side, y, z]
    }

    /// Where the surface of the right palm is on a resting robot.
    pub(super) fn palm_x(&self, body: u8) -> f32 {
        self.palms[usize::from(body).min(BODIES - 1)]
    }

    /// Left and right.
    pub(super) fn grips(&self, model: usize, body: u8) -> &[Grip; 2] {
        &self.grips[model][usize::from(body).min(BODIES - 1)]
    }

    pub(super) fn slaps(&self, model: usize) -> bool {
        self.slaps[model]
    }

    /// How a robot with fingers holds a gun.
    pub fn hold(&self, model: Option<&str>, body: u8) -> &Hold {
        &self.holds[people().model(model)][usize::from(body).min(BODIES - 1)]
    }

    /// The gun in the camera's space while it lies still in our hands.
    pub fn lies(&self) -> &Mat4 {
        &self.lies
    }

    /// Puts a thumb and fingers on a hand that is in its place already. `size`: of the whole hand.
    pub(super) fn bend(&self, side: f32, bend: &Bend, size: f32, at: &mut [V3; ARM], turn: &mut [Quat; ARM]) {
        const X: V3 = [1.0, 0.0, 0.0];
        const Y: V3 = [0.0, 1.0, 0.0];
        const Z: V3 = [0.0, 0.0, 1.0];
        let mut child = |joint: usize, parent: usize, local: Quat| {
            let way = minus(self.rest(side, joint), self.rest(side, parent));
            at[joint] = plus(at[parent], turned(turn[parent], way), size);
            turn[joint] = both(turn[parent], local);
        };
        for f in 0..FINGERS {
            let mut parent = HAND;
            for i in 0..3 {
                let joint = FINGER + f * 3 + i;
                let mut local = about(Z, -side * bend[f * 3 + i]);
                if i == 0 {
                    local = both(about(X, (f as f32 - 1.0) * -bend[SPREAD]), local);
                }
                child(joint, parent, local);
                parent = joint;
            }
        }
        let [across, open, roll, tip] = [0, 1, 2, 3].map(|i| bend[ACROSS + i]);
        let base = both(both(about(Z, -side * across), about(X, open)), about(Y, side * roll));
        child(THUMB, HAND, base);
        // Its last joint folds across the palm.
        let along = [self.thumb[0] * side, self.thumb[1], self.thumb[2]];
        child(THUMB + 1, THUMB, about(unit(cross([-side, 0.0, 0.0], along)), -tip));
    }

    /// The hands of a robot that is shown large, on its wrists. Of the arms nothing is left: those
    /// are the robot's own.
    pub(crate) fn on_wrists(&self, wrists: [(V3, Quat); 2], bends: &[Bend; 2]) -> Arms {
        let mut arms = [0.0; 2 * ARM * 12];
        for (which, (wrist, hand)) in wrists.into_iter().enumerate() {
            let (mut at, mut turn) = ([wrist; ARM], [hand; ARM]);
            self.bend(side(which), &bends[which], 1.0, &mut at, &mut turn);
            for joint in HAND..ARM {
                let m =
                    set(plus(at[joint], turned(turn[joint], self.rest(side(which), joint)), -1.0), turn[joint], 1.0);
                arms[(which * ARM + joint) * 12..][..12].copy_from_slice(rows(&m).as_flattened());
            }
        }
        arms
    }
}

/// What the hands of a robot with fingers do.
#[derive(Clone, Copy, Debug, Default)]
pub struct Busy {
    /// How much each one is round the gun.
    pub gun: [f32; 2],
    /// How far the front one has opened for it.
    pub open: f32,
    /// 0 to 1, as it shoots.
    pub trigger: f32,
}

impl Busy {
    /// `front`: how far the front hand of a taunt with the gun has come.
    pub fn taunting(armed: bool, weight: f32, front: Option<f32>) -> Busy {
        let live = if armed { 1.0 - weight } else { 0.0 };
        let held = if armed { 1.0 } else { weight };
        match front {
            Some(front) => {
                Busy { gun: [smooth(0.75, 1.0, front) * held, held], open: smooth(0.1, 0.5, front), trigger: 0.0 }
            }
            None => Busy { gun: [live; 2], ..Busy::default() },
        }
    }

    /// `things`: what each hand closes round, and how far it is closed.
    pub(crate) fn bends(&self, model: usize, body: u8, things: [Option<(usize, f32)>; 2]) -> [Bend; 2] {
        let all = fingers();
        let grips = all.grips(model, body);
        std::array::from_fn(|s| {
            let open = if s == 0 { self.open } else { 0.0 };
            let mut bend = mixed(&all.bends.loose, &all.bends.open, open);
            bend = mixed(&bend, &grips[s].bend, self.gun[s]);
            if let Some((thing, closed)) = things[s].and_then(|(t, k)| Some((all.held.get(t)?, k))) {
                bend = mixed(&bend, &thing.hand, closed);
            }
            if s == 1 {
                squeeze(&mut bend, self.trigger * self.gun[s]);
            }
            bend
        })
    }
}

/// A thing that a taunt puts in a hand lies against its palm. `bone`: what it hangs on.
pub(crate) fn in_palm(thing: usize, on: usize, body: u8, place: &mut Mat4) {
    let all = fingers();
    let Some(which) = bone::HAND.iter().position(|h| *h == on) else { return };
    if let Some(around) = all.held.get(thing).filter(|a| a.out > 0.0) {
        place[3][0] = -side(which) * (all.rest[HAND][0] - all.palm_x(body) + around.out);
        place[3][1] -= around.on;
    }
}

/// How large something is drawn.
pub(crate) fn size_of(place: &Mat4) -> f32 {
    long([place[0][0], place[0][1], place[0][2]])
}

impl People {
    /// Which of the lists is that of a gun.
    pub(crate) fn model(&self, model: Option<&str>) -> usize {
        self.models.iter().position(|m| m.as_deref() == model).unwrap_or(0)
    }
}
