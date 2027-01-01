//! How the gun moves in our hands: it swings with the steps, trails the mouse, dips on a landing, kicks
//! with a shot and gives a little to the hand that works it; and its short moves, as a look at it.
//! Nothing here touches the aim. Ported from the web game's `src/game/viewmodel-motion.ts`, with its own
//! numbers.

use std::f32::consts::{PI, TAU};

use ig_render::moments::clips::{self, Clip, HeldTables, Playing};
use ig_render::moments::tables;
use ig_render::{Mat4, Trigger, placed};

/// A spring that is right after any time step.
#[derive(Clone, Copy, Debug, Default)]
struct Spring {
    x: f32,
    v: f32,
}

impl Spring {
    fn step(&mut self, target: f32, omega: f32, zeta: f32, dt: f32) -> f32 {
        let d = self.x - target;
        let (xp, xv, vp, vv);
        if zeta >= 1.0 {
            let e = (-omega * dt).exp();
            (xp, xv) = (e * (1.0 + omega * dt), e * dt);
            (vp, vv) = (-e * omega * omega * dt, e * (1.0 - omega * dt));
        } else {
            let wd = omega * (1.0 - zeta * zeta).sqrt();
            let e = (-zeta * omega * dt).exp();
            let (c, s) = ((wd * dt).cos(), (wd * dt).sin() / wd);
            (xp, xv) = (e * (c + zeta * omega * s), e * s);
            (vp, vv) = (-e * omega * omega * s, e * (c - zeta * omega * s));
        }
        self.x = target + d * xp + self.v * xv;
        self.v = d * vp + self.v * vv;
        self.x
    }
}

/// What the body does this frame.
#[derive(Clone, Copy, Debug)]
pub struct Moving {
    pub dt: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub speed: f32,
    /// Towards our right, and up.
    pub sideways: f32,
    pub upward: f32,
    pub grounded: bool,
    /// 0 to 1.
    pub zoom: f32,
    /// Off what we look at a boost would go now.
    pub boosts: bool,
    /// 0 dry, 1 swimming.
    pub water: f32,
    pub trigger: Trigger,
    /// Somebody is at the mouse: otherwise nothing is played with idle hands.
    pub ours: bool,
}

impl Moving {
    /// Nothing moves, and the gun is ready.
    pub const STILL: Moving = Moving {
        dt: 0.0,
        yaw: 0.0,
        pitch: 0.0,
        speed: 0.0,
        sideways: 0.0,
        upward: 0.0,
        grounded: true,
        zoom: 0.0,
        boosts: false,
        water: 0.0,
        trigger: Trigger::READY,
        ours: false,
    };
}

/// How it is held: the player's choice, and what the game has to say to it.
#[derive(Clone, Copy, Debug)]
pub struct Way {
    /// With our robot's hands on it.
    pub hands: bool,
    /// 0 to 1: how much it moves. The kick of a shot and the zoom stay.
    pub lively: f32,
    /// Right, up and away.
    pub offset: [f32; 3],
    /// Without what flies about.
    pub calm: bool,
}

impl Default for Way {
    fn default() -> Way {
        Way { hands: true, lively: 1.0, offset: [0.0; 3], calm: false }
    }
}

/// The gun in this picture.
#[derive(Clone, Copy, Debug)]
pub struct Posed {
    /// From its space to the camera's.
    pub place: Mat4,
    /// How far the landing tips the camera, in radians.
    pub dip: f32,
    /// What our arms feel of it: how far it hangs back in the air, 0 to 1, and the swing of the steps.
    pub air: f32,
    pub swing: f32,
    /// Seconds without doing anything.
    pub quiet: f32,
}

