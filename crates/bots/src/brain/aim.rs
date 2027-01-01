//! The crosshair. It chases where the bot believes its target to be, which trails the truth, and it
//! shoots when it covers that: so hits come out of how well it follows, and strafing beats a weak bot.

use ig_sim::constants::PLAYER_RADIUS;
use ig_sim::maths::{acos, atan, atan2, cos, exp, hypot, hypot3, max, min, or_one, sin};
use ig_sim::{Aabb, Vec3, ray_box};

use super::{Brain, CHEST, see};
use crate::{Chance, EYE, HEIGHT, Shot, Target, World, rand, wrap};

/// The sum of four rolls, near enough to a bell curve of width 1.
fn gauss(chance: Chance) -> f64 {
    (chance() + chance() + chance() + chance() - 2.0) * 1.732
}

fn tri(chance: Chance, most: f64) -> f64 {
    (chance() + chance() - 1.0) * most
}

/// Smoothing without overshoot and with a top speed, whatever the tick (Game Programming Gems 4,
/// 1.10). The new value and its speed.
fn smooth_damp(cur: f64, target: f64, vel: f64, time: f64, max_speed: f64, dt: f64) -> (f64, f64) {
    let t = max(1e-4, time);
    let omega = 2.0 / t;
    let x = omega * dt;
    let e = 1.0 / (1.0 + x + 0.48 * x * x + 0.235 * x * x * x);
    let most = max_speed * t;
    let change = max(-most, min(most, cur - target));
    let temp = (vel + omega * change) * dt;
    let v = (vel - omega * temp) * e;
    let out = (cur - change) + (change + temp) * e;
    if (target - cur > 0.0) == (out > target) {
        return (target, 0.0);
    }
    (out, v)
}

impl Brain {
    /// Its belief about the target: the truth, late, and how fast it thinks they are.
    pub(super) fn follow_target(&mut self, dt: f64, target: &Target, chance: Chance) {
        let v = see::of(&self.tracks, target.id).map_or([0.0; 3], |t| t.vel);
        if self.perc_id != Some(target.id) {
            self.perc_id = Some(target.id);
            self.perc = target.pos;
            self.perc_vel = [v[0] * 0.5, 0.0, v[2] * 0.5];
            // A flick: a fast move that lands a bit off, mostly short, and is then put right.
            let eye = self.eye();
            let (x, z) = (target.pos[0] - eye[0], target.pos[2] - eye[2]);
            let dy = wrap(atan2(x, z) - self.yaw);
            let dp = atan2(target.pos[1] + CHEST - eye[1], hypot(x, z)) - self.pitch;
            let fe = self.level.skill.flick_err;
            self.flick[0] = -dy * fe * rand(chance, -0.4, 1.0) + tri(chance, 0.01);
            self.flick[1] = -dp * fe * rand(chance, -0.5, 1.0) + tri(chance, 0.008);
            return;
        }
        let k = 1.0 - exp(-dt / self.level.skill.track_lag);
        for a in 0..3 {
            self.perc[a] += (target.pos[a] - self.perc[a]) * k;
            self.perc_vel[a] += (v[a] - self.perc_vel[a]) * k;
        }
    }

    fn aim_point(&self) -> Vec3 {
        let lead = self.level.skill.track_lag * self.level.skill.lead;
        [
            self.perc[0] + self.perc_vel[0] * lead,
            self.perc[1] + CHEST + max(-2.0, min(2.0, self.perc_vel[1] * lead * 0.5)),
            self.perc[2] + self.perc_vel[2] * lead,
        ]
    }

