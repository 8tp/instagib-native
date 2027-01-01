//! What a gun does now: how its energy glows and where its parts are. Ported from the web game's
//! `gun/coil-driver.ts` and from `GunRig` in `gun/custom/kit.ts`.
//!
//! The shot throws the breech open over a hot chamber; the coils spin up and light one after the
//! other from the back; the pump is drawn back and shoved home, and the breech shuts when the gun
//! is ready.

use std::f32::consts::PI;

use bytemuck::{Pod, Zeroable};
use ig_pack::Rgb;

use crate::looks::{FinishHead, GunLook};
use crate::math::Mat4;
use crate::robot::Action;

const COILS: usize = 4;
const EMBER: Rgb = [1.0, 0.13, 0.015];
const EMBER_HOT: Rgb = [1.0, 0.33, 0.06];
/// The last seconds before the gun is ready belong to the pump: this many, but never more than
/// this share of the whole. When it is fully back and when the shove begins, in shares of that.
const PUMP: f32 = 0.44;
const PUMP_SHARE: f32 = 0.72;
const PUMP_BACK: f32 = 0.42;
const PUMP_PUSH: f32 = 0.66;

/// `GunNow` in guns.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct GunNow {
    pub place: Mat4,
    pub coils: [[f32; 4]; COILS],
    pub core: [f32; 4],
    pub window: [f32; 4],
    pub cap: [f32; 4],
    pub flash: [f32; 4],
    pub heat: [f32; 4],
    pub info: [f32; 4],
    pub moves: [f32; 4],
    pub spin: [f32; 4],
    pub rail: [f32; 4],
    pub state: [f32; 4],
    pub pace: [f32; 4],
    pub sheen: [f32; 4],
    pub flare: [f32; 4],
}

/// When the gun shot and when it is ready.
#[derive(Clone, Copy, Debug)]
pub struct Trigger {
    /// 0 just fired, 1 ready.
    pub charge: f32,
    pub since_shot: f32,
    pub since_ready: f32,
    /// Seconds from one shot to the next.
    pub cooldown: f32,
}

impl Trigger {
    pub const READY: Trigger = Trigger { charge: 1.0, since_shot: 99.0, since_ready: 99.0, cooldown: 1.2 };

    /// What of the recharge is done by hand.
    pub(crate) fn action(&self) -> Action {
        let left = (1.0 - self.charge) * self.cooldown;
        let span = PUMP.min(PUMP_SHARE * self.cooldown);
        let work = if self.charge < 1.0 { (1.0 - left / span).clamp(0.0, 1.0) } else { 0.0 };
        let pump = match work {
            w if w <= 0.0 => 0.0,
            w if w < PUMP_BACK => smooth(w / PUMP_BACK),
            w if w < PUMP_PUSH => 1.0,
            w => 1.0 - ((w - PUMP_PUSH) / (1.0 - PUMP_PUSH)).powi(2),
        };
        Action { since_shot: self.since_shot, since_ready: self.since_ready, left, work, pump }
    }
}

pub fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k.clamp(0.0, 1.0))
}

pub fn times(c: Rgb, k: f32, w: f32) -> [f32; 4] {
    [c[0] * k, c[1] * k, c[2] * k, w]
}

fn smooth(x: f32) -> f32 {
    x * x * (3.0 - 2.0 * x)
}

/// How strong the light of a streak is: from five kills in a row on.
fn sheen_of(look: &GunLook, strength: f32) -> f32 {
    if look.sheen.is_none() || look.streak < 5 {
        return 0.0;
    }
    let more = ((f32::from(look.streak) - 5.0) / 10.0).clamp(0.0, 1.0);
    (0.5 + 0.35 * more) * if look.pro { 1.15 } else { 1.0 } * strength
}

fn firing(since: f32) -> f32 {
    if (0.0..0.25).contains(&since) { 1.0 - since / 0.25 } else { 0.0 }
}

impl GunNow {
    /// Everything that does not depend on how it is shown.
    fn new(place: Mat4, look: &GunLook, trigger: &Trigger, time: f32, calm: bool) -> GunNow {
        let sheen = look.sheen.unwrap_or_default();
        let fire = firing(trigger.since_shot).powi(2) * if calm { 0.6 } else { 1.0 };
        GunNow {
            place,
            info: [
                if calm { 0.0 } else { time % 3600.0 },
                f32::from(look.marks),
                f32::from(look.finish),
                if look.pro { 0.13 } else { 0.1 },
            ],
            state: [trigger.charge, fire, trigger.since_shot.min(99.0), 0.0],
            pace: [time * if calm { 0.35 } else { 1.0 } % 3600.0, 0.0, 1.0, 1.0],
            sheen: [sheen[0], sheen[1], sheen[2], 0.0],
            ..GunNow::zeroed()
        }
    }

    /// In the hands of somebody in a match: calm, but for the pulse of a shot at the muzzle.
    pub fn theirs(place: Mat4, look: &GunLook, rail: Rgb, since_shot: f32, time: f32, calm: bool) -> GunNow {
        let trigger = Trigger { charge: (since_shot / 1.2).clamp(0.0, 1.0), since_shot, ..Trigger::READY };
        let mut now = GunNow::new(place, look, &trigger, time, calm);
        let pulse = if since_shot < 0.3 { (-since_shot * 24.0).exp() } else { 0.0 };
        now.window[3] = ((trigger.charge - 0.1) / 0.88).clamp(0.0, 1.0);
        now.rail = [rail[0], rail[1], rail[2], pulse];
        now.pace[3] = 1.0 + 0.3 * pulse;
        now.state[3] = ((f32::from(look.streak) - 2.0) / 8.0).clamp(0.0, 1.0);
        now.sheen[3] = sheen_of(look, 0.75);
        now.flare[2] = if since_shot < 0.09 { (-since_shot * 22.0).exp() } else { 0.0 };
        now
    }
}

