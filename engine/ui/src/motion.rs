//! Springs and timed curves. Nothing here reads a clock: the caller passes the time.

/// How a value gets to its target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Motion {
    /// Jumps there.
    Snap,
    /// Moves along a curve for a fixed time.
    Timed {
        ms: f32,
        curve: Curve,
        delay_ms: f32,
    },
    /// Pulled by a spring. Keeps its speed when the target changes mid-way.
    Spring { stiffness: f32, damping: f32 },
}

impl Motion {
    /// The house curve: quick start, long settle.
    pub const fn glide(ms: f32) -> Motion {
        Motion::Timed {
            ms,
            curve: Curve::GLIDE,
            delay_ms: 0.0,
        }
    }
    pub const fn linear(ms: f32) -> Motion {
        Motion::Timed {
            ms,
            curve: Curve::Linear,
            delay_ms: 0.0,
        }
    }
    pub const fn curve(ms: f32, curve: Curve) -> Motion {
        Motion::Timed {
            ms,
            curve,
            delay_ms: 0.0,
        }
    }
    /// Reaches the target in about `ms`. `bounce` 0 never overshoots, 0.5 is lively.
    pub fn spring(ms: f32, bounce: f32) -> Motion {
        let omega = std::f32::consts::TAU / (ms.max(1.0) / 1000.0);
        Motion::Spring {
            stiffness: omega * omega,
            damping: 2.0 * (1.0 - bounce.clamp(0.0, 0.95)) * omega,
        }
    }
    pub fn delay(self, delay_ms: f32) -> Motion {
        match self {
            Motion::Timed { ms, curve, .. } => Motion::Timed {
                ms,
                curve,
                delay_ms,
            },
            other => other,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    Linear,
    /// The two control points of a CSS `cubic-bezier`.
    Bezier(f32, f32, f32, f32),
}

impl Curve {
    pub const GLIDE: Curve = Curve::Bezier(0.16, 0.0, 0.10, 1.0);
    pub const IN_OUT: Curve = Curve::Bezier(0.76, 0.0, 0.24, 1.0);
    pub const OUT: Curve = Curve::Bezier(0.0, 0.0, 0.2, 1.0);
    /// Goes about a tenth past the target, then settles.
    pub const OVERSHOOT: Curve = Curve::Bezier(0.34, 1.56, 0.64, 1.0);

    pub fn at(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Curve::Linear => t,
            Curve::Bezier(x1, y1, x2, y2) => {
                if t == 0.0 || t == 1.0 {
                    return t;
                }
                bezier(y1, y2, solve_bezier_x(x1, x2, t))
            }
        }
    }
}

fn bezier(p1: f32, p2: f32, u: f32) -> f32 {
    let v = 1.0 - u;
    3.0 * v * v * u * p1 + 3.0 * v * u * u * p2 + u * u * u
}

/// Bisection: the house curve is too flat near its ends for Newton to be safe.
fn solve_bezier_x(x1: f32, x2: f32, x: f32) -> f32 {
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..18 {
        let mid = 0.5 * (lo + hi);
        if bezier(x1, x2, mid) < x {
            lo = mid
        } else {
            hi = mid
        }
    }
    0.5 * (lo + hi)
}

/// Up to four numbers moving together: a value, a point, a colour or a rectangle.
#[derive(Clone, Copy, Debug)]
pub struct Anim {
    from: [f32; 4],
    pub to: [f32; 4],
    pub now: [f32; 4],
    velocity: [f32; 4],
    start: f64,
    last: f64,
    motion: Motion,
    pub done: bool,
}

/// Below this a spring has visibly arrived: a tenth of a pixel, or no step of an 8-bit colour.
const REST: f32 = 0.001;

impl Anim {
    pub fn at(v: [f32; 4], time: f64) -> Anim {
        Anim {
            from: v,
            to: v,
            now: v,
            velocity: [0.0; 4],
            start: time,
            last: time,
            motion: Motion::Snap,
            done: true,
        }
    }

    pub fn set_target(&mut self, to: [f32; 4], motion: Motion, time: f64) {
        if self.to == to {
            return;
        }
        if self.done {
            self.last = time;
        }
        *self = Anim {
            from: self.now,
            to,
            start: time,
            motion,
            done: false,
            ..*self
        };
    }

