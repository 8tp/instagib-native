//! The player's own keys, as far as the range speaks of them or listens to them.

use aim_ui::input::MouseButton;
use aim_ui::widgets::Bind;
use serde::Deserialize;

/// Two keys can do the same; here it is the one that is written on a board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keys {
    pub forward: Option<Bind>,
    pub jump: Option<Bind>,
    pub dash: Option<Bind>,
    pub boost: Option<Bind>,
    pub fire: Option<Bind>,
    /// Opens the list of drills: the one that shows the scores in a match.
    pub list: Option<Bind>,
    /// Again.
    pub restart: Option<Bind>,
}

impl Default for Keys {
    /// As they are in the web game before anybody changes them.
    fn default() -> Keys {
        #[derive(Default, Deserialize)]
        #[serde(default)]
        struct Names {
            forward: String,
            jump: String,
            dash: String,
            boost: String,
            fire: String,
            scoreboard: String,
            restart: String,
        }
        #[derive(Deserialize)]
        struct First {
            keybinds: Names,
        }
        #[derive(Deserialize)]
        struct Settings {
            first: First,
        }
        let n = ig_items::all().part::<Settings>("settings").map(|s| s.first.keybinds).unwrap_or_default();
        Keys {
            forward: named(&n.forward),
            jump: named(&n.jump),
            dash: named(&n.dash),
            boost: named(&n.boost),
            fire: named(&n.fire),
            list: named(&n.scoreboard),
            restart: named(&n.restart),
        }
    }
}

/// By the name a browser has for it. "Mouse0" is the left button.
fn named(name: &str) -> Option<Bind> {
    match name.strip_prefix("Mouse").and_then(|n| n.parse::<u8>().ok()) {
        Some(0) => Some(Bind::Mouse(MouseButton::Left)),
        Some(1) => Some(Bind::Mouse(MouseButton::Middle)),
        Some(2) => Some(Bind::Mouse(MouseButton::Right)),
        Some(n) => Some(Bind::Mouse(MouseButton::Other(n.checked_add(1)?))),
        None => name.parse().ok().map(Bind::Key),
    }
}

impl Keys {
    /// For a thing a board tells us to do, by its name in the table.
    pub(crate) fn of(&self, what: &str) -> Option<Bind> {
        match what {
            "forward" => self.forward,
            "jump" => self.jump,
            "dash" => self.dash,
            "boost" => self.boost,
            "fire" => self.fire,
            _ => None,
        }
    }
}
