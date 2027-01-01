//! How a resident minds who is near: it turns its head to them, and greets them once.

use ig_sim::Vec3;

use crate::view::{PI, eased, len, minus, round, towards};

/// Turns its head to whoever is this near, and greets them from here.
const HEEDS: f64 = 4.5;
const GREETS: f64 = 3.2;
/// Then it has seen enough of them.
const BORED: f64 = 7.0;
const AGAIN: f64 = 40.0;
pub const GREETING: f64 = 2.2;
const HEAD_YAW: f64 = 1.15;
const HEAD_UP: f64 = 0.45;

#[derive(Clone, Copy, Debug, Default)]
pub struct Greet {
    /// How its head is turned, and up.
    pub head: [f64; 2],
    /// When it last greeted somebody.
    pub hello: Option<f64>,
    /// For so long somebody has been near.
    company: f64,
}

/// One of them, a step later.
#[derive(Clone, Copy, Debug)]
pub struct Near {
    pub feet: Vec3,
    pub yaw: f64,
    /// The feet of whoever is nearest, and a battle it looks at.
    pub person: Option<Vec3>,
    pub show: Option<Vec3>,
    /// Something is done once just now, which goes on before a greeting.
    pub once: bool,
}

impl Greet {
    pub fn greets(&self, now: f64) -> Option<f64> {
        self.hello.map(|at| now - at).filter(|t| *t < GREETING)
    }

    pub fn step(&mut self, near: &Near, now: f64, dt: f64) {
        let to = match near.show {
            Some(show) => watch(near, show),
            None => self.heed(near, now, dt),
        };
        for (head, to) in self.head.iter_mut().zip(to) {
            *head = eased(*head, to, 6.0, dt);
        }
    }

    fn heed(&mut self, near: &Near, now: f64, dt: f64) -> [f64; 2] {
        let Some((to, far)) = near.person.map(|p| (p, len(minus(p, near.feet)))).filter(|(_, far)| *far <= HEEDS)
        else {
            self.company = (self.company - dt).max(0.0);
            return [0.0; 2];
        };
        self.company = (self.company + dt).min(BORED + 3.0);
        let yaw = round(towards(near.feet, to) - near.yaw);
        let again = self.hello.is_none_or(|at| now - at > AGAIN);
        let fresh = self.company > 0.3 && self.company < BORED;
        if far < GREETS && again && fresh && yaw.abs() < 1.6 && !near.once {
            self.hello = Some(now);
        }
        if self.company > BORED || yaw.abs() > 2.0 {
            return [0.0; 2];
        }
        let up = (to[1] - near.feet[1]).atan2(far.max(0.5));
        [yaw.clamp(-HEAD_YAW, HEAD_YAW), up.clamp(-HEAD_UP, HEAD_UP)]
    }
}

fn watch(near: &Near, show: Vec3) -> [f64; 2] {
    let yaw = round(towards(near.feet, show) - near.yaw);
    if yaw.abs() > 2.0 {
        return [0.0; 2];
    }
    let level = (show[0] - near.feet[0]).hypot(show[2] - near.feet[2]);
    let up = (show[1] + 1.2 - near.feet[1] - 1.6).atan2(level);
    [yaw.clamp(-HEAD_YAW, HEAD_YAW), up.clamp(-HEAD_UP, HEAD_UP)]
}

// Half a turn is as far as anything can be off.
const _: () = assert!(HEAD_YAW < PI);