    pub(super) fn aim(&mut self, dt: f64, world: &World, target: Option<&Target>, chance: Chance) {
        let s = self.level.skill;
        let eye = self.eye();
        // A slow wobble that comes back to the middle: worse on the move, in the air and under fire.
        let speed = hypot(self.vel[0], self.vel[2]);
        let shake = 1.0
            + min(1.0, speed / 9.0) * 0.35
            + if self.on_ground { 0.0 } else { 0.5 }
            + if self.shot_at > 0.0 { 0.25 } else { 0.0 };
        const THETA: f64 = 3.0;
        let sigma = s.aim_noise * shake * (2.0 * THETA).sqrt();
        let sq = dt.sqrt();
        self.noise[0] += -THETA * self.noise[0] * dt + sigma * sq * gauss(chance);
        self.noise[1] += -THETA * self.noise[1] * dt + sigma * 0.7 * sq * gauss(chance);
        let settle = exp((-0.7 / s.aim_time) * dt);
        self.flick[0] *= settle;
        self.flick[1] *= settle;

        let (mut yaw, mut pitch) = (self.yaw, 0.0);
        let (mut time, mut max_speed) = (s.aim_time, s.aim_speed);
        let (mut ff_yaw, mut ff_pitch) = (0.0, 0.0);
        let at = target.filter(|t| see::of(&self.known, t.id).is_some_and(|m| self.clock >= m.notice_at));
        if let Some(target) = at {
            let p = self.aim_point();
            let h = hypot(p[0] - eye[0], p[2] - eye[2]);
            let clean_yaw = atan2(p[0] - eye[0], p[2] - eye[2]);
            let clean_pitch = atan2(p[1] - eye[1], h);
            // People make up for their own movement and follow a steady target without trailing it. The
            // trailing is in what it believes.
            match self.ff_yaw.filter(|_| self.ff_id == Some(target.id)) {
                None => {
                    self.ff_yaw_rate = 0.0;
                    self.ff_pitch_rate = 0.0;
                    self.ff_id = Some(target.id);
                }
                Some(last) => {
                    let k = 1.0 - exp(-20.0 * dt);
                    self.ff_yaw_rate += (wrap(clean_yaw - last) / dt - self.ff_yaw_rate) * k;
                    self.ff_pitch_rate += ((clean_pitch - self.ff_pitch) / dt - self.ff_pitch_rate) * k;
                }
            }
            self.ff_yaw = Some(clean_yaw);
            self.ff_pitch = clean_pitch;
            ff_yaw = max(-4.0, min(4.0, self.ff_yaw_rate)) * time;
            ff_pitch = max(-4.0, min(4.0, self.ff_pitch_rate)) * time;
            yaw = clean_yaw + self.noise[0] + self.flick[0];
            pitch = clean_pitch + self.noise[1] + self.flick[1];
        } else {
            self.ff_yaw = None;
            // At ease: at something of interest, else where it is going.
            time = max(0.22, s.aim_time * 2.0);
            max_speed = s.aim_speed * 0.6;
            if self.glance > 0.0 {
                self.glance -= dt;
            }
            let of_goal = |l: &super::Look| self.goal.is_some_and(|g| g.look.is_some() && g.number == l.goal);
            let look = self.look.filter(|l| self.glance > 0.0 || of_goal(l) || self.hold > 0.0);
            if let Some(super::Look { at: p, .. }) = look {
                let h = hypot(p[0] - eye[0], p[2] - eye[2]);
                if h > 0.5 {
                    yaw = atan2(p[0] - eye[0], p[2] - eye[2]) + self.noise[0];
                    pitch = atan2(p[1] - eye[1], h) * 0.8;
                }
            } else if let Some(node) = self.path.get(self.steer_at) {
                let p = world.nav.at(*node);
                let h = hypot(p[0] - eye[0], p[2] - eye[2]);
                if h > 1.0 {
                    yaw = atan2(p[0] - eye[0], p[2] - eye[2]);
                    pitch = max(-0.35, min(0.35, atan2(p[1] + EYE - eye[1], max(h, 6.0)))) * 0.6;
                }
            } else if speed > 1.5 {
                yaw = atan2(self.vel[0], self.vel[2]);
            }
        }
        let to = self.yaw + wrap(yaw + ff_yaw - self.yaw);
        (self.yaw, self.yaw_vel) = smooth_damp(self.yaw, to, self.yaw_vel, time, max_speed, dt);
        self.yaw = wrap(self.yaw);
        pitch = max(-1.3, min(1.3, pitch + ff_pitch));
        (self.pitch, self.pitch_vel) = smooth_damp(self.pitch, pitch, self.pitch_vel, time, max_speed, dt);
    }

    fn aim_dir(&self) -> Vec3 {
        let cp = cos(self.pitch);
        [sin(self.yaw) * cp, sin(self.pitch), cos(self.yaw) * cp]
    }

    /// Shoots once the crosshair covers where it believes the target to be and a human delay is over;
    /// or, out of patience, when it is at least close.
    pub(super) fn trigger(&mut self, dt: f64, world: &World, target: &Target, chance: Chance) -> Option<Shot> {
        see::of(&self.known, target.id).filter(|m| self.clock >= m.notice_at)?;
        if self.shoot_wait > 0.0 || target.invuln {
            self.click = None;
            self.off_target = 0.0;
            return None;
        }
        let s = self.level.skill;
        let eye = self.eye();
        let dir = self.aim_dir();
        let mut fire = false;
        if let Some(left) = self.click {
            self.click = Some(left - dt);
            fire = left - dt <= 0.0;
        } else {
            let tol = s.fire_tol;
            let c = self.perc;
            let wide = PLAYER_RADIUS;
            let body = Aabb {
                min: [c[0] - wide - tol, c[1] - tol * 0.5, c[2] - wide - tol],
                max: [c[0] + wide + tol, c[1] + HEIGHT + tol * 0.5, c[2] + wide + tol],
            };
            if ray_box(eye, dir, &body).is_some() {
                self.click = Some(rand(chance, s.click_delay[0], s.click_delay[1]));
            } else {
                self.off_target += dt;
                if self.off_target > s.patience {
                    let p = self.aim_point();
                    let to = [p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]];
                    let d = or_one(hypot3(to[0], to[1], to[2]));
                    let along = (to[0] * dir[0] + to[1] * dir[1] + to[2] * dir[2]) / d;
                    let err = acos(max(-1.0, min(1.0, along)));
                    fire = err < atan((wide + tol) / d) * 3.0 + 0.01;
                }
            }
        }
        if !fire {
            return None;
        }
        self.click = None;
        // Not into a wall right in front.
        let ahead = [eye[0] + dir[0] * 2.0, eye[1] + dir[1] * 2.0, eye[2] + dir[2] * 2.0];
        if !world.nav.index.segment_clear(eye, ahead, 0.0) {
            return None;
        }
        self.off_target = 0.0;
        self.shoot_wait = s.fire_cooldown * rand(chance, 0.92, 1.12);
        self.stats.shots += 1;
        Some(Shot { from: eye, dir })
    }
}
