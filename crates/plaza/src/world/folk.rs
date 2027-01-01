//! Our own robots as they are drawn, and whoever left in the middle of a battle. Where they are and what
//! they do [`Drawn`] says; here it becomes bodies that go over from one motion to the next.

use ig_items::Loadout;
use ig_render::plaza::{Caster, Files, Kept, Layers, Local, Moment};
use ig_render::{Figure, Now};
use serde::Deserialize;

use super::Dresser;
use super::space::{Eye, light, small};
use crate::folk::day::{Motion, look_round};
use crate::pages::known::skin_hex;
use crate::pose::Pose;
use crate::seam::{Drawn, Frame, Left, Resident};
use crate::tables::{Broom, Habit, tables};
use crate::view::smooth;
use crate::wire::Who;

/// Seconds from one motion to the next.
const BLEND: f64 = 0.35;
/// Metres from the camera: from farther away nobody misses the shadow at somebody's feet. And so much
/// farther it stays.
const SHADOW: [f32; 2] = [13.0, 1.5];
/// Farther away than this they move in every second picture, and in every third.
const STEPS: [f32; 2] = [14.0, 30.0];
const LONGEST: f64 = 0.25;
/// Without a dye.
const PLAIN: &str = "#c9ced6";

/// What a resident does now and what it did before, and how far it is on its way between the two.
#[derive(Clone, Copy, Debug)]
struct Way {
    motion: Motion,
    began: f64,
    before: Option<(Motion, f64)>,
    k: f64,
    /// Seconds since it was last drawn anew.
    late: f64,
}

/// Somebody who left.
struct Gone {
    id: Who,
    poses: Poses,
}

/// In `Town::folk` the residents come first, as `tables().places.residents` has them, then who left.
#[derive(Default)]
pub struct Folk {
    ways: Vec<Option<Way>>,
    gone: Vec<Gone>,
    tick: usize,
}

/// How somebody stands or sits, from one picture to the next. Everybody the game draws here has one.
#[derive(Clone, Copy, Debug, Default)]
pub struct Poses(Option<Pose>);

impl Poses {
    /// `now`: as [`crate::seam::Body`] says. Not while they taunt: that goes first.
    pub fn step(&mut self, figure: &mut Figure, now: Option<(Pose, f64)>) {
        let pose = now.map(|p| p.0);
        if pose == self.0 {
            return;
        }
        self.0 = pose;
        let clip = pose.map(|p| ig_render::people().taunt(&format!("pose.{}", p.name())));
        // One that is over at some time begins at its beginning.
        let at = now.filter(|(p, _)| tables().poses.loops.iter().any(|l| l == p.name())).map_or(0.0, |p| p.1);
        figure.taunt(clip, at as f32);
    }
}

fn casts(was: bool, far: f32, fine: bool) -> bool {
    !fine || far < SHADOW[0] + if was { SHADOW[1] } else { 0.0 }
}

/// `since`: seconds it has gone on.
fn layers(motion: Motion, since: f64, head: [f64; 2]) -> Option<Layers<'static>> {
    let m = tables().motions.get(usize::from(motion))?;
    let [aside, up] = if m.look { look_round(since) } else { [0.0; 2] };
    Some(Layers {
        legs: m.legs,
        always: &m.always,
        once: m.once,
        since: since as f32,
        head: [(head[0] + aside) as f32, (head[1] + up) as f32],
        sweeps: m.broom == Some(Broom::Sweep),
    })
}

impl Way {
    fn new(r: &Resident, now: f64) -> Way {
        Way { motion: r.motion, began: now - r.since, before: None, k: 1.0, late: 0.0 }
    }

    /// `dt` seconds later: it takes up what it has to do now once it is done with the last change.
    fn step(&mut self, r: &Resident, now: f64, dt: f64) {
        if r.motion != self.motion && self.k >= 1.0 {
            self.before = Some((self.motion, self.began));
            (self.motion, self.began, self.k) = (r.motion, now - r.since, 0.0);
        }
        self.k = (self.k + dt / BLEND).min(1.0);
    }
}

