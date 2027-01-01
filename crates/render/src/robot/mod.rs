//! The robots: their bones, how they stand, walk, aim and taunt. All of it is the web game's own
//! animator (`character-anim.ts`, `locomotion.ts`, `character/`), and its numbers come from there
//! (`tools/export/people.ts`).

mod animator;
mod arms;
pub(crate) mod clip;
mod fingers;
pub(crate) mod gait;
pub(crate) mod posture;
mod rig;

use std::sync::OnceLock;

use ig_pack::{Pack, Part, Rgb};
use serde::Deserialize;

pub use animator::{Animator, Now};
pub use arms::{Action, Holding, Mood as ArmMood};
pub(crate) use clip::Clip;
pub use clip::PropKind;
pub use fingers::{ARM, Arms, Busy, fingers};
pub(crate) use fingers::{in_palm, size_of};
pub use rig::{BONES, Bones, bone};

use crate::math::{Quat, V3};
use posture::Spec;

/// Classic, Chunk, Dart, Crumb.
pub const BODIES: usize = 4;
/// A gun in the hands of a robot is this much smaller than on a page.
pub const GUN_SCALE: f32 = 0.6;

#[derive(Debug, Deserialize)]
struct Socket {
    bone: usize,
    at: V3,
}

#[derive(Debug, Deserialize)]
struct Down {
    twist: f32,
    forward: f32,
    drop: f32,
}

#[derive(Debug, Deserialize)]
struct Tip {
    up: f32,
    down: f32,
    aside: f32,
}

/// The gun on the aim line, its stock at the shoulder.
#[derive(Debug, Deserialize)]
struct Stance {
    twist: f32,
    down: Down,
    pocket: [V3; BODIES],
    tip: [Tip; BODIES],
}

#[derive(Debug, Deserialize)]
struct Sockets {
    gun: Socket,
}

/// Whole poses that others begin from.
#[derive(Debug, Deserialize)]
struct Poses {
    stand: posture::Written,
    taunting: posture::Written,
    relaxed: posture::Written,
}

#[derive(Debug, Deserialize)]
struct Emote {
    id: String,
    clip: usize,
}

/// How somebody stands on the winner's card: the gun up across the chest, both hands on it
/// (`character/hero.ts`).
#[derive(Debug, Deserialize)]
pub struct Hero {
    /// The body, off the lens, in radians.
    pub turn: f32,
    /// How far the lens is below the eyes.
    pub low: f32,
    /// Seconds: the gun is up, and the breath has not begun.
    pub still: f32,
    clip: Clip,
}

/// A dye as the shader takes it.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct Paint {
    pub color: Rgb,
    pub core: Rgb,
    pub slits: Rgb,
    pub rim: Rgb,
    pub rim_strength: f32,
    /// How much the plates light up by themselves.
    #[serde(default = "lifted")]
    pub lift: f32,
    pub pattern: [f32; 3],
    pub finish: [f32; 2],
    pub a: Rgb,
    pub b: Rgb,
    pub c: Rgb,
}

fn lifted() -> f32 {
    LIFT
}

/// `setLook` of the web game's `character.ts`.
const LIFT: f32 = 0.22;

impl Paint {
    /// One colour and nothing on it.
    pub fn plain(color: Rgb) -> Paint {
        Paint::lit(color, LIFT, 1.15, [2.6, 2.0])
    }

    /// The colour we want to see enemies in: brighter, so that none of them hides in the dark.
    pub fn bright(color: Rgb) -> Paint {
        Paint::lit(color, 0.55, 1.6, [3.0, 2.4])
    }

    fn lit(color: Rgb, lift: f32, rim_strength: f32, [core, slits]: [f32; 2]) -> Paint {
        let paler = |k: f32, by: f32| color.map(|v| (v + (1.0 - v) * k) * by);
        Paint {
            color,
            core: paler(0.8, core),
            slits: color.map(|v| v * slits),
            rim: paler(0.15, 1.15),
            rim_strength,
            lift,
            pattern: [0.0, 1.0, 1.0],
            finish: [-1.0; 2],
            a: color,
            b: color,
            c: color,
        }
    }
}

#[derive(Debug, Deserialize)]
struct Named {
    id: String,
    #[serde(flatten)]
    paint: Paint,
}

#[derive(Debug, Deserialize)]
struct Head {
    bodies: Vec<String>,
    bones: Vec<String>,
    parents: Vec<i32>,
    rest: Vec<V3>,
    sockets: Sockets,
    stance: Stance,
    models: Vec<Option<String>>,
    holds: Part,
    parts: Part,
    poses: Poses,
    emotes: Vec<Emote>,
    clips: Part,
    paints: Vec<Named>,
    hero: Hero,
}

