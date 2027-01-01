//! Somebody was shot (`killBlast` in `src/game/fx/finishers.ts`): what is known of it, and what every
//! finisher has. All are made by one hand: a star and a flare of light for the first 80 ms, then only
//! solid paper and paint, thrown wide across the shot. The place where the robot stood is open again
//! at once, whoever stands behind it. None is brighter, larger or longer than the one everybody has.

use ig_render::Fallen;
use ig_render::moments::tables;

use super::wreck::Wreckage;
use super::{
    AMBER, Finisher, Fx, Ground, INK, Killed, Shows, Struck, UP, V3, WHITE, add, floor_under, length, mix, sub, times,
    unit,
};

pub(super) const GOLD: V3 = [1.0, 0.434, 0.0];
const PALE_GOLD: V3 = [1.0, 0.745, 0.195];

/// How large a kill is drawn: the further away the larger, so that at 20 m it is still two and a
/// half robots high. On the screen it is never larger than at 8 m.
pub(super) fn scale(far: f32) -> f32 {
    let t = ((far - 17.0) / 7.0).clamp(0.0, 1.0);
    (0.63 + far * 0.047).clamp(0.8, 2.3) * (1.0 + 0.33 * t * t * (3.0 - 2.0 * t))
}

/// Every rail bursts equally bright: to full strength, and then to the brightness of the blue one.
pub(super) fn even(c: V3) -> V3 {
    const KEY: f32 = 0.35;
    let c = times(c, 1.0 / c.iter().fold(1e-3f32, |m, v| m.max(*v)));
    let light = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    if light > KEY { times(c, KEY / light) } else { mix(c, WHITE, (KEY - light) / (1.0 - light)) }
}

/// The kill that is being drawn.
pub(super) struct Blast<'a> {
    pub fx: &'a mut Fx,
    pub at: V3,
    /// The height of the splash: the body, also when the head was hit.
    pub mid: V3,
    /// The way the rail went.
    pub dir: V3,
    pub size: f32,
    /// How many more parts.
    pub more: f32,
    pub head: bool,
    /// How much more than a plain kill it was.
    pub grade: u8,
    pub lit: f32,
    pub floor: f32,
    pub rail: V3,
    pub heart: V3,
    pub body: V3,
    pub shade: V3,
    /// Stands out against the body.
    pub mate: V3,
}

impl Fx {
    /// Somebody was shot, by nobody in particular. What is drawn of it starts with the next step, when
    /// more is known.
    pub fn killed(&mut self, body: Fallen, rail: V3, head: bool, us: bool) {
        self.killed_by(Finisher::Pulse, body, rail, head, if us { Shows::Parts } else { Shows::All });
    }

    /// By somebody who has this finisher, and a rail in this colour.
    pub fn killed_by(&mut self, how: Finisher, body: Fallen, rail: V3, head: bool, shows: Shows) {
        self.kills.push(Killed { body, rail, head, shows, grade: 0, how });
    }

    /// Our last kill was more than a plain one: 1 to 3.
    pub fn graded(&mut self, grade: u8) {
        if let Some(k) = self.kills.last_mut() {
            k.grade = k.grade.max(grade.min(3));
        }
    }

    pub(super) fn kill(&mut self, world: Ground, k: &Killed) {
        let middle = add(k.body.feet, UP, 0.9);
        let hit = self.struck(middle);
        let size = scale(length(sub(middle, self.eye)));
        let floor = floor_under(world, middle).max(world.floor);
        if k.shows != Shows::Burst {
            let wreck = Wreckage::new(self, k, hit, size, floor);
            self.wreckage.push(wreck);
        }
        if k.shows == Shows::Parts {
            return;
        }
        // Nobody's rail: away from whoever looks.
        let hit = hit.unwrap_or_else(|| {
            let way = sub(middle, self.eye);
            Struck { at: add(middle, UP, 0.2), dir: unit([way[0], 0.0, way[2]]) }
        });
        let lit = world.lit;
        let body = k.body.dress.paint.color;
        let rail = even(k.rail);
        let grade = f32::from(k.grade);
        let at = hit.at;
        let mut blast = Blast {
            at,
            mid: if k.head { add(at, UP, -0.35) } else { at },
            dir: hit.dir,
            size: size * (1.0 + 0.09 * grade) * if k.head { 1.1 } else { 1.0 },
            more: self.levels.kills * (1.0 + 0.3 * grade + if k.head { 0.2 } else { 0.0 }),
            head: k.head,
            grade: k.grade,
            lit,
            floor: floor_under(world, at),
            rail,
            heart: mix(if k.head { AMBER } else { rail }, WHITE, 0.6),
            body,
            shade: times(body, 0.3),
            mate: if lit > 0.65 { mix(times(body, 0.16), INK, 0.3) } else { [0.9, 0.88, 0.82] },
            fx: self,
        };
        blast.finish(k.how, world);
        blast.extra();
    }
}

impl Blast<'_> {
    /// Whatever the finisher.
    fn extra(&mut self) {
        if self.head {
            // Straight up, like a cork: gold.
            let (d, up) = (self.dir, self.at);
            let gold = [GOLD, GOLD, PALE_GOLD, self.mate];
            let way = unit([d[0] * 0.25, 1.0, d[2] * 0.25]);
            self.darts(&gold, 14.0, (up, way, 0.36), 3.1, 1.2, 0.0);
            self.drops(&gold, 14.0, (up, way, 0.32), 2.9, 2.5, 1.15);
        }
        // First blood, a chain, a streak: scraps of paper in the rail's colour come down.
        if self.grade > 0 && self.fx.much.fine && !self.fx.much.calm {
            let count = 9.0 * f32::from(self.grade) * self.fx.levels.kills;
            self.scraps(&[WHITE, self.rail, AMBER], count, (UP, 0.95), 1.0, 1.0, 4.5);
        }
    }

    /// The colours of a finisher, and how many of the twelve there is room for.
    pub(super) fn set(name: &str) -> &'static [V3] {
        tables().set(name)
    }
}
