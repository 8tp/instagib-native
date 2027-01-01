//! The gun in our hands, and our arms.

use aim_gpu::Gpu;

use crate::arms::ArmBatch;
use crate::driver::{Driver, Trigger};
use crate::extras::Extras;
use crate::figure::{Dress, model_of};
use crate::figures::{FigureKit, Person};
use crate::guns::{Closeness, GunBatch, GunKit, Sparks};
use crate::looks::{self, GunLook};
use crate::math::{Mat4, both, from_rows, mul, plus, rows, set, turn_of, undone};
use crate::moments::clips::Carry;
use crate::robot::{ArmMood, Holding, fingers, people, size_of};
use crate::stock::Porter;

/// Our gun now.
#[derive(Clone, Copy, Debug)]
pub struct Hands {
    /// From the gun's space to the camera's.
    pub place: Mat4,
    pub trigger: Trigger,
    /// 0 to 1.
    pub flare: f32,
    /// How it lies, in radians: every shot has its own.
    pub flare_turn: f32,
    pub gun: GunLook,
    /// Whose hands they are; without anybody the gun is there alone.
    pub owner: Option<Owner>,
}

/// Somebody who holds the gun in front of us, for their arms.
#[derive(Clone, Copy, Debug)]
pub struct Owner {
    pub dress: Dress,
    /// Seconds since they last did anything.
    pub quiet: f32,
    /// 0 to 1: how far the gun hangs back in the air.
    pub air: f32,
    /// -1 to 1: the swing of the steps.
    pub swing: f32,
}

/// A gun with hands on it lies a little higher at the back and is a touch smaller, its muzzle on the
/// same point. `place`: where it is without them, `rest`: where it is then while nothing moves it.
pub fn carried(place: &Mat4, rest: &Mat4) -> Mat4 {
    let lies = fingers().lies();
    let at = |m: &Mat4| [m[3][0], m[3][1], m[3][2]];
    let turn = both(both(turn_of(lies), undone(turn_of(rest))), turn_of(place));
    set(plus(plus(at(place), at(rest), -1.0), at(lies), 1.0), turn, size_of(place) * size_of(lies) / size_of(rest))
}

pub struct Held {
    batch: GunBatch,
    sparks: Sparks,
    extras: Extras,
    driver: Driver,
    arms: ArmBatch,
    holding: Holding,
    last: f32,
}

impl Held {
    pub fn new(gpu: &Gpu, kit: &GunKit, figures: &FigureKit) -> Held {
        Held {
            batch: kit.batch(gpu, 1),
            sparks: Sparks::new(gpu, kit, 8),
            extras: Extras::new(gpu, kit, 1),
            driver: Driver::default(),
            arms: ArmBatch::new(gpu, &figures.arms, 1),
            holding: Holding::default(),
            last: 0.0,
        }
    }

    /// `turn`: from the camera's space to the one its picture is drawn in. `dense`: how many sparks.
    pub fn set(
        &mut self,
        (gpu, kit, figures, porter): (&Gpu, &mut GunKit, &mut FigureKit, &Porter),
        hands: &Hands,
        turn: &Mat4,
        (time, calm, dense): (f32, bool, f32),
        pixels: f32,
        carry: &Carry,
    ) {
        let turn = &carry.hold.map_or(*turn, |hold| mul(turn, &hold));
        self.batch.clear();
        self.sparks.clear();
        self.extras.clear();
        self.arms.clear();
        if let Some(owner) = &hands.owner {
            self.reach(
                (gpu, figures, porter),
                hands,
                owner,
                turn,
                time,
                &Carry { motion: if calm { 0.0 } else { carry.motion }, ..*carry },
            );
        }
        let Some(finish) = looks::all().finishes.get(usize::from(hands.gun.finish)) else { return };
        let place = mul(turn, &hands.place);
        let mut now = self.driver.drive(place, &hands.gun, finish, &hands.trigger, (time, calm, dense));
        now.flare = [hands.flare, hands.flare_turn, 0.0, carry.lit];
        let shape = kit.shape(gpu, porter, hands.gun.finish);
        self.sparks.add(kit, shape, &now, Closeness::Near, pixels, calm);
        self.extras.near(kit, shape, &now, &hands.gun, time, calm || dense < 1.0);
        self.batch.add(shape, now);
        self.batch.write(gpu);
        self.sparks.write(gpu);
        self.extras.write(gpu);
    }

    fn reach(
        &mut self,
        (gpu, figures, porter): (&Gpu, &mut FigureKit, &Porter),
        hands: &Hands,
        owner: &Owner,
        turn: &Mat4,
        time: f32,
        carry: &Carry,
    ) {
        let since = time - std::mem::replace(&mut self.last, time);
        // After a while without a gun it comes up anew.
        if !(0.0..0.3).contains(&since) {
            self.holding.forget();
        }
        let body = owner.dress.body;
        let which = (people().model(model_of(hands.gun.finish)), body);
        let mood = ArmMood { time, quiet: owner.quiet, air: owner.air, swing: owner.swing, carry: *carry };
        let mut arms = self.holding.step(which, &hands.place, &hands.trigger.action(), &mood, since.clamp(0.0, 0.1));
        for bone in arms.as_chunks_mut::<12>().0 {
            let turned = rows(&mul(turn, &from_rows(bone)));
            bone.copy_from_slice(turned.as_flattened());
        }
        if figures.arms.ready(gpu, porter, body) {
            self.arms.add(body, Person::ours(&owner.dress), &arms);
            self.arms.write(gpu);
        }
    }

    pub fn draw(&self, kit: &GunKit, figures: &FigureKit, pass: &mut wgpu::RenderPass) {
        self.batch.draw_near(kit, pass, 0, Closeness::Near);
        self.arms.draw(&figures.arms, pass, true, false);
        self.extras.draw(kit, pass);
        self.sparks.draw(kit, pass, true);
    }

    /// What glows around it, over everything that is solid.
    pub fn draw_light(&self, kit: &GunKit, pass: &mut wgpu::RenderPass) {
        self.sparks.draw(kit, pass, false);
        self.batch.draw_flare(kit, pass);
    }
}
