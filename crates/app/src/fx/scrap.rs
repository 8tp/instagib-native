//! One thing in the air, and how it flies. `FxParticle` in `src/game/fx-pool.ts`.

use ig_render::moments::{Form, Moments};
use ig_render::{Bit, Facing, Flash, Paper, Shape};

use super::{Turn, UP, V3, WHITE, about, across, add, length, mix, rows, then, times, unit};

/// What a flying thing is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Solid(Shape),
    Thing(Form),
    /// A soft speck that always faces us.
    Light(Flash),
    Cloud,
}

#[derive(Clone, Copy, Debug)]
pub struct Scrap {
    pub kind: Kind,
    pub at: V3,
    pub vel: V3,
    pub size: V3,
    pub color: V3,
    /// What it becomes.
    pub ramp: Option<V3>,
    pub age: f32,
    /// Seconds until it is there, and from then until it is gone.
    pub delay: f32,
    pub life: f32,
    pub gravity: f32,
    pub drag: f32,
    /// Points the way it flies.
    pub along: bool,
    pub turn: Turn,
    pub axis: V3,
    pub spin: f32,
    /// Gets smaller at its end. Else it fades, if it is light, this quickly.
    pub shrinks: bool,
    pub fades: f32,
    /// Grows by this much of its size, this quickly.
    pub swell: [f32; 2],
    /// Or ever faster: by this power of e in a second.
    pub grows: f32,
    /// It can't sink below.
    pub floor: f32,
    /// How much of its speed is left when it comes off the floor.
    pub bounce: Option<f32>,
    /// It falls open round its axis, this far and in so many seconds.
    pub hinge: Option<[f32; 2]>,
    /// How far it has turned.
    pub turned: f32,
}

impl Scrap {
    pub fn new(kind: Kind, at: V3, vel: V3) -> Scrap {
        Scrap {
            kind,
            at,
            vel,
            size: [1.0; 3],
            color: WHITE,
            ramp: None,
            age: 0.0,
            delay: 0.0,
            life: 0.2,
            gravity: 0.0,
            drag: 0.0,
            along: false,
            turn: [0.0, 0.0, 0.0, 1.0],
            axis: UP,
            spin: 0.0,
            shrinks: true,
            fades: 1.0,
            swell: [0.0, 7.0],
            grows: 0.0,
            floor: f32::NEG_INFINITY,
            bounce: None,
            hinge: None,
            turned: 0.0,
        }
    }

    pub fn step(&mut self, dt: f32) {
        self.age += dt;
        let t = self.age - self.delay;
        if t <= 0.0 {
            return;
        }
        let dt = dt.min(t);
        // Exactly, whatever the length of a frame.
        if self.drag > 0.0 {
            let keeps = (-self.drag * dt).exp();
            let f = (1.0 - keeps) / self.drag;
            let falls = self.gravity / self.drag;
            self.at = add(self.at, self.vel, f);
            self.at[1] += falls * (f - dt);
            self.vel = times(self.vel, keeps);
            self.vel[1] -= falls * (1.0 - keeps);
        } else {
            self.at = add(self.at, self.vel, dt);
            self.at[1] -= self.gravity * dt * dt / 2.0;
            self.vel[1] -= self.gravity * dt;
        }
        self.turned += self.spin * dt;
        if let Some([far, seconds]) = self.hinge {
            // With a small bounce when it lies flat.
            let h = t / seconds;
            let open =
                if h < 1.0 { h * h } else { 1.0 - 0.16 * ((h - 1.0) * 5.0).sin().abs() * (-(h - 1.0) * 3.0).exp() };
            self.turned = far * open;
        }
        let low = self.floor + self.size[1] / 2.0;
        if self.at[1] >= low {
            return;
        }
        self.at[1] = low;
        let Some(bounce) = self.bounce else { return };
        let (mut slows, mut spins) = ((-8.0 * dt).exp(), (-8.0 * dt).exp());
        if self.vel[1] < 0.0 {
            self.vel[1] *= -bounce;
            if self.vel[1] < 0.4 {
                self.vel[1] = 0.0;
            }
            (slows, spins) = ((-6.0 * dt).exp() * 0.7, 0.55);
        }
        (self.vel[0], self.vel[2]) = (self.vel[0] * slows, self.vel[2] * slows);
        self.spin *= spins;
    }

    /// Whether anything of it is still to come.
    pub fn lasts(&self) -> bool {
        self.age < self.delay + self.life
    }

    pub fn draw(&self, paper: &mut Paper, moments: &mut Moments) {
        let t = self.age - self.delay;
        if t < 0.0 {
            return;
        }
        let u = (t / self.life).min(1.0);
        let mut k = 1.0 + self.swell[0] * (1.0 - (-self.swell[1] * t).exp());
        if self.grows != 0.0 {
            k *= (self.grows * t).exp();
        }
        if self.shrinks {
            let s = ((1.0 - u) / 0.35).min(1.0);
            k *= s * s * (3.0 - 2.0 * s);
        }
        let mut color = self.ramp.map_or(self.color, |to| mix(self.color, to, u));
        if self.kind == Kind::Cloud {
            return paper.clouds.push(Facing::cloud(self.at, self.size[0] * k, self.turned, color, true));
        }
        if !self.shrinks {
            color = times(color, if self.fades == 1.0 { 1.0 - u } else { (1.0 - u).powf(self.fades) });
        }
        if let Kind::Light(what) = self.kind {
            return paper.lights.push(Facing::flash(self.at, self.size[0] * k, self.turned, color, what));
        }
        let way = if self.along {
            let z = if length(self.vel) > 1e-6 { unit(self.vel) } else { [0.0, 0.0, 1.0] };
            let [x, y] = across(z);
            std::array::from_fn(|r| [x[r], y[r], z[r]])
        } else {
            rows(then(about(self.axis, self.turned), self.turn))
        };
        let place = std::array::from_fn(|r: usize| {
            let s = |c: usize| way[r][c] * self.size[c] * k;
            [s(0), s(1), s(2), self.at[r]]
        });
        match self.kind {
            Kind::Solid(shape) => {
                paper.bits[shape as usize].push(Bit { place, color: [color[0], color[1], color[2], 0.0] });
            }
            Kind::Thing(form) => moments.things.put(form, place, color),
            Kind::Cloud | Kind::Light(_) => {}
        }
    }
}