/// The short move that is on.
#[derive(Clone, Copy, Debug)]
struct Move {
    clip: &'static Clip,
    at: f32,
    rate: f32,
    size: f32,
    /// How much of it the gun does, and the hands. A shot ends the first at once.
    gun: f32,
    hands: f32,
    /// How fast it goes away; 0: it does not.
    out: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Motion {
    time: f32,
    look: Option<[f32; 2]>,
    bob: f32,
    bob_size: f32,
    wet: f32,
    sway: [Spring; 5],
    land: Spring,
    lean: Spring,
    dash: [Spring; 2],
    air: Spring,
    brace: Spring,
    lock: Spring,
    charging: bool,
    kick: f32,
    settle: Spring,
    side: f32,
    pub flare: f32,
    /// How bright its lit parts are (`viewmodelGlow` in game.ts).
    lit: f32,
    tuck: f32,
    now: Option<Move>,
    /// How far a look at the gun is held down, off the crosshair, and that it is to be.
    low: f32,
    lowered: bool,
    quiet: f32,
    next: f32,
    fidgets: usize,
    finish: Option<u16>,
    touch: Option<&'static Clip>,
    slaps: bool,
    /// Seconds since the gun came up.
    up: f32,
    way: Way,
}

fn of() -> &'static HeldTables {
    tables().held()
}

