//! What a shot, a hit and a kill throw into the world: paper and paint, as the web game draws them
//! (`src/game/fx-pool.ts` and `src/game/fx/`). Nothing of it is ever in the way: the bright part is
//! gone in 80 ms, the rest lies low, and a player is always drawn over it.

mod finishers;
mod hat;
mod held;
mod kills;
mod pieces;
mod scrap;
mod sheds;
mod shots;
mod spawns;
mod style;
mod wreck;

use ig_render::moments::{Bolt, JOINTS, Moments};
use ig_render::{Beam, Clips, Facing, Fallen, Flash, MOST_MARKS, Mark, Paper, Pulse, Shape};
use ig_sim::{Aabb, nearest_wall};

use crate::bots::Dice;
use crate::world::World;
use scrap::{Kind, Scrap};
pub use shots::Shot;
pub use spawns::Spawn;
pub use style::Finisher;
use wreck::Wreckage;

pub type V3 = [f32; 3];
/// A turn, as x, y, z and w.
type Turn = [f32; 4];

pub const WHITE: V3 = [1.0; 3];
/// 0x10131c, in linear light as all colours here.
const INK: V3 = [0.005_181, 0.006_512, 0.011_612];
const AMBER: V3 = [1.0, 0.62, 0.12];
const UP: V3 = [0.0, 1.0, 0.0];
const DOWN: V3 = [0.0, -1.0, 0.0];
const TAU: f32 = std::f32::consts::TAU;

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn length(a: V3) -> f32 {
    dot(a, a).sqrt()
}

fn unit(a: V3) -> V3 {
    let long = length(a);
    if long < 1e-6 { UP } else { a.map(|v| v / long) }
}

/// `a` and then `k` times along `b`.
fn add(a: V3, b: V3, k: f32) -> V3 {
    std::array::from_fn(|i| a[i] + b[i] * k)
}

fn sub(a: V3, b: V3) -> V3 {
    add(a, b, -1.0)
}

fn times(a: V3, k: f32) -> V3 {
    a.map(|v| v * k)
}

fn mix(a: V3, b: V3, k: f32) -> V3 {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Two directions across `axis`.
fn across(axis: V3) -> [V3; 2] {
    let other = if axis[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { UP };
    let u = unit(cross(other, axis));
    [u, unit(cross(axis, u))]
}

/// Speed that carries something about `reach` metres in its first tenth of a second.
fn quick(reach: f32, drag: f32) -> f32 {
    reach * drag / (1.0 - (-drag * 0.1).exp())
}

fn about(axis: V3, angle: f32) -> Turn {
    let (sin, cos) = (angle / 2.0).sin_cos();
    [axis[0] * sin, axis[1] * sin, axis[2] * sin, cos]
}

/// `b` first, then `a`.
fn then(a: Turn, b: Turn) -> Turn {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

/// The three rows of a turn.
fn rows([x, y, z, w]: Turn) -> [V3; 3] {
    [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)],
        [2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)],
        [2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)],
    ]
}

/// Light for a blink, or a star.
#[derive(Clone, Copy, Debug)]
struct Blink {
    kind: Flash,
    at: V3,
    size: f32,
    /// How much of its size it loses; below 0 it grows.
    shrink: f32,
    turn: f32,
    color: V3,
    age: f32,
    life: f32,
    fades: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Lamp {
    pulse: Pulse,
    age: f32,
    life: f32,
}

/// A shot of a moment ago, for whoever falls apart to know which one it was.
#[derive(Clone, Copy, Debug)]
struct Ray {
    from: V3,
    dir: V3,
    long: f32,
    age: f32,
}

/// Where a shot struck somebody, and which way it went.
#[derive(Clone, Copy, Debug)]
struct Struck {
    at: V3,
    dir: V3,
}

/// What there is to fly against.
#[derive(Clone, Copy, Debug)]
pub struct Ground<'a> {
    walls: &'a [Aabb],
    /// How high each of them is seen, and what it is made of.
    tops: &'a [f64],
    surfaces: &'a [[u32; 6]],
    /// How bright something pale looks there.
    lit: f32,
    /// Whoever falls apart lies here if there is nothing else.
    floor: f32,
}

