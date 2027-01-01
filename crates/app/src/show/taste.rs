//! What the player has chosen about the gun, the beam and the effects, as the picture needs it. All of
//! it is filled in here, from the settings (`fx/from-settings.ts` and `viewmodel-motion.ts` read the
//! same ones in the web game). None of it lets anybody see more of an enemy.

use crate::settings::Settings;
use crate::settings::looks::Side;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Taste {
    /// Of our own beam: how wide, how bright and how long it stays. 1 is as it comes.
    pub width: f32,
    pub glow: f32,
    pub time: f32,
    /// The push of the view with our shot, 1 or 0.
    pub push: f32,
    /// How much there is of everybody else's shots, and of a kill.
    pub others: f32,
    pub kills: f32,
    /// What those who got us put on our screen. Without it: a red edge.
    pub parting: bool,
    pub gun: Carry,
}

/// How we hold the gun.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Carry {
    pub hidden: bool,
    /// Our robot's hands are on it.
    pub hands: bool,
    /// How much it bobs, sways and dips, 0 to 1. The kick of a shot always stays.
    pub motion: f32,
    /// Right, up and away from us.
    pub offset: [f32; 3],
    pub size: f32,
    pub side: Side,
}

impl Default for Taste {
    /// As everything was made.
    fn default() -> Taste {
        let gun = Carry { hidden: false, hands: true, motion: 1.0, offset: [0.0; 3], size: 1.0, side: Side::Right };
        Taste { width: 1.0, glow: 1.0, time: 1.0, push: 1.0, others: 1.0, kills: 1.0, parting: true, gun }
    }
}

impl From<&Settings> for Taste {
    fn from(s: &Settings) -> Taste {
        let half = |less: bool| if less { 0.5 } else { 1.0 };
        let gun = Carry {
            hidden: s.gun.hidden,
            hands: s.gun.hands,
            motion: s.gun.motion as f32,
            offset: s.gun.offset.map(|v| v as f32),
            size: s.gun.size as f32,
            side: s.gun.side,
        };
        Taste {
            width: s.beam.width as f32,
            glow: s.beam.glow as f32,
            time: s.beam.time as f32,
            push: if s.beam.push { 1.0 } else { 0.0 },
            others: half(s.picture.less_shots),
            kills: half(s.picture.less_kills),
            parting: s.others.parting,
            gun,
        }
    }
}
