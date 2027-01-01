//! Somebody, from one picture to the next: what they look like, how they stand, and how what they
//! wear moves with them.

use ig_pack::Rgb;

use crate::cloud::{Around, Aura, Crown, Dice, Eyes, FROM, HEEL, Mood};
use crate::gear::{Air, Gear, PARTS, Worn, pace, wardrobe};
use crate::looks::{self, GunLook};
use crate::math::{Mat4, Quat, V3, both, long, mul, plus, rows, set, turned, yxz};
use crate::robot::{Animator, Arms, BONES, Busy, Hold, Now, Paint, PropKind, bone, fingers, in_palm, people, size_of};

/// Three rows a bone, from the resting body to the world.
pub type Pose = [f32; BONES * 12];
/// A taunt holds no more at once.
const MOST_HELD: usize = 3;

/// What somebody looks like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dress {
    /// Classic, Chunk, Dart or Crumb.
    pub body: u8,
    pub paint: Paint,
    /// 0 to 1: of some dyes no two robots have the same spots.
    pub spots: f32,
    /// The colour says whose side they are on. Capes, the largest thing one wears, take it too.
    pub forced: bool,
    /// Hat, face, back.
    pub gear: [Option<Gear>; 3],
    pub gun: GunLook,
    /// The colour of their rail, for the flash at the muzzle.
    pub rail: Rgb,
    /// What hangs over their hat, as [`crate::effect`] says.
    pub effect: Option<u8>,
    /// What comes off their eyes on a streak, as [`crate::in_eyes`] says.
    pub eyes: Option<u8>,
    /// The colour of the trail off their heels when they are fast.
    pub trail: Option<Rgb>,
}