/// How a body holds a gun.
#[derive(Clone, Copy, Debug)]
pub struct Hold {
    /// The gun in the right hand.
    pub gun: (V3, Quat),
    /// The gun's middle from the shoulder, along the gun.
    at: V3,
    /// Left and right, from the gun's middle.
    wrist: [V3; 2],
    hand: [Quat; 2],
}

pub struct People {
    bodies: Vec<String>,
    parents: [usize; BONES],
    /// On the resting body, and from the bone before.
    pub rest: [V3; BONES],
    from_parent: [V3; BONES],
    socket: V3,
    stance: Stance,
    models: Vec<Option<String>>,
    holds: Vec<[Hold; BODIES]>,
    /// The middle of what hangs on each bone of the resting body, and how far it reaches from there.
    parts: Vec<[f32; 4]>,
    pub(crate) stand: Spec,
    pub(crate) taunting: Spec,
    relaxed: Spec,
    emotes: Vec<Emote>,
    clips: Vec<Clip>,
    paints: Vec<Named>,
    pub hero: Hero,
}

fn hold(n: &[f32; 24]) -> Hold {
    let three = |i: usize| [n[i], n[i + 1], n[i + 2]];
    let four = |i: usize| [n[i], n[i + 1], n[i + 2], n[i + 3]];
    Hold { gun: (three(0), four(3)), at: three(7), wrist: [three(10), three(13)], hand: [four(16), four(20)] }
}

static PEOPLE: OnceLock<People> = OnceLock::new();
static LIST: &[u8] = include_bytes!("../../../../assets/looks/people.pack");

pub fn people() -> &'static People {
    // It is part of the program, and a test reads it.
    PEOPLE.get_or_init(|| People::read().expect("the list is what the exporter writes"))
}

impl People {
    fn read() -> Result<People, String> {
        let pack = Pack::<Head>::read(LIST).map_err(|e| e.to_string())?;
        let clips = serde_json::from_slice(pack.bytes(pack.head.clips)).map_err(|e| format!("taunts: {e}"))?;
        let holds = pack.floats(pack.head.holds).as_chunks::<24>().0;
        let parts = pack.floats(pack.head.parts).as_chunks::<4>().0.to_vec();
        let holds = holds.as_chunks::<BODIES>().0.iter().map(|four| four.each_ref().map(hold)).collect();
        let h = pack.head;
        if h.bones != rig::NAMES {
            return Err("other bones".into());
        }
        let rest: [V3; BONES] = h.rest.try_into().map_err(|_| "other bones")?;
        // The root has none before it; it is its own.
        let parents: [usize; BONES] = std::array::from_fn(|i| h.parents[i].max(0) as usize);
        let from = |i: usize| if i == 0 { rest[0] } else { crate::math::minus(rest[i], rest[parents[i]]) };
        if h.sockets.gun.bone != bone::HAND[1] {
            return Err("the gun is in another hand".into());
        }
        Ok(People {
            bodies: h.bodies,
            parents,
            rest,
            from_parent: std::array::from_fn(from),
            socket: h.sockets.gun.at,
            stance: h.stance,
            models: h.models,
            holds,
            parts,
            stand: Spec::new(&h.poses.stand),
            taunting: Spec::new(&h.poses.taunting),
            relaxed: Spec::new(&h.poses.relaxed),
            emotes: h.emotes,
            clips,
            paints: h.paints,
            hero: h.hero,
        })
    }

    /// "body.chunk": which one.
    pub fn body(&self, id: &str) -> Option<u8> {
        self.bodies.iter().position(|b| b == id).map(|i| i as u8)
    }

    /// Where the middle of a bone's part is on the resting body, and how far it reaches from there:
    /// 0 when nothing hangs on it.
    pub fn part(&self, body: u8, bone: usize) -> (V3, f32) {
        let [x, y, z, reach] = self.parts[usize::from(body).min(BODIES - 1) * BONES + bone];
        ([x, y, z], reach)
    }

    /// The bone of that name.
    pub fn bone(&self, name: &str) -> Option<usize> {
        rig::NAMES.iter().position(|n| *n == name)
    }

    /// "dye.gold" …
    pub fn paint(&self, id: &str) -> Option<&Paint> {
        self.paints.iter().find(|p| p.id == id).map(|p| &p.paint)
    }

    /// A taunt by its id. One nobody knows cheers, as in the web game.
    pub fn taunt(&self, id: &str) -> u8 {
        let known = |id: &str| self.emotes.iter().find(|e| e.id == id).map(|e| e.clip as u8);
        known(id).or_else(|| known("emote.cheer")).unwrap_or(0)
    }

