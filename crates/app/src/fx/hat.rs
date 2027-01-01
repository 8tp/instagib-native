//! Somebody's hat, without them (`src/game/character/flying-hat.ts`).

use ig_render::{Mat4, turn_of};

use super::{Turn, V3, about, add, dot, length, rows, then, times, unit};

/// About how large a hat is.
const BRIM: f32 = 0.17;

/// It comes off, turns over in the air, bounces, and rolls away on its brim.
pub(super) struct Hat {
    at: V3,
    vel: V3,
    turn: Turn,
    spin: V3,
}

impl Hat {
    /// `dice`: 0 to 1, and how it turns like a plate.
    pub fn new(place: &Mat4, vel: V3, dice: f32, plate: f32) -> Hat {
        // Over backwards.
        let over = [vel[2], 0.0, -vel[0]];
        let over = if dot(over, over) < 0.1 { [1.0, 0.0, 0.0] } else { unit(over) };
        let spin = add(times(over, -(7.0 + dice * 5.0)), [0.0, 1.0, 0.0], plate);
        let m = place;
        let turn = turn_of(m);
        Hat { at: [m[3][0], m[3][1], m[3][2]], vel, turn, spin }
    }

    fn up(&self) -> V3 {
        let m = rows(self.turn);
        [m[0][1], m[1][1], m[2][1]]
    }

    pub fn step(&mut self, dt: f32, floor: f32) {
        self.vel[1] -= 17.0 * dt;
        self.vel = times(self.vel, (-0.35 * dt).exp());
        self.at = add(self.at, self.vel, dt);
        // On its brim it stands higher than lying flat.
        let up = self.up();
        let low = floor + 0.02 + BRIM * (1.0 - up[1] * up[1]).max(0.0).sqrt();
        let mut falls = 0.0;
        if self.at[1] < low {
            self.at[1] = low;
            if self.vel[1] < 0.0 {
                self.vel[1] = if self.vel[1] < -1.2 { -self.vel[1] * 0.42 } else { 0.0 };
            }
            let fast = self.vel[0].hypot(self.vel[2]);
            let slower = (-1.5 * dt).exp();
            (self.vel[0], self.vel[2]) = (self.vel[0] * slower, self.vel[2] * slower);
            if fast > 0.5 {
                self.spin = times([self.vel[2], 0.0, -self.vel[0]], 1.0 / BRIM);
            } else {
                self.spin = times(self.spin, (-9.0 * dt).exp());
                falls = 1.0 - (-7.0 * dt).exp();
            }
        }
        let fast = length(self.spin);
        if fast > 1e-3 {
            self.turn = then(about(times(self.spin, 1.0 / fast), fast * dt), self.turn);
        }
        // At last it falls over onto its flat side.
        let up = self.up();
        let side = [-up[2] * up[1].signum(), 0.0, up[0] * up[1].signum()];
        let off = length(side);
        if falls > 0.0 && off > 1e-3 {
            self.turn = then(about(times(side, 1.0 / off), off.min(1.0).asin() * falls), self.turn);
        }
    }

    pub fn place(&self, size: f32) -> Mat4 {
        let m = rows(self.turn);
        let column = |c: usize| [m[0][c] * size, m[1][c] * size, m[2][c] * size, 0.0];
        [column(0), column(1), column(2), [self.at[0], self.at[1], self.at[2], 1.0]]
    }
}