impl Ground<'_> {
    /// On a page there is only the floor somebody stands on.
    pub const PAGE: Ground<'static> = Ground { walls: &[], tops: &[], surfaces: &[], lit: 0.7, floor: 0.0 };
}

impl<'a> From<&'a World> for Ground<'a> {
    fn from(world: &'a World) -> Ground<'a> {
        let h = &world.map.head;
        Ground { walls: &world.walls, tops: &h.tops, surfaces: &h.surfaces, lit: h.lit, floor: f32::NEG_INFINITY }
    }
}

/// What there is to see of a kill.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shows {
    #[default]
    All,
    /// It is in our own head: only the parts.
    Parts,
    /// Nobody stands there.
    Burst,
}

/// What is known of a kill before anything of it is drawn.
#[derive(Clone, Copy, Debug)]
struct Killed {
    body: Fallen,
    rail: V3,
    head: bool,
    /// How much more than a plain kill it was, 0 to 3.
    grade: u8,
    shows: Shows,
    /// Of whoever did it.
    how: Finisher,
}

/// Lightning that jumps from one place to another.
#[derive(Clone, Copy, Debug)]
struct Arc {
    from: V3,
    to: V3,
    color: V3,
    wide: f32,
    /// How far it strays, in metres.
    jag: f32,
    age: f32,
    life: f32,
    /// It is another line thirty times a second.
    next: f32,
    bright: f32,
    at: [V3; JOINTS],
}

/// How much of it all there is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Much {
    pub calm: bool,
    /// Not on a slow machine.
    pub fine: bool,
}

/// How strong the shots and the kills are drawn: what the settings say (`fxLevels` in the web's
/// `fx/fx-settings.ts`). 1 is as they were made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Levels {
    /// Of our own beam: how wide, how bright, and how long it is there.
    pub width: f32,
    pub glow: f32,
    pub time: f32,
    /// How much comes off everybody else's shots, and of a kill.
    pub others: f32,
    pub kills: f32,
}

impl Default for Levels {
    fn default() -> Levels {
        Levels { width: 1.0, glow: 1.0, time: 1.0, others: 1.0, kills: 1.0 }
    }
}

pub struct Fx {
    scraps: Vec<Scrap>,
    blinks: Vec<Blink>,
    marks: Vec<Mark>,
    lamps: [Lamp; 2],
    wreckage: Vec<Wreckage>,
    wrecks: Vec<ig_render::Wreck>,
    beams: Vec<Beam>,
    rays: Vec<Ray>,
    kills: Vec<Killed>,
    dice: Dice,
    much: Much,
    eye: V3,
    paper: Paper,
    arcs: Vec<Arc>,
    moments: Moments,
    levels: Levels,
}

/// Pieces of one kind at once; more are not missed.
const MOST: usize = 2600;
const MOST_ARCS: usize = 20;
const MOST_RAYS: usize = 16;

impl Fx {
    pub fn new(much: Much) -> Fx {
        Fx {
            scraps: Vec::with_capacity(MOST),
            blinks: Vec::with_capacity(64),
            marks: Vec::with_capacity(MOST_MARKS),
            lamps: Default::default(),
            wreckage: Vec::with_capacity(8),
            wrecks: Vec::with_capacity(8),
            beams: Vec::new(),
            rays: Vec::with_capacity(MOST_RAYS),
            kills: Vec::with_capacity(8),
            dice: Dice::new(7),
            much,
            eye: [0.0; 3],
            paper: Paper::default(),
            arcs: Vec::with_capacity(MOST_ARCS),
            moments: Moments::default(),
            levels: Levels::default(),
        }
    }