impl Dress {
    /// Nothing but a colour, and the gun everybody has.
    pub fn plain(color: Rgb, rail: Rgb) -> Dress {
        Dress {
            body: 0,
            paint: Paint::plain(color),
            spots: 0.0,
            forced: false,
            gear: [None; 3],
            gun: GunLook::default(),
            rail,
            effect: None,
            eyes: None,
            trail: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Figure {
    dress: Dress,
    /// Shots pass through.
    pub safe: bool,
    /// With a line around them, where the player wants one around enemies.
    pub outlined: bool,
    /// The rim they get far away, where the player wants no line around enemies: [`crate::FarEdge`].
    pub far: [f32; 3],
    /// Seconds since their last shot.
    pub since_shot: f32,
    /// How fast they go without a step: the wind is that the other way round.
    pub going: V3,
    /// Their hat is not on their head but here.
    pub hat_at: Option<Mat4>,
    /// Looked at from near by: what they wear shows its fine parts, and their hands have fingers.
    pub close: bool,
    pub(crate) animator: Animator,
    /// How plain hands hold their gun, and how those with fingers do.
    holds: [&'static Hold; 2],
    pub(crate) hands: Option<Box<Arms>>,
    pub(crate) worn: [Option<Worn>; 3],
    seed: f32,
    rough: bool,
    speed: f32,
    chest: Option<V3>,
    pub(crate) around: Around,
    pub(crate) bones: Pose,
    pub(crate) gun: Option<Mat4>,
    pub(crate) held: [Option<(PropKind, Mat4)>; MOST_HELD],
}

/// Somebody who is no more: the same body, each bone going its own way.
#[derive(Clone, Copy, Debug)]
pub struct Wreck {
    pub dress: Dress,
    pub bones: Pose,
    /// Where their hat is by now.
    pub hat: Option<Mat4>,
    /// Light from within.
    pub glow: Rgb,
    /// 0 to 1.
    pub burnt: f32,
}

/// Somebody as they were when they were shot.
#[derive(Clone, Copy, Debug)]
pub struct Fallen {
    pub dress: Dress,
    pub bones: Pose,
    pub feet: V3,
    pub vel: V3,
    /// Where their hat was.
    pub hat: Option<Mat4>,
}

/// The model of a gun with a shape of its own.
pub(crate) fn model_of(finish: u16) -> Option<&'static str> {
    looks::all().finishes.get(usize::from(finish)).and_then(|f| f.model.as_deref())
}

fn holds_of(d: &Dress) -> [&'static Hold; 2] {
    let model = model_of(d.gun.finish);
    [people().hold(model, d.body), fingers().hold(model, d.body)]
}

impl Figure {
    /// `seed`, 0 to 1: where their breathing begins. `rough`: on a slow machine.
    pub fn new(dress: &Dress, seed: f32, rough: bool) -> Figure {
        let mut new = Figure {
            dress: *dress,
            safe: false,
            outlined: false,
            far: [0.0; 3],
            since_shot: 9.0,
            going: [0.0; 3],
            hat_at: None,
            close: false,
            animator: Animator::new(seed * 100.0),
            holds: holds_of(dress),
            hands: None,
            worn: [None, None, None],
            seed,
            rough,
            speed: 0.0,
            chest: None,
            around: Around::default(),
            bones: [0.0; BONES * 12],
            gun: None,
            held: [None; MOST_HELD],
        };
        new.put_on();
        new
    }

    pub fn dress(&self) -> &Dress {
        &self.dress
    }

    /// Changes only what is not the same.
    pub fn wear(&mut self, dress: &Dress) {
        if self.dress == *dress {
            return;
        }
        let old = std::mem::replace(&mut self.dress, *dress);
        self.holds = holds_of(dress);
        if old.body != dress.body {
            self.worn = [None, None, None];
        }
        self.put_on();
    }

    fn put_on(&mut self) {
        for (worn, gear) in self.worn.iter_mut().zip(self.dress.gear) {
            match (worn.as_mut(), gear) {
                (Some(w), Some(g)) if w.gear.item == g.item => w.gear = g,
                _ => *worn = gear.and_then(|g| Worn::new(g, self.dress.body, self.seed, self.rough)),
            }
        }
        let (crown, effect) = (&mut self.around.crown, self.dress.effect);
        if crown.as_ref().map(|c| c.which) != effect {
            *crown = effect.map(|e| Box::new(Crown::new(e, Dice(self.seed.to_bits()))));
        }
    }

    /// A taunt by its number, from `at` seconds into it; `None` ends the one that plays.
    pub fn taunt(&mut self, which: Option<u8>, at: f32) {
        self.animator.play(which, at);
        self.around.aura = None;
    }

    /// The taunt that plays is an unusual one, and goes on for so many seconds.
    pub fn taunt_with(&mut self, effect: Option<u8>, seconds: f32) {
        self.around.aura = effect.map(|e| {
            let mut aura = Aura::new(e, Dice(self.seed.to_bits() ^ 1));
            aura.start(f64::from(seconds));
            Box::new(aura)
        });
    }

    pub fn taunting(&self) -> bool {
        self.animator.taunting().is_some()
    }

    /// All of a taunt, `at` seconds into it.
    pub fn strike(&mut self, which: u8, at: f32) {
        self.animator.pose(which, at);
    }

    /// Somebody in a match, `dt` seconds later. `eye` is who looks at them.
    pub fn step(&mut self, now: &Now, eye: V3, calm: bool, dt: f32) {
        self.animator.step(now, self.hold(), self.dress.body, dt);
        self.settle((now.feet, yxz([0.0, now.yaw, 0.0])), true, eye, calm, dt);
    }

    /// Somebody who stands on a page. Without a gun their arms hang.
    pub fn stand(&mut self, feet: V3, yaw: f32, armed: bool, calm: bool, dt: f32) {
        self.animator.stand(self.hold(), self.dress.body, armed, dt);
        self.settle((feet, yxz([0.0, yaw, 0.0])), armed, feet, calm, dt);
    }

    /// As whoever won stands, so many seconds after they came; `None`: as ever. Only with a gun in their hands.
    pub fn hero(&mut self, since: Option<f32>) {
        self.animator.hero = since;
    }

    fn hold(&self) -> &'static Hold {
        self.holds[usize::from(self.close)]
    }

    pub(crate) fn settle(&mut self, root: (V3, Quat), armed: bool, eye: V3, calm: bool, dt: f32) {
        let list = people();
        let bones = self.animator.bones();
        let hides = self.worn[0].as_ref().is_some_and(|h| h.item().hides_crest(self.dress.body));
        for (i, to) in self.bones.as_chunks_mut::<12>().0.iter_mut().enumerate() {
            let turn = both(root.1, bones.turn[i]);
            let at = plus(root.0, turned(root.1, bones.at[i]), 1.0);
            let size = if i == bone::CREST && hides { 1e-4 } else { 1.0 };
            let at = plus(at, turned(turn, list.rest[i]), -size);
            to.copy_from_slice(rows(&set(at, turn, size)).as_flattened());
        }
        let world = |i: usize| mul(&set(root.0, root.1, 1.0), &set(bones.at[i], bones.turn[i], 1.0));
        let shows = self.animator.shows_gun(armed);
        self.gun = shows.then(|| mul(&world(bone::HAND[1]), &list.gun_in_hand(self.hold())));

        self.held = [None; MOST_HELD];
        let mut closed = [None; 2];
        let mut weight = 0.0;
        if let Some((clip, t, how_much)) = self.animator.taunting() {
            weight = how_much;
            for (to, mut prop) in self.held.iter_mut().zip(clip.props(t, weight)) {
                if self.close {
                    let (thing, size) = (prop.kind as usize, size_of(&prop.place).min(1.0));
                    in_palm(thing, prop.bone, self.dress.body, &mut prop.place);
                    // The hand that throws an L makes one.
                    let glyph = prop.kind == PropKind::Glyph;
                    let hand = if glyph { Some(1) } else { bone::HAND.iter().position(|h| *h == prop.bone) };
                    if let Some(hand) = hand {
                        closed[hand] = Some((thing, if glyph { ((weight - 0.5) / 0.3).min(1.0) } else { size }));
                    }
                }
                *to = Some((prop.kind, mul(&world(prop.bone), &prop.place)));
            }
        }
        if self.close {
            let mut busy = Busy::taunting(armed, weight, self.animator.front());
            busy.trigger = (-self.since_shot * 14.0).exp();
            let bends = busy.bends(list.model(model_of(self.dress.gun.finish)), self.dress.body, closed);
            let wrists =
                bone::HAND.map(|i| (plus(root.0, turned(root.1, bones.at[i]), 1.0), both(root.1, bones.turn[i])));
            **self.hands.get_or_insert_with(|| Box::new([0.0; _])) = fingers().on_wrists(wrists, &bends);
        } else {
            self.hands = None;
        }
        let chest = plus(root.0, turned(root.1, bones.at[bone::CHEST]), 1.0);
        pace(&mut self.speed, self.chest.replace(chest).unwrap_or(chest), chest, dt);
        let air = Air { root, bones, body: self.dress.body, eye, going: self.going, calm, dt };
        Worn::step_all(&mut self.worn, &air, self.speed + long(self.going));
        if let (Some(at), Some(hat)) = (&self.hat_at, &mut self.worn[0]) {
            hat.places = hat.carried(at);
        }
        let heels =
            bone::FOOT.map(|i| plus(root.0, turned(root.1, plus(bones.at[i], turned(bones.turn[i], HEEL), 1.0)), 1.0));
        self.hang(root.0, heels, Mood { calm, low: self.rough }, f64::from(dt));
    }

    /// All of them so many times as large, from `from` on.
    pub fn grow(&mut self, k: f32, from: V3) {
        let hands = self.hands.iter_mut().flat_map(|h| h.as_chunks_mut::<4>().0);
        for (i, row) in self.bones.as_chunks_mut::<4>().0.iter_mut().chain(hands).enumerate() {
            *row = row.map(|v| v * k);
            row[3] += from[i % 3] * (1.0 - k);
        }
        let worn = self.worn.iter_mut().flatten().flat_map(|w| &mut w.places);
        for m in worn.chain(&mut self.gun).chain(self.held.iter_mut().flatten().map(|h| &mut h.1)) {
            for column in m.iter_mut() {
                (column[0], column[1], column[2]) = (column[0] * k, column[1] * k, column[2] * k);
            }
            for (at, from) in m[3].iter_mut().zip(from) {
                *at += from * (1.0 - k);
            }
        }
    }

    /// What is in the air around them.
    fn hang(&mut self, feet: V3, heels: [V3; 2], mood: Mood, dt: f64) {
        let (top, crown) = (self.top_of_head(), self.crown());
        let playing = self.taunting();
        let (around, dress) = (&mut self.around, &self.dress);
        if let Some(effect) = &mut around.crown {
            let seen = around.seen.take();
            around.met |= seen.is_some();
            // On a page it is always seen. In a match it may rest once somebody has seen it.
            let seen = seen.or((self.close || !around.met).then_some(effect.seen));
            effect.step(&crown, seen, mood, dt);
        }
        if let Some(aura) = around.aura.as_mut().filter(|_| playing) {
            aura.step(feet.map(f64::from), around.near.get(), mood, dt);
        } else {
            around.aura = None;
        }
        let streak = dress.gun.streak;
        let which = dress.eyes.filter(|_| streak >= FROM);
        if around.eyes.as_ref().map(|e| e.which) != which {
            around.eyes = which.map(|e| Box::new(Eyes::new(e, Dice(self.seed.to_bits() ^ 2))));
        }
        if let Some(eyes) = &mut around.eyes {
            eyes.step(&top, streak, around.near.get(), mood, dt);
        }
        // Only for those who have pictures to spare.
        let trail = dress.trail.filter(|_| !mood.calm && !mood.low);
        around.heels.step(feet, heels, trail, dt);
    }

    pub(crate) fn worn(&self) -> impl Iterator<Item = &Worn> {
        self.worn.iter().flatten()
    }

    fn on_head(&self, at: V3, turn: Quat) -> Mat4 {
        let m = self.bones.as_chunks::<12>().0[bone::HEAD];
        mul(&crate::math::from_rows(&m), &set(plus(wardrobe().hat_origin(), at, 1.0), turn, 1.0))
    }

    /// Where an unusual effect is: over the hat.
    pub fn crown(&self) -> Mat4 {
        let above = self.worn[0].as_ref().map_or(crate::gear::BARE, |h| h.item().above(self.dress.body));
        self.on_head([0.0, above, 0.0], crate::math::STILL)
    }

    /// Turned so that +z is where they look.
    fn top_of_head(&self) -> Mat4 {
        self.on_head([0.0; 3], yxz([0.0, std::f32::consts::PI, 0.0]))
    }

    /// Of the gun in their hands.
    pub fn muzzle(&self) -> Option<V3> {
        let (hand, p) = (self.gun?, crate::moments::tables().held().muzzle);
        Some(std::array::from_fn(|r| (0..3).map(|c| hand[c][r] * p[c]).sum::<f32>() + hand[3][r]))
    }

    pub fn fallen(&self) -> Fallen {
        let m = self.bones.as_chunks::<12>().0[bone::ROOT];
        Fallen {
            dress: self.dress,
            bones: self.bones,
            feet: [m[3], m[7], m[11]],
            vel: self.animator.vel(),
            hat: self.worn[0].as_ref().map(|h| h.places[0]),
        }
    }
}

/// The parts of a hat that flies on its own.
pub(crate) fn flying(gear: Gear, body: u8, at: &Mat4) -> Option<[Mat4; PARTS]> {
    Some(Worn::new(gear, body, 0.0, true)?.carried(at))
}