fn born(dress: Dresser) -> Vec<Local> {
    let born = |(i, r): (usize, &crate::tables::Resident)| {
        let looks = Loadout::deserialize(&r.looks).unwrap_or_default();
        let keeps = match r.habit {
            Habit::Sweep => Kept::Broom,
            Habit::Tea => Kept::Tea,
            _ => Kept::Nothing,
        };
        Local::new(Figure::new(&dress(&looks, &r.name, light(PLAIN)), 0.13 * i as f32, false), keeps)
    };
    tables().places.residents.iter().enumerate().map(born).collect()
}

impl Folk {
    pub fn step(
        &mut self,
        (f, drawn): (&Frame, &Drawn),
        eye: &Eye,
        files: &Files,
        dress: Dresser,
        all: &mut Vec<Local>,
    ) {
        let ours = tables().places.residents.len();
        if all.len() < ours {
            self.gone.clear();
            self.ways = vec![None; ours];
            *all = born(dress);
        }
        self.tick += 1;
        for (i, ((r, local), way)) in drawn.residents.iter().zip(all.iter_mut()).zip(&mut self.ways).enumerate() {
            local.shown = r.shown;
            if !r.shown {
                *way = None;
                continue;
            }
            let first = way.is_none();
            let way = way.get_or_insert_with(|| Way::new(r, f.now));
            if first {
                local.forget();
            }
            way.late += f.dt;
            let feet = small(r.feet);
            let far = eye.far(feet);
            local.casts = casts(local.casts, far, f.fine);
            let away = if f.fine { far } else { far * 2.0 };
            let every = 1 + STEPS.iter().filter(|s| away >= **s).count();
            if !first && !(self.tick + i).is_multiple_of(every) {
                continue;
            }
            let dt = std::mem::take(&mut way.late).min(LONGEST);
            way.step(r, f.now, dt);
            let Some(does) = layers(way.motion, f.now - way.began, r.head) else { continue };
            let before = way.before.filter(|_| way.k < 1.0);
            let from = before.and_then(|(m, began)| Some((layers(m, f.now - began, r.head)?, smooth(way.k) as f32)));
            let time = (f.now as f32, dt as f32);
            local.step(files, &Moment { feet, yaw: r.yaw as f32, does, from, eye: eye.at, time, calm: f.calm });
        }
        self.leave(f, &drawn.left, eye, dress, all);
    }

    /// Those who are not in the match any more, but still in a battle.
    fn leave(&mut self, f: &Frame, left: &[Left], eye: &Eye, dress: Dresser, all: &mut Vec<Local>) {
        let ours = self.ways.len();
        let mut i = 0;
        self.gone.retain(|g| {
            let stays = left.iter().any(|l| l.id == g.id);
            if stays {
                i += 1;
            } else {
                all.remove(ours + i);
            }
            stays
        });
        for l in left {
            let i = self.gone.iter().position(|g| g.id == l.id).unwrap_or_else(|| {
                let plain = light(skin_hex(&l.name, &Loadout::default()));
                let looks = l.looks.clone().unwrap_or_default();
                all.push(Local::new(Figure::new(&dress(&looks, &l.name, plain), 0.5, false), Kept::Nothing));
                self.gone.push(Gone { id: l.id.clone(), poses: Poses::default() });
                self.gone.len() - 1
            });
            let (gone, local) = (&mut self.gone[i], &mut all[ours + i]);
            let b = &l.body;
            gone.poses.step(&mut local.figure, b.pose);
            local.shown = b.shown;
            let feet = small(b.feet);
            local.casts = casts(local.casts, eye.far(feet), f.fine);
            let now = Now { feet, yaw: b.yaw as f32, pitch: b.pitch as f32, floor: [0.0; 2] };
            local.figure.step(&now, eye.at, f.calm, f.dt as f32);
        }
    }

    /// Those who left stand in the film's light like everybody who is there.
    pub fn casters<'a>(&self, all: &'a [Local]) -> impl Iterator<Item = Caster<'a>> {
        let left = all.iter().skip(self.ways.len()).filter(|l| l.shown);
        // (No key of the game's is that high.)
        left.zip(0..).map(|(l, i)| Caster { figure: &l.figure, key: u64::MAX - i, ours: false })
    }
}