    pub fn clear(&mut self) {
        *self = Fx { levels: self.levels, ..Fx::new(self.much) };
    }

    pub fn levels(&mut self, levels: Levels) {
        self.levels = levels;
    }

    /// Once a frame. `eye`: where it is seen from; what is far is drawn a little larger.
    pub fn step<'a>(&mut self, world: impl Into<Ground<'a>>, _: &Clips, eye: V3, much: Much, dt: f32) {
        self.go_on(world.into(), eye, much, dt);
    }

    /// The same for whoever has no clips.
    pub fn go_on(&mut self, world: Ground, eye: V3, much: Much, dt: f32) {
        (self.eye, self.much) = (eye, much);
        for k in std::mem::take(&mut self.kills) {
            self.kill(world, &k);
        }
        for b in &mut self.beams {
            b.age += dt;
        }
        self.beams.retain(|b| b.age < b.life);
        self.rays.iter_mut().for_each(|r| r.age += dt);
        self.rays.retain(|r| r.age < 0.7);
        self.scraps.iter_mut().for_each(|s| s.step(dt));
        self.scraps.retain(Scrap::lasts);
        self.strike_on(dt);
        self.blinks.iter_mut().for_each(|b| b.age += dt);
        self.blinks.retain(|b| b.age < b.life);
        self.marks.iter_mut().for_each(|m| m.age += dt);
        self.marks.retain(|m| m.age < Mark::lasts(m.hole));
        let mut wreckage = std::mem::take(&mut self.wreckage);
        // In small steps, for how high something bounces hangs on when it meets the floor.
        let steps = (dt * 240.0).ceil().max(1.0);
        for _ in 0..steps as u32 {
            wreckage.retain_mut(|w| w.step(self, dt / steps));
        }
        self.wreckage = wreckage;

        let (paper, moments) = (&mut self.paper, &mut self.moments);
        paper.clear();
        moments.clear();
        self.scraps.iter().for_each(|s| s.draw(paper, moments));
        for a in &self.arcs {
            let color = times(a.color, (1.0 - a.age / a.life) * a.bright);
            moments.things.bolt(&Bolt { at: a.at, color, wide: a.wide });
        }
        for b in &self.blinks {
            let u = b.age / b.life;
            let color = times(b.color, (1.0 - u).powf(b.fades));
            let to = if b.kind == Flash::Star { &mut paper.stars } else { &mut paper.lights };
            to.push(Facing::flash(b.at, b.size * (1.0 - b.shrink * u), b.turn, color, b.kind));
        }
        paper.marks.extend_from_slice(&self.marks);
        for (lamp, pulse) in self.lamps.iter_mut().zip(&mut paper.pulses) {
            lamp.age += dt;
            let left = (1.0 - lamp.age / lamp.life.max(1e-3)).max(0.0);
            let reach = if left > 0.0 { lamp.pulse.reach } else { 0.0 };
            *pulse = Pulse { color: times(lamp.pulse.color, left * left), reach, ..lamp.pulse };
        }
        self.wrecks.clear();
        for w in &self.wreckage {
            w.draw(&mut self.wrecks, &mut moments.dying);
        }
    }

    fn strike_on(&mut self, dt: f32) {
        self.arcs.iter_mut().for_each(|a| a.age += dt);
        self.arcs.retain(|a| a.age < a.life);
        for a in &mut self.arcs {
            a.next -= dt;
            if a.next <= 0.0 {
                a.next = 1.0 / 30.0;
                a.bright = 0.55 + self.dice.roll() as f32 * 0.45;
                a.at = jagged(&mut self.dice, a.from, a.to, a.jag);
            }
        }
    }

    pub fn paper(&self) -> &Paper {
        &self.paper
    }

    /// What is drawn by `ig_render::moments`.
    pub fn moments(&self) -> &Moments {
        &self.moments
    }

    /// For what else is there now besides what flies about.
    pub fn moments_mut(&mut self) -> &mut Moments {
        &mut self.moments
    }

    pub fn beams(&self) -> &[Beam] {
        &self.beams
    }

    pub fn wrecks(&self) -> &[ig_render::Wreck] {
        &self.wrecks
    }

    // --- what the others are made with

    /// 0 to 1.
    fn roll(&mut self) -> f32 {
        self.dice.roll() as f32
    }

    /// Fewer on a slow machine, half with calm effects.
    fn some(&self, count: f32, least: u32) -> u32 {
        let share = if self.much.fine { 1.0 } else { 0.5 } * if self.much.calm { 0.5 } else { 1.0 };
        ((count * share).round() as u32).max(least)
    }

    fn throw(&mut self, scrap: Scrap) {
        if self.scraps.len() < MOST {
            self.scraps.push(scrap);
        }
    }

    fn arc(&mut self, from: V3, to: V3, color: V3, [wide, life, jag]: [f32; 3]) {
        if self.arcs.len() < MOST_ARCS {
            let at = jagged(&mut self.dice, from, to, jag);
            self.arcs.push(Arc { from, to, color, wide, jag, age: 0.0, life, next: 1.0 / 30.0, bright: 1.0, at });
        }
    }

    /// Thrown along `axis` within `wide` of it: 0 is a line, 1 half a ball.
    fn thrown(&mut self, shape: Shape, at: V3, axis: V3, wide: f32, speed: f32) -> Scrap {
        Scrap::new(Kind::Solid(shape), at, self.way(axis, wide, speed))
    }

    fn way(&mut self, axis: V3, wide: f32, speed: f32) -> V3 {
        let [u, v] = across(axis);
        let (a, r) = (self.roll() * TAU, self.roll().sqrt() * wide);
        let f = (1.0 - r * r).max(0.0).sqrt();
        let (sin, cos) = a.sin_cos();
        std::array::from_fn(|i| (axis[i] * f + (u[i] * cos + v[i] * sin) * r) * speed)
    }

    fn any_way(&mut self) -> V3 {
        let v = [0; 3].map(|_| self.roll() - 0.5);
        unit(v)
    }

    /// Lies anyhow, and tumbles this fast.
    fn tumbling(&mut self, scrap: Scrap, spin: f32) -> Scrap {
        let (way, angle) = (self.any_way(), self.roll() * TAU);
        Scrap { turn: about(way, angle), axis: self.any_way(), spin, ..scrap }
    }

    fn glow(&mut self, kind: Flash, at: V3, size: f32, life: f32, color: V3, shrink: f32) {
        let turn = self.roll() * TAU;
        let fades = if kind == Flash::Star { 0.25 } else { 1.6 };
        self.blinks.push(Blink { kind, at, size, shrink, turn, color, age: 0.0, life, fades });
    }

    /// The star: there or not there, it doesn't fade.
    fn star(&mut self, at: V3, size: f32, life: f32, color: V3, gain: f32) {
        self.glow(Flash::Star, at, size, life, times(color, gain), -0.25);
    }

    /// Lights the place up for a moment. 0 is for the muzzle, 1 for what was hit. A brighter one
    /// that is still there stays.
    fn light(&mut self, which: usize, at: V3, color: V3, strong: f32, life: f32, reach: f32) {
        let lamp = &mut self.lamps[which];
        let left = (1.0 - lamp.age / lamp.life.max(1e-3)).max(0.0);
        let now = lamp.pulse.color.iter().fold(0.0f32, |m, v| m.max(*v)) * left * left;
        if self.much.fine && now <= strong {
            *lamp = Lamp { pulse: Pulse { at, color: times(color, strong), reach }, age: 0.0, life };
        }
    }

    /// Something that stays on a wall. `along`: the way it was thrown, or any.
    fn mark(&mut self, hit: &Meets, size: f32, color: V3, hole: bool, along: Option<V3>, delay: f32) {
        let most = if self.much.fine { MOST_MARKS } else { 16 };
        if self.marks.len() >= most {
            self.marks.remove(0);
        }
        let n = hit.normal;
        let any = self.any_way();
        let flat = |v: V3| add(v, n, -dot(v, n));
        let way = along.map(flat).filter(|v| length(*v) > 0.14).unwrap_or(flat(any));
        let right = unit(way);
        let up = cross(n, right);
        let at = add(hit.at, n, 0.012);
        let seed = self.roll() * TAU;
        let half = size / 2.0;
        self.marks.push(Mark {
            at,
            right: times(right, half),
            up: times(up, half),
            age: -delay,
            color,
            hole,
            seed,
            on: hit.on,
        });
    }

    /// Something flew by here. Whoever is found dead looks for it.
    fn noted(&mut self, from: V3, to: V3) {
        let way = sub(to, from);
        let long = length(way);
        if long > 1e-3 {
            if self.rays.len() >= MOST_RAYS {
                self.rays.remove(0);
            }
            self.rays.push(Ray { from, dir: times(way, 1.0 / long), long, age: 0.0 });
        }
    }

    /// The shot that struck a body with its middle at `p`: the closest lately.
    fn struck(&self, p: V3) -> Option<Struck> {
        let mut best: Option<(f32, Struck)> = None;
        for r in &self.rays {
            let along = dot(sub(p, r.from), r.dir).clamp(0.0, r.long);
            let near = add(r.from, r.dir, along);
            let off = sub(near, p);
            let far = length([off[0], off[1] * 0.8, off[2]]);
            // Of two as close, the later one.
            let score = far + r.age / 0.7;
            if along < 0.2 || far > 2.2 || best.is_some_and(|b| b.0 < score) {
                continue;
            }
            let inside = [off[0].clamp(-0.2, 0.2), off[1].clamp(-0.8, 0.85), off[2].clamp(-0.2, 0.2)];
            best = Some((score, Struck { at: add(p, inside, 1.0), dir: r.dir }));
        }
        best.map(|b| b.1)
    }
}