    /// Seconds, once through.
    pub fn taunt_lasts(&self, which: u8) -> f32 {
        self.clip(which).map_or(0.0, |c| c.duration)
    }

    /// A taunt; or from [`crate::moments::intro::FIRST`] on what somebody does in an intro.
    pub(crate) fn clip(&self, which: u8) -> Option<&Clip> {
        match which.checked_sub(crate::moments::intro::FIRST) {
            Some(intro) => crate::moments::intro::clip(intro),
            None => self.clips.get(usize::from(which)),
        }
    }

    /// How this body holds a gun of this model; `None` is the standard one.
    pub(crate) fn hold(&self, model: Option<&str>, body: u8) -> &Hold {
        &self.holds[self.model(model)][usize::from(body).min(BODIES - 1)]
    }

    /// The gun in the right hand's own space.
    pub(crate) fn gun_in_hand(&self, hold: &Hold) -> crate::math::Mat4 {
        crate::math::set(crate::math::plus(self.socket, hold.gun.0, 1.0), hold.gun.1, GUN_SCALE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{mul, set};

    #[derive(Deserialize)]
    struct Moment {
        at: V3,
        yaw: f32,
        pitch: f32,
        #[serde(default, deserialize_with = "told")]
        emote: Option<Option<String>>,
    }

    /// `null` ends a taunt; nothing at all leaves it.
    fn told<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<Option<String>>, D::Error> {
        Option::deserialize(from).map(Some)
    }

    #[derive(Deserialize)]
    struct Seen {
        after: usize,
        bones: Vec<f32>,
        gun: Vec<f32>,
    }

    #[derive(Deserialize)]
    struct Film {
        body: String,
        model: Option<String>,
        dt: f32,
        moments: Vec<Moment>,
        poses: Vec<Seen>,
    }

    fn same(b: &Bones, seen: &[f32], who: &str) {
        for (bone, want) in seen.as_chunks::<7>().0.iter().enumerate() {
            let off = (0..3).map(|k| (b.at[bone][k] - want[k]).abs()).fold(0.0, f32::max);
            assert!(off < 2e-3, "{who}, {bone}: {:?} for {want:?}", b.at[bone]);
            let along: f32 = (0..4).map(|k| b.turn[bone][k] * want[3 + k]).sum();
            assert!(along.abs() > 0.99999, "{who}, {bone}: {:?} for {want:?}", b.turn[bone]);
        }
    }

    #[derive(Deserialize)]
    struct Stood {
        body: String,
        model: Option<String>,
        t: f32,
        bones: Vec<f32>,
    }

    #[test]
    fn a_winner_stands_as_in_the_web_game() {
        let all: Vec<Stood> = serde_json::from_str(include_str!("../../tests/hero.json")).unwrap();
        for s in all {
            let body = people().body(&s.body).unwrap();
            let mut robot = Animator::new(50.0);
            robot.hero = Some(s.t);
            (0..24).for_each(|_| robot.stand(people().hold(s.model.as_deref(), body), body, true, 1.0 / 30.0));
            same(robot.bones(), &s.bones, &format!("{} at {}", s.body, s.t));
        }
    }

    #[test]
    fn they_move_as_in_the_web_game() {
        let films: Vec<Film> = serde_json::from_str(include_str!("../../tests/steps.json")).unwrap();
        for film in films {
            let list = people();
            let body = list.body(&film.body).unwrap();
            let hold = list.hold(film.model.as_deref(), body);
            let mut robot = Animator::new(50.0);
            let mut poses = film.poses.iter().peekable();
            for (i, m) in film.moments.iter().enumerate() {
                if let Some(emote) = &m.emote {
                    let id = |kind: &String| list.taunt(&format!("emote.{kind}"));
                    robot.play(emote.as_ref().map(id), 0.0);
                }
                robot.step(&Now { feet: m.at, yaw: m.yaw, pitch: m.pitch, floor: [0.0; 2] }, hold, body, film.dt);
                let Some(seen) = poses.next_if(|p| p.after == i + 1) else { continue };
                let b = robot.bones();
                same(b, &seen.bones, &format!("{} after {i}", film.body));
                // The recorded body stood in the middle of its world all the time.
                let root = set([0.0; 3], crate::math::yxz([0.0, m.yaw, 0.0]), 1.0);
                let hand = set(b.at[bone::HAND[1]], b.turn[bone::HAND[1]], 1.0);
                let gun = mul(&mul(&root, &hand), &list.gun_in_hand(hold));
                for (a, b) in gun.as_flattened().iter().zip(&seen.gun) {
                    assert!((a - b).abs() < 3e-3, "the gun after {i}: {gun:?} for {:?}", seen.gun);
                }
            }
            assert!(poses.next().is_none());
        }
    }
}
