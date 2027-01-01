//! What is chosen about how a match looks, in groups: the gun, the beam, the hit, the map, the picture, the
//! others, and what stands on the screen. The web game has the same under the names in `web.rs`, and how it
//! comes is in `assets/content.json`.

use serde::{Deserialize, Serialize};

use super::theme::Own;
use super::{Settings, flat::Flat};

/// A few words of which one is chosen, kept under the web game's names.
macro_rules! words {
    ($(#[$doc:meta])* $name:ident { $($one:ident = $word:literal),+ $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum $name {
            #[default]
            $(#[serde(rename = $word)] $one),+
        }
        impl $name {
            pub fn word(self) -> &'static str {
                match self { $(Self::$one => $word),+ }
            }
            pub fn of(word: &str) -> Option<$name> {
                match word { $($word => Some(Self::$one),)+ _ => None }
            }
        }
    };
}

words!(
    /// Where the gun is held.
    Side { Right = "right", Middle = "middle", Left = "left" }
);
words!(
    /// What a hit of ours draws round the crosshair.
    HitMark { Cross = "cross", Ring = "ring", Dots = "dots", Off = "off" }
);
words!(
    /// Where a kill's badge lands.
    Badge { Top = "top", Low = "low", Off = "off" }
);

/// A group comes as in the first settings there are.
macro_rules! first {
    ($($name:ident = $field:ident),+) => {
        $(impl Default for $name {
            fn default() -> $name {
                Settings::first().$field.clone()
            }
        })+
    };
}
first!(Gun = gun, Beam = beam, Hit = hit, Hud = hud, Walls = walls, Picture = picture, Others = others);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gun {
    pub hidden: bool,
    /// Our robot's hands hold it.
    pub hands: bool,
    /// How much it bobs, sways and dips, 0 to 1. The kick of a shot always stays.
    pub motion: f64,
    /// Sideways, up and away from us, over where it is held.
    pub offset: [f64; 3],
    pub size: f64,
    pub side: Side,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Beam {
    /// Of our own beam: 1 is as it comes.
    pub width: f64,
    pub glow: f64,
    pub time: f64,
    /// A shot pushes the view.
    pub push: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hit {
    pub mark: HitMark,
    pub color: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hud {
    /// The colours of what lies over a match: [`super::theme`].
    pub theme: String,
    pub own: Vec<Own>,
    pub size: f64,
    /// Names stand only over who is near. Our team's always do.
    pub near: bool,
    pub feed: bool,
    pub badge: Badge,
    pub chat: bool,
    /// On the scoreboard.
    pub ping: bool,
}

/// The map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Walls {
    /// In flat colours, and which: [`super::flat`].
    pub flat: bool,
    pub colors: String,
    pub own: Option<Flat>,
    /// How much of the map's own light is left on them, 0 to 1.
    pub light: f64,
    /// Painted, how much it lights up by itself, 0 to 1, and its tint.
    pub bright: f64,
    pub tint: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Picture {
    /// The game picks the rest of it, all but the last three, and the simple graphics: [`super::auto`].
    /// `None`: nobody has said yet, neither the game nor the player.
    pub auto: Option<bool>,
    /// Pixels drawn for one of the screen's, along a side.
    pub scale: f64,
    /// Pools in their cheapest form, with the simple graphics only.
    pub plain_water: bool,
    pub shadows: bool,
    pub smooth: bool,
    pub corners: bool,
    pub bloom: bool,
    pub bloom_strength: f64,
    /// Other players' beams and what they hit, and what flies about at a kill.
    pub less_shots: bool,
    pub less_kills: bool,
}

/// Other players.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Others {
    /// Enemies in one bright colour.
    pub bright: bool,
    pub color: String,
    /// Around enemies, never through a wall.
    pub outline: bool,
    pub outline_color: String,
    /// Logical pixels.
    pub outline_width: f64,
    /// What those who got us had chosen to leave on our screen. Off: a red edge.
    pub parting: bool,
}