/// `lightningPath` in `fx/ribbon.ts`: it strays, but is pulled back to the line and ends where it should.
fn jagged(dice: &mut Dice, from: V3, to: V3, jag: f32) -> [V3; JOINTS] {
    let way = sub(to, from);
    let long = length(way).max(1e-3);
    let side = if way[1].abs() > 0.9 * long { [1.0, 0.0, 0.0] } else { unit([-way[2], 0.0, way[0]]) };
    let other = unit(cross(way, side));
    let mut off = [0.0f32; 2];
    std::array::from_fn(|i| {
        let t = i as f32 / (JOINTS - 1) as f32;
        off = off.map(|o| o * 0.45 + (dice.roll() as f32 - 0.5) * 2.0);
        let k = jag * (std::f32::consts::PI * t).sin();
        add(add(add(from, way, t), side, off[0] * k), other, off[1] * k)
    })
}

/// Where a straight line meets the map.
#[derive(Clone, Copy, Debug)]
struct Meets {
    at: V3,
    normal: V3,
    far: f32,
    which: usize,
    /// The box that is there, a little larger.
    on: [V3; 2],
}

fn meets(world: Ground, from: V3, dir: V3, most: f32) -> Option<Meets> {
    let wide = |v: V3| v.map(f64::from);
    let (far, normal, which) = nearest_wall(wide(from), wide(dir), world.walls)?;
    let far = far as f32;
    let at = add(from, dir, far);
    let Aabb { min, mut max } = world.walls[which];
    let top = world.tops.get(which).copied().unwrap_or(f64::INFINITY);
    // There is a wall, but nobody sees it.
    if far > most || f64::from(at[1]) > top + 0.02 {
        return None;
    }
    max[1] = max[1].min(top.max(min[1]));
    let on = [min.map(|v| v as f32 - 0.03), max.map(|v| v as f32 + 0.03)];
    Some(Meets { at, normal: normal.map(|v| v as f32), far, which, on })
}