/// What one gun that is seen from near remembers from picture to picture.
#[derive(Clone, Debug, Default)]
pub struct Driver {
    breech: f32,
    streak: f32,
    phase: f32,
    sheen: f32,
    last: Option<f32>,
}

impl Driver {
    /// `dense`: how many of its sparks a custom gun throws, 0 to 1.
    pub fn drive(
        &mut self,
        place: Mat4,
        look: &GunLook,
        finish: &FinishHead,
        t: &Trigger,
        (time, calm, dense): (f32, bool, f32),
    ) -> GunNow {
        let first = self.last.is_none();
        let dt = (time - self.last.unwrap_or(time)).clamp(0.0, 0.1);
        self.last = Some(time);
        let mut now = GunNow::new(place, look, t, time, calm);
        self.glow(&mut now, finish, t, calm);
        self.parts(&mut now, t, dt);

        let eased =
            |from: f32, to: f32, rate: f32| if first { to } else { from + (to - from) * (1.0 - (-rate * dt).exp()) };
        self.streak = eased(self.streak, ((f32::from(look.streak) - 2.0) / 8.0).clamp(0.0, 1.0), 3.0);
        self.sheen = eased(self.sheen, sheen_of(look, 1.0), 6.0);
        let rate = (1.0 + 4.0 * now.state[1] + 1.2 * self.streak) * if calm { 0.35 } else { 1.0 };
        self.phase = (self.phase + dt * rate) % 3600.0;
        now.state[3] = self.streak;
        (now.pace[1], now.pace[2]) = (self.phase, dense * if calm { 0.6 } else { 1.0 });
        now.sheen[3] = if self.sheen < 0.004 { 0.0 } else { self.sheen };
        now
    }

    fn glow(&self, now: &mut GunNow, finish: &FinishHead, t: &Trigger, calm: bool) {
        let (accent, hot) = (finish.accent, finish.accent_hot);
        let flash = if t.since_shot < 0.4 && !calm { (-t.since_shot * 26.0).exp() } else { 0.0 };
        let ready = if (0.0..0.6).contains(&t.since_ready) { (-t.since_ready * 8.0).exp() } else { 0.0 };
        let fill = ((t.charge - 0.12) / 0.86).clamp(0.0, 1.0);
        let pale = mix(accent, [1.0; 3], finish.coil_white);
        for i in 0..COILS {
            // The first one is at the muzzle and lights last; the shot drains it last too.
            let behind = (COILS - 1 - i) as f32;
            let p = (fill * COILS as f32 - behind).clamp(0.0, 1.0);
            let (level, edge) = (smooth(p), 4.0 * p * (1.0 - p));
            let hum = if calm { 1.0 } else { 1.0 + 0.12 * level * (now.info[0] * 5.2 + i as f32 * 1.1).sin() };
            let late = t.since_shot - 0.012 - behind * 0.02;
            let burn = match late {
                _ if calm || late > 0.3 => 0.0,
                _ if late < 0.0 => 1.0,
                _ => (-late * 48.0).exp(),
            };
            let k = (0.02 + 1.98 * level) * hum + 1.6 * edge + 2.6 * burn + 1.4 * ready;
            now.coils[i] = times(mix(pale, hot, 0.08 + burn * 1.4 + edge * 0.7 + ready * 0.8), k, 0.0);
            // Six claws: it winds up as the coil fills, past its stop and back; the shot jolts it.
            let wind = if p <= 0.0 || p >= 1.0 { p } else { 1.0 - (-5.2 * p).exp() * (5.4 * p).cos() * (1.0 - p) };
            let since = t.since_shot.min(1.0);
            let jolt = if since < 1.0 { 0.35 * (-since * 9.0).exp() * (since * 26.0 + i as f32).sin() } else { 0.0 };
            now.spin[i] = wind * PI * 2.0 / 3.0 * if i % 2 == 1 { -1.0 } else { 1.0 } + jolt;
        }
        let core = 0.05 + 0.9 * fill + 2.0 * flash + 0.7 * ready;
        now.core = times(mix(accent, hot, 0.35 + flash * 1.5 + ready * 0.4), core, 0.0);
        let window = 0.8 * (0.7 + 0.3 * t.charge) + 3.0 * flash + 0.8 * ready;
        now.window = times(mix(accent, hot, 0.3 + 0.6 * ready + flash), window, t.charge);
        let cap = 0.05 + 0.45 * fill + 1.6 * flash + 0.8 * ready;
        now.cap = times(mix(accent, hot, flash + 0.35), cap, 0.0);
        now.flash = times(hot, 1.5 * flash, 0.0);
        let heat = (1.0 - t.charge).powf(1.4);
        now.heat = times(mix(EMBER, EMBER_HOT, heat * heat), heat * 1.7, 0.0);
    }

    fn parts(&mut self, now: &mut GunNow, t: &Trigger, dt: f32) {
        let loading = t.charge < 1.0;
        let Action { work, pump, .. } = t.action();
        let open = match loading {
            false => 0.0,
            true if work < PUMP_PUSH => 1.0,
            true => pump,
        };
        let rate = if open > self.breech { 70.0 } else { 90.0 };
        self.breech += (open - self.breech) * (1.0 - (-rate * dt).exp());
        if self.breech < 0.003 {
            self.breech = 0.0;
        }
        let vent = if loading { (t.since_shot * 14.0).min(1.0) * ((1.0 - t.charge) * 5.0).min(1.0) } else { 0.0 };
        now.moves = [self.breech, pump, (-t.since_shot * 14.0).exp(), vent];
    }
}