    pub fn step(&mut self, time: f64) -> [f32; 4] {
        if self.done {
            return self.now;
        }
        match self.motion {
            Motion::Snap => self.finish(),
            Motion::Timed {
                ms,
                curve,
                delay_ms,
            } => {
                let t = ((time - self.start) * 1000.0) as f32 - delay_ms;
                if t >= ms {
                    self.finish();
                } else {
                    let k = curve.at(t / ms.max(0.001));
                    for i in 0..4 {
                        self.now[i] = self.from[i] + (self.to[i] - self.from[i]) * k;
                    }
                }
            }
            Motion::Spring { stiffness, damping } => self.step_spring(stiffness, damping, time),
        }
        self.last = time;
        self.now
    }

    fn step_spring(&mut self, k: f32, c: f32, time: f64) {
        // A long gap (a hidden window) must not make the spring explode.
        let mut left = ((time - self.last) as f32).clamp(0.0, 0.25);
        while left > 0.0 {
            let dt = left.min(1.0 / 480.0);
            left -= dt;
            for i in 0..4 {
                let force = (self.to[i] - self.now[i]) * k - self.velocity[i] * c;
                self.velocity[i] += force * dt;
                self.now[i] += self.velocity[i] * dt;
            }
        }
        let still = (0..4).all(|i| {
            (self.to[i] - self.now[i]).abs() < REST && self.velocity[i].abs() < REST * 20.0
        });
        if still {
            self.finish();
        }
    }

    fn finish(&mut self) {
        self.now = self.to;
        self.velocity = [0.0; 4];
        self.done = true;
    }
}

/// How something appears or leaves. Under reduced motion only the fade remains.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transition {
    pub motion: Motion,
    /// Where it comes from, or goes to, in logical pixels.
    pub offset: crate::geom::Vec2,
    pub scale: f32,
    pub fade: bool,
}

impl Transition {
    pub const fn fade(ms: f32) -> Transition {
        Transition {
            motion: Motion::glide(ms),
            offset: crate::geom::vec2(0.0, 0.0),
            scale: 1.0,
            fade: true,
        }
    }
    pub const fn slide(x: f32, y: f32, ms: f32) -> Transition {
        Transition {
            motion: Motion::glide(ms),
            offset: crate::geom::vec2(x, y),
            scale: 1.0,
            fade: true,
        }
    }
    pub const fn pop(scale: f32, ms: f32) -> Transition {
        Transition {
            motion: Motion::curve(ms, Curve::OVERSHOOT),
            offset: crate::geom::vec2(0.0, 0.0),
            scale,
            fade: true,
        }
    }
    /// Keeps the movement but not the fade, for panels that slide in from an edge.
    pub const fn solid(mut self) -> Transition {
        self.fade = false;
        self
    }
    pub fn delay(mut self, ms: f32) -> Transition {
        self.motion = self.motion.delay(ms);
        self
    }
    pub(crate) fn reduced(mut self) -> Transition {
        self.offset = crate::geom::Vec2::ZERO;
        self.scale = 1.0;
        self.fade = true;
        if let Motion::Spring { .. } = self.motion {
            self.motion = Motion::glide(160.0);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_start_and_end_on_the_ends() {
        for c in [
            Curve::GLIDE,
            Curve::IN_OUT,
            Curve::OUT,
            Curve::OVERSHOOT,
            Curve::Linear,
        ] {
            assert_eq!(c.at(0.0), 0.0);
            assert_eq!(c.at(1.0), 1.0);
        }
        assert!((Curve::IN_OUT.at(0.5) - 0.5).abs() < 0.01);
    }

    #[test]
    fn springs_settle_at_any_frame_rate() {
        for hz in [30.0, 60.0, 240.0, 3000.0] {
            let mut a = Anim::at([0.0; 4], 0.0);
            a.set_target([100.0, 0.0, 0.0, 0.0], Motion::spring(300.0, 0.2), 0.0);
            let mut t = 0.0;
            while !a.done && t < 5.0 {
                t += 1.0 / hz;
                a.step(t);
            }
            assert!(
                a.done && a.now[0] == 100.0,
                "{hz} Hz ended at {:?} after {t}",
                a.now
            );
        }
    }

    #[test]
    fn a_timed_move_retargets_from_where_it_is() {
        let mut a = Anim::at([0.0; 4], 0.0);
        a.set_target([10.0; 4], Motion::linear(100.0), 0.0);
        a.step(0.05);
        a.set_target([0.0; 4], Motion::linear(100.0), 0.05);
        assert!((a.step(0.05)[0] - 5.0).abs() < 0.01);
        assert_eq!(a.step(0.2)[0], 0.0);
    }
}
