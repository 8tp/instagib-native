//! Controllers made of code, by the names people give them: for walks, pictures and tests. SDL takes them for
//! real ones, so everything behind it is tried, too.

use aim_pad::{Axis, Button as Real, Id};
use aim_sdl::made;

/// One that is plugged in.
#[derive(Clone, Copy, Debug)]
pub struct Made(Id);

impl Made {
    /// "xbox", "elite", "playstation", "edge", "nintendo", "switch2" or "steam". None: there is no such one, or
    /// SDL has not started yet.
    pub fn plug(kind: &str) -> Option<Made> {
        let (name, vendor, product, gyro) = match kind {
            "xbox" => ("Xbox Wireless Controller", 0x045e, 0x0b13, false),
            "elite" => ("Xbox Elite Wireless Controller", 0x045e, 0x0b00, false),
            "playstation" => ("DualSense Wireless Controller", 0x054c, 0x0ce6, true),
            "edge" => ("DualSense Edge Wireless Controller", 0x054c, 0x0df2, true),
            "nintendo" => ("Nintendo Switch Pro Controller", 0x057e, 0x2009, true),
            "switch2" => ("Nintendo Switch 2 Pro Controller", 0x057e, 0x2069, true),
            "steam" => ("Steam Deck Controller", 0x28de, 0x1205, true),
            _ => return None,
        };
        made::plug(name, vendor, product, gyro).map(Made)
    }

    pub fn unplug(self) {
        made::unplug(self.0);
    }

    /// By the names the web game keeps them under: "a" is the lower one, "rt" a trigger.
    pub fn button(self, name: &str, down: bool) -> bool {
        let real = match name {
            "lt" => return made::axis(self.0, Axis::LeftTrigger, f32::from(u8::from(down))),
            "rt" => return made::axis(self.0, Axis::RightTrigger, f32::from(u8::from(down))),
            "a" => Real::South,
            "b" => Real::East,
            "x" => Real::West,
            "y" => Real::North,
            "lb" => Real::LeftShoulder,
            "rb" => Real::RightShoulder,
            "view" => Real::Select,
            "menu" => Real::Start,
            "ls" => Real::LeftStick,
            "rs" => Real::RightStick,
            "up" => Real::Up,
            "down" => Real::Down,
            "left" => Real::Left,
            "right" => Real::Right,
            "home" => Real::Home,
            "touch" => Real::Touchpad,
            _ => return false,
        };
        made::button(self.0, real, down)
    }

    /// To the right and down, -1 to 1.
    pub fn stick(self, right: bool, x: f32, y: f32) -> bool {
        let (h, v) = if right { (Axis::RightX, Axis::RightY) } else { (Axis::LeftX, Axis::LeftY) };
        made::axis(self.0, h, x) && made::axis(self.0, v, y)
    }
}