fn step01(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Motion {
    pub fn held(&mut self, way: Way) {
        self.way = way;
    }

    /// The gun in the hands now, by its finish.
    pub fn take(&mut self, finish: u16) {
        if self.finish != Some(finish) {
            (self.finish, self.touch, self.slaps) = (Some(finish), of().touch(finish), clips::slapped(finish));
        }
    }

    fn play(&mut self, clip: &'static Clip, size: f32, rate: f32) {
        self.now = Some(Move { clip, at: 0.0, rate, size, gun: 1.0, hands: 1.0, out: 0.0 });
    }

    fn stop(&mut self, rate: f32, gun_too: bool) {
        if let Some(now) = &mut self.now {
            now.gun = if gun_too { 0.0 } else { now.gun };
            now.out = now.out.max(rate);
        }
    }

    /// Somebody looks their gun over.
    pub fn inspecting(&self) -> bool {
        let all = &of().clips;
        self.now.is_some_and(|n| std::ptr::eq(n.clip, &all.inspect) || std::ptr::eq(n.clip, &all.inspect_bare))
    }

    /// Begins to look the gun over; who moves holds it low. Not before it has come up: a key that was hit
    /// while we were dead would hold it side-on for three seconds of the run.
    pub fn inspect(&mut self, moving: bool) -> bool {
        if self.inspecting() || self.up < of().in_hand {
            return false;
        }
        let calm = self.way.calm || self.way.lively < 0.5;
        let all = &of().clips;
        let clip = if self.way.hands { &all.inspect } else { &all.inspect_bare };
        self.play(clip, if calm { 0.5 } else { 1.0 }, if calm { 1.0 / 0.65 } else { 1.0 });
        (self.lowered, self.low) = (moving, f32::from(u8::from(moving)));
        true
    }

    /// Whatever is on ends now.
    pub fn cancel(&mut self) {
        self.now = None;
    }

    pub fn lit(&self) -> f32 {
        self.lit
    }

    /// What the hands follow.
    pub fn playing(&self) -> Option<Playing> {
        self.now.map(|n| Playing { clip: n.clip, at: n.at, weight: n.hands })
    }

    fn drop(&mut self) {
        if self.inspecting() {
            self.stop(of().cut_out, false);
        }
    }

    /// It is in somebody's hands who did not have it: nothing of how it was held goes along.
    pub fn passed(&mut self) {
        let (way, fidgets, up) = (self.way, self.fidgets, self.up);
        let (finish, touch, slaps) = (self.finish, self.touch, self.slaps);
        let next = of().fidget_first;
        *self = Motion { way, fidgets, up, finish, touch, slaps, next, ..Motion::default() };
    }

    /// It comes up into our hands.
    pub fn raised(&mut self) {
        self.up = 0.0;
        if self.way.lively > 0.05 {
            self.play(&of().clips.raise, if self.way.calm { 0.5 } else { 1.0 } * self.way.lively, 1.0);
        }
    }

    /// Two or more kills in a row.
    pub fn several(&mut self) {
        if !self.way.calm && self.way.lively > 0.05 && !self.inspecting() {
            self.play(&of().clips.flourish, self.way.lively, 1.0);
        }
    }

    pub fn fired(&mut self) {
        // A look at the gun holds it up in the picture: it is gone with the shot, hands and all.
        if self.inspecting() {
            self.now = None;
        } else {
            self.stop(of().cut_out, true);
        }
        (self.kick, self.flare, self.lit) = (1.0, 1.0, 4.5);
        self.settle.v += of().motion.recoil_b.kick;
        self.side = if self.side < 0.0 { 1.0 } else { -1.0 };
    }

    /// Somebody's view was turned for them, by a door: that is no flick to trail.
    pub fn turned(&mut self, by: f32) {
        if let Some(look) = &mut self.look {
            look[0] += by;
        }
    }

    pub fn landed(&mut self, speed: f32) {
        let m = &of().motion;
        if speed.abs() >= m.land_min_impact {
            self.land.v -= speed.abs().min(m.land_max_impact) * m.land_kick * self.way.lively;
        }
    }

    pub fn jumped(&mut self) {
        self.drop();
        self.land.v -= of().motion.jump_kick * self.way.lively;
    }

    /// Off a wall, towards our right or left: 1 or -1.
    pub fn off_wall(&mut self, right: f32) {
        self.drop();
        let (m, k) = (&of().motion, self.way.lively);
        self.lean.v -= right * m.dash_roll_kick * 0.9 * k;
        self.dash[0].v -= right * m.dash_kick * 0.6 * k;
        self.land.v -= m.jump_kick * 0.6 * k;
    }

    /// Pulled in to the chest, and then dragged behind the push.
    pub fn boosted(&mut self) {
        self.drop();
        self.brace.v += 30.0 * self.way.lively;
        self.land.v -= of().motion.jump_kick * 1.6 * self.way.lively;
    }

    pub fn dashed(&mut self, forward: f32, right: f32) {
        self.drop();
        let (m, k) = (&of().motion, self.way.lively);
        self.dash[1].v += forward * m.dash_kick * k;
        self.dash[0].v -= right * m.dash_kick * k;
        self.lean.v -= right * m.dash_roll_kick * k;
    }

    /// The short move one frame on: what it adds to where the gun is.
    fn moved(&mut self, m: &Moving, turning: f32, dt: f32) -> [f32; 6] {
        let t = of();
        let looks = self.inspecting();
        if looks {
            self.lowered |= m.speed > 0.4 || !m.grounded || turning > t.inspect_turn;
            if self.lowered {
                self.low += (1.0 - self.low) * (1.0 - (-t.cut_out * dt).exp());
            }
        }
        if m.zoom > 0.05 {
            self.stop(t.cut_out, false);
        }
        let hands = self.way.hands;
        let Some(now) = &mut self.now else { return [0.0; 6] };
        if now.out > 0.0 {
            let less = (-now.out * dt).exp();
            (now.gun, now.hands) = (now.gun * less, now.hands * less);
        }
        // A look that was stopped stays where it is while it goes.
        if now.out <= 0.0 || !looks {
            now.at += dt * now.rate;
        }
        if now.at >= now.clip.seconds || now.hands < 0.01 {
            self.now = None;
            return [0.0; 6];
        }
        let seen = hands || looks || std::ptr::eq(now.clip, &t.clips.raise);
        let Some(delta) = now.clip.gun.delta(now.at).filter(|_| seen && now.gun > 0.0) else { return [0.0; 6] };
        let much = now.gun * now.size;
        let mut by = delta.map(|v| v * much);
        if let Some(low) = now.clip.low.delta(now.at).filter(|_| self.low > 0.0) {
            // Calmer is turned less, and so held a little further down.
            let place = now.gun * (1.36 - 0.36 * now.size);
            for (i, (by, low)) in by.iter_mut().zip(low).enumerate() {
                *by += (low * if i < 2 { place } else { much } - *by) * self.low;
            }
        }
        by
    }

    /// Who stands still, looks nowhere and has the gun ready plays with it after a while.
    fn idles(&mut self, m: &Moving, rates: [f32; 2], dt: f32) {
        let t = of();
        let still = m.ours
            && m.grounded
            && m.speed <= 0.4
            && rates.iter().all(|r| r.abs() < 0.02)
            && m.zoom < 0.02
            && m.trigger.charge >= 1.0;
        self.quiet = if still { self.quiet + dt } else { 0.0 };
        if !still {
            self.next = t.fidget_first;
            if self.now.is_some_and(|n| n.clip.idle) {
                self.stop(t.clip_out, false);
            }
        } else if self.quiet > self.next
            && self.now.is_none()
            && self.way.hands
            && !self.way.calm
            && self.way.lively > 0.05
        {
            let n = self.fidgets;
            self.fidgets += 1;
            let clip = match self.touch {
                Some(touch) if n.is_multiple_of(2) => touch,
                Some(_) => &t.fidgets[(n >> 1) % t.fidgets.len()],
                None => &t.fidgets[n % t.fidgets.len()],
            };
            self.play(clip, self.way.lively, 1.0);
            self.next = self.quiet + clip.seconds + 7.0 + ((n * 7) % 5) as f32;
        }
    }

    pub fn step(&mut self, m: Moving) -> Posed {
        let (all, Way { hands, lively, offset, calm }) = (of(), self.way);
        let t = &all.motion;
        let dt = m.dt.clamp(0.0, t.max_dt);
        let zoom = m.zoom.clamp(0.0, 1.0);
        (self.time, self.up) = (self.time + dt, self.up + dt);
        let [mut yaw_rate, mut pitch_rate] = [0.0; 2];
        if let Some([yaw, pitch]) = self.look
            && dt > 1e-4
        {
            yaw_rate = ((m.yaw - yaw + PI).rem_euclid(TAU) - PI) / dt;
            pitch_rate = (m.pitch - pitch) / dt;
        }
        self.look = Some([m.yaw, m.pitch]);

        let mut by = self.moved(&m, yaw_rate.hypot(pitch_rate), dt);
        let looks = if self.inspecting() { self.now.map_or(0.0, |n| n.gun) } else { 0.0 };
        let k = lively * (1.0 - 0.85 * looks);
        self.idles(&m, [yaw_rate, pitch_rate], dt);

        let much = k * (1.0 - t.zoom_sway_cut * zoom);
        let clamped = |v: f32, most: f32| v.clamp(-most, most) * much;
        let targets = [
            clamped(-yaw_rate * t.sway_rot_per_rate, t.sway_rot_max),
            clamped(-pitch_rate * t.sway_rot_per_rate, t.sway_rot_max),
            clamped(yaw_rate * t.sway_pos_per_rate, t.sway_pos_max),
            clamped(-pitch_rate * t.sway_pos_per_rate, t.sway_pos_max),
            clamped(yaw_rate * t.sway_roll_per_rate, t.sway_roll_max),
        ];
        let mut sway = [0.0; 5];
        for i in 0..5 {
            sway[i] = self.sway[i].step(targets[i], t.sway_omega, 1.0, dt);
        }

        // The swing of the steps goes by the way that was walked, and is gone in the air.
        let size = if m.grounded { step01(m.speed / all.walk) } else { 0.0 };
        let tau = if size > self.bob_size { t.bob_in_tau } else { t.bob_out_tau };
        self.bob_size += (size - self.bob_size) * (1.0 - (-dt / tau).exp());
        if m.grounded && m.speed > 0.05 {
            self.bob = (self.bob + m.speed / t.bob_stride_m * TAU * dt) % TAU;
        }
        let steps = self.bob_size * k * (1.0 - t.zoom_bob_cut * zoom);
        let (sin, swing) = (self.bob.sin(), self.bob.sin() * steps);
        // Who runs carries it lower, and points a little away from the middle.
        let run = self.bob_size * (m.speed / (all.walk * 1.2)).clamp(0.0, 1.0) * k * (1.0 - zoom);
        // Slow strokes in water, down and away from the crosshair.
        self.wet += (m.water.clamp(0.0, 1.0) - self.wet) * (1.0 - (-5.0 * dt).exp());
        let water = self.wet * k * (1.0 - zoom);
        let strokes = [(self.time * 1.9).sin() * water, (self.time * 1.27 + 0.8).sin() * water];

        // It hangs back on the way up, and floats on the way down.
        let hangs = (-m.upward.clamp(-14.0, 14.0) * t.air_per_speed).clamp(-t.air_up, t.air_down);
        let hangs = if m.grounded { 0.0 } else { hangs * k * (1.0 - 0.5 * zoom) };
        let air = self.air.step(hangs, t.air_omega, t.air_zeta, dt);
        let braced = if m.boosts && m.pitch < -0.45 { t.brace_ready * k * (1.0 - zoom) } else { 0.0 };
        let brace = self.brace.step(braced, t.brace_omega, t.brace_zeta, dt);

        // It gives a little to the hand that works it, and locks in the picture in which it is ready.
        let charging = m.trigger.charge < 1.0;
        if !charging && self.charging && m.trigger.since_shot > 0.2 {
            self.lock.v += t.lock_kick * k;
        }
        self.charging = charging;
        let lock = self.lock.step(0.0, t.lock_omega, t.lock_zeta, dt);
        let [work, pump] = clips::worked(&m.trigger);
        let work = if self.slaps { clips::slap_lift(work) } else { pump } * k;

        let land = self.land.step(0.0, t.land_omega, t.land_zeta, dt);
        let leans = -(m.sideways / all.walk).clamp(-1.0, 1.0) * t.lean_roll * k;
        let lean = self.lean.step(leans, t.lean_omega, t.lean_zeta, dt);
        let dash = self.dash.each_mut().map(|d| d.step(0.0, t.dash_omega, t.dash_zeta, dt));

        let (ra, rb) = (&t.recoil_a, &t.recoil_b);
        self.kick *= (-ra.decay * dt).exp();
        let (a, b) = (self.kick, self.settle.step(0.0, rb.omega, rb.zeta, dt));
        self.flare *= (-t.muzzle_decay * dt).exp();
        if self.flare < 0.01 {
            self.flare = 0.0;
        }
        self.tuck += (zoom - self.tuck) * (1.0 - (-t.zoom_tuck_rate * dt).exp());
        let (tuck, away) = (self.tuck, &t.zoom_tuck);
        // Held up to be looked at, all of it is to be seen.
        let lit = if self.inspecting() { 2.2 } else { clips::LIT };
        self.lit = lit + (self.lit.max(clips::LIT) - lit) * (-11.9 * dt).exp();

        let breath = k * (1.0 + 0.9 * step01(self.quiet - 0.5)) * if hands { 1.25 } else { 1.0 };
        let waves = [(self.time * TAU * t.idle.hz_a).sin(), (self.time * TAU * t.idle.hz_b + 1.7).sin()];
        let waves = waves.map(|w| w * breath);

        let lies = if hands { &all.hands } else { &all.bare };
        if self.now.is_some_and(|n| n.clip.idle) {
            // Idle hands turn it about its muzzle: that comes no nearer to the crosshair.
            let far = all.muzzle[2] * lies.scale;
            by[0] -= far * ((lies.yaw + by[4]).sin() - lies.yaw.sin());
            by[1] += far * ((lies.pitch + by[3]).sin() - lies.pitch.sin());
        }
        let (slaps, [s1, s2]) = (self.slaps, strokes);
        let at = [
            lies.x
                + by[0]
                + t.bob_amp_x * swing
                + sway[2]
                + dash[0]
                + tuck * (away.x + all.zoom_extra[0])
                + t.idle.x * waves[1]
                + run * t.run.x
                + s2 * 0.008,
            lies.y + by[1] - t.bob_amp_y * swing.abs()
                + sway[3]
                + land
                + a * ra.y
                + b * rb.y
                + tuck * (away.y + all.zoom_extra[1])
                + t.idle.y * waves[0]
                + run * t.run.y
                + air
                - brace * 0.014
                + s1 * 0.009
                - water * 0.012
                + if slaps { lock * 0.009 - work * 0.006 } else { lock * 0.003 - work * 0.002 },
            lies.z
                + by[2]
                + dash[1]
                + a * ra.z
                + b * rb.z
                + tuck * away.z
                + brace * 0.03
                + if slaps { 0.0 } else { work * 0.007 - lock * 0.009 },
        ];
        let turn = [
            lies.pitch
                + by[3]
                + sway[1]
                + land * t.land_pitch
                + a * ra.pitch
                + b * rb.pitch
                + tuck * away.pitch
                + t.idle.pitch * waves[0]
                + run * t.run.pitch
                + t.bob_pitch * steps * (self.bob * 2.0).cos()
                + air * t.air_pitch
                - brace * 0.05
                + (s1 - water) * 0.02
                + if slaps { lock * 0.028 - work * 0.012 } else { work * 0.008 - lock * 0.014 },
            lies.yaw + by[4] + sway[0] + run * t.run.yaw + t.bob_yaw * steps * sin + (s2 - water) * 0.018,
            by[5]
                + t.bob_roll * swing
                + sway[4]
                + lean
                + b * rb.roll * self.side
                + t.idle.roll * waves[1]
                + run * t.run.roll
                + brace * 0.05
                + s2 * 0.05
                - work * 0.03
                + lock * 0.012,
        ];
        Posed {
            place: placed(std::array::from_fn(|i| all.base[i] + offset[i] + at[i]), turn, lies.scale),
            dip: if calm { 0.0 } else { (land * t.land_cam_pitch).clamp(-t.land_cam_max, t.land_cam_max) },
            air: (air.abs() / t.air_up).clamp(0.0, 1.0),
            swing,
            quiet: self.quiet,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Deserialize)]
    struct Recorded {
        dt: f32,
        cooldown: f32,
        scene: Vec<Part>,
        films: Vec<Film>,
        holds: Vec<Hold>,
    }

    #[derive(serde::Deserialize)]
    struct Hold {
        size: f32,
        side: String,
        hold: [f32; 16],
    }

    /// What happens, and then the way from one value to another while so many pictures pass.
    #[derive(serde::Deserialize)]
    struct Part {
        frames: usize,
        does: Vec<Vec<serde_json::Value>>,
        way: std::collections::HashMap<String, [f32; 2]>,
        air: bool,
        boosts: bool,
    }

    #[derive(serde::Deserialize)]
    struct Film {
        model: Option<String>,
        hands: bool,
        lively: f32,
        offset: [f32; 3],
        seen: Vec<Seen>,
    }

    #[derive(serde::Deserialize)]
    struct Seen {
        after: usize,
        gun: [f32; 16],
        /// The camera's dip, and what the arms feel.
        dip: [f32; 4],
        plays: Option<(String, f32, f32)>,
    }

    #[test]
    fn it_moves_as_in_the_web_game() {
        let Recorded { dt, cooldown, scene, films, holds } =
            serde_json::from_str(include_str!("../tests/handling.json")).unwrap();
        for Hold { size, side, hold } in holds {
            let ours = of().hold(size, side == "left", side == "middle").unwrap();
            let near = ours.as_flattened().iter().zip(&hold).all(|(a, b)| (a - b).abs() < 1e-5);
            assert!(near, "{size} {side}: {ours:?}");
        }
        for film in films {
            let model = film.model.as_deref();
            let touch = of().named("touch", model);
            let finish = (0..500).find(|f| of().touch(*f).map(std::ptr::from_ref) == touch.map(std::ptr::from_ref));
            let mut motion = Motion::default();
            motion.passed();
            motion.held(Way { hands: film.hands, lively: film.lively, offset: film.offset, calm: false });
            motion.take(finish.unwrap());
            motion.step(Moving { dt: 0.0, ..Moving::STILL });
            let (mut n, mut shot, mut seen) = (0, None, film.seen.iter().peekable());
            for part in &scene {
                for does in &part.does {
                    let number = |i: usize| does[i].as_f64().unwrap() as f32;
                    match does[0].as_str().unwrap() {
                        "raised" => motion.raised(),
                        "fired" => (shot, _) = (Some(n), motion.fired()),
                        "jumped" => motion.jumped(),
                        "landed" => motion.landed(number(1)),
                        "inspect" => assert!(motion.inspect(number(1) > 0.0), "{model:?} after {n}"),
                        "several" => motion.several(),
                        "dashed" => motion.dashed(number(1), number(2)),
                        "off_wall" => motion.off_wall(number(1)),
                        "boosted" => motion.boosted(),
                        other => panic!("{other}"),
                    }
                }
                for i in 0..part.frames {
                    let way = |name: &str| {
                        let [a, b] = part.way.get(name).copied().unwrap_or_default();
                        a + (b - a) * i as f32 / part.frames as f32
                    };
                    n += 1;
                    let since = shot.map_or(1e3, |shot| (n - shot) as f32 * dt);
                    let charge = (since / cooldown).min(1.0);
                    let posed = motion.step(Moving {
                        dt,
                        yaw: way("yaw"),
                        pitch: way("pitch"),
                        speed: way("speed"),
                        sideways: way("side"),
                        upward: way("up"),
                        grounded: !part.air,
                        zoom: way("zoom"),
                        boosts: part.boosts,
                        water: way("water"),
                        trigger: Trigger { charge, since_shot: since, since_ready: since - cooldown, cooldown },
                        ours: true,
                    });
                    let Some(seen) = seen.next_if(|s| s.after == n) else { continue };
                    let near = |what: &str, a: f32, b: f32, by: f32| {
                        assert!((a - b).abs() < by, "{model:?} {} after {n}: {what} {a} for {b}", film.hands);
                    };
                    posed.place.as_flattened().iter().zip(&seen.gun).for_each(|(a, b)| near("gun", *a, *b, 3e-4));
                    for (a, b) in [posed.dip, posed.air, posed.swing, posed.quiet].iter().zip(&seen.dip) {
                        near("feel", *a, *b, 2e-3);
                    }
                    let plays = motion.playing();
                    assert_eq!(plays.is_some(), seen.plays.is_some(), "{model:?} after {n}");
                    if let Some((now, (name, at, weight))) = plays.zip(seen.plays.as_ref()) {
                        let want = of().named(name, model).unwrap();
                        assert!(std::ptr::eq(now.clip, want), "{model:?} after {n}: not {name}");
                        near("move", now.at, *at, 2e-3);
                        near("hands", now.weight, *weight, 1e-3);
                    }
                }
            }
            assert!(seen.next().is_none());
        }
    }

    /// The feel must not depend on the frame rate.
    #[test]
    fn a_kick_is_the_same_at_any_frame_rate() {
        let after = |fps: u32| {
            let mut motion = Motion::default();
            motion.fired();
            motion.landed(9.0);
            let still = Moving { dt: 1.0 / fps as f32, ..Moving::STILL };
            (0..fps / 10).fold(placed([0.0; 3], [0.0; 3], 1.0), |_, _| motion.step(still).place)
        };
        let (slow, fast) = (after(60), after(1000));
        for (a, b) in slow.as_flattened().iter().zip(fast.as_flattened()) {
            assert!((a - b).abs() < 2e-4, "{a} {b}");
        }
    }

    #[test]
    fn a_door_does_not_swing_the_gun_but_the_same_flick_does() {
        let after = |door: bool| {
            let mut motion = Motion::default();
            let still = Moving { dt: 1.0 / 120.0, ours: true, ..Moving::STILL };
            (0..200).for_each(|_| _ = motion.step(still));
            let rest = motion.step(still).place;
            if door {
                motion.turned(1.5);
            }
            let place = motion.step(Moving { yaw: 1.5, ..still }).place;
            rest.as_flattened().iter().zip(place.as_flattened()).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
        };
        let (door, flick) = (after(true), after(false));
        assert!(door < 1e-3 && flick > 10.0 * door, "{door} {flick}");
    }

    #[test]
    fn a_shot_ends_a_look_at_the_gun_at_once_and_a_step_holds_it_low() {
        let mut motion = Motion::default();
        let still = Moving { dt: 1.0 / 120.0, ours: true, ..Moving::STILL };
        assert!(!motion.inspect(false), "it has not come up yet");
        (0..130).for_each(|_| _ = motion.step(still));
        let rest = motion.step(still).place;
        assert!(motion.inspect(false));
        let high = (0..130).fold(rest, |_, _| motion.step(still).place);
        assert!(high[3][1] > rest[3][1] + 0.1, "held up to be read");
        let low = (0..40).fold(high, |_, _| motion.step(Moving { speed: 9.0, ..still }).place);
        assert!(motion.inspecting() && low[3][1] < rest[3][1], "off the crosshair");
        motion.fired();
        assert!(!motion.inspecting() && motion.playing().is_none());
    }
}