/// The height of the floor under a point.
fn floor_under(world: Ground, at: V3) -> f32 {
    meets(world, add(at, UP, 0.05), DOWN, 9.0).map_or(f32::NEG_INFINITY, |m| m.at[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Much = Much { calm: false, fine: true };

    /// A kill five metres ahead, `after` seconds ago, at `fps`.
    fn kill(after: f32, fps: f32, much: Much) -> Fx {
        let world = World::load("nuketown").unwrap();
        let clips = Clips::new(&crate::picture::assets().unwrap().body);
        let mut fx = Fx::new(much);
        let eye = [0.6, 1.6, 20.0];
        let feet = [0.6, 0.0, 15.0];
        let to = [0.6, 1.0, 5.0];
        fx.shot(
            &world,
            Shot { eye, muzzle: [0.7, 1.4, 19.2], to, wall: true, ours: true, rail: crate::show::plain_rail() },
        );
        let dress = ig_render::Dress::plain([0.8, 0.1, 0.1], crate::show::plain_rail().glow);
        let mut them = ig_render::Figure::new(&dress, 0.0, false);
        them.stand(feet, 0.0, true, false, 0.0);
        let body = Fallen { vel: [3.0, 0.0, 0.0], ..them.fallen() };
        fx.killed(body, crate::show::plain_rail().glow, true, false);
        fx.graded(3);
        for _ in 0..(after * fps).round() as u32 {
            fx.step(&world, &clips, eye, much, 1.0 / fps);
        }
        fx
    }

    #[test]
    fn a_kill_is_bright_for_a_blink_and_then_out_of_the_way() {
        let now = kill(0.02, 250.0, ALL);
        assert!(!now.paper.stars.is_empty() && !now.paper.lights.is_empty() && now.paper.pulses[1].reach > 0.0);
        assert!(now.wrecks.len() == 1 && now.scraps.len() > 100, "{}", now.scraps.len());

        let soon = kill(0.1, 250.0, ALL);
        assert!(soon.paper.stars.is_empty() && soon.paper.lights.is_empty(), "no light after 0.1 s");
        assert!(soon.wrecks[0].glow == [0.0; 3]);

        let gone = kill(2.3, 250.0, ALL);
        assert!(gone.wrecks.is_empty() && gone.scraps.is_empty() && gone.beams.is_empty());
        assert!(!gone.marks.is_empty(), "paint stays a while");
    }

    #[test]
    fn calm_effects_have_no_light_and_slow_machines_fewer_parts() {
        let calm = kill(0.02, 250.0, Much { calm: true, fine: true });
        assert!(calm.paper.stars.is_empty() && calm.paper.lights.is_empty() && calm.wrecks[0].glow == [0.0; 3]);
        let (all, slow) = (kill(0.1, 250.0, ALL), kill(0.1, 250.0, Much { calm: false, fine: false }));
        assert!(slow.scraps.len() * 3 < all.scraps.len() * 2, "{} of {}", slow.scraps.len(), all.scraps.len());
    }

    #[test]
    fn nothing_flies_further_at_more_frames() {
        let far = |fps: f32| {
            let fx = kill(0.25, fps, ALL);
            let bones = &fx.wrecks[0].bones;
            assert!(bones.iter().all(|v| v.is_finite()));
            let at: Vec<V3> = bones.as_chunks::<12>().0.iter().map(|m| [m[3], m[7], m[11]]).collect();
            at
        };
        for (a, b) in far(60.0).iter().zip(far(1000.0)) {
            assert!(length(sub(*a, b)) < 0.15, "{a:?} {b:?}");
        }
    }
}
