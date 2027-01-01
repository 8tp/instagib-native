//! What is pressed for what. Each is kept under the name browsers have for it.

use aim_ui::input::{Code, MouseButton};
use aim_ui::widgets::Bind;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    Forward,
    Back,
    Left,
    Right,
    Jump,
    Dash,
    Boost,
    Fire,
    Zoom,
    Scores,
    Chat,
    Taunt,
    Inspect,
    /// Over our own shoulder, in the Drive-in.
    View,
    NextSong,
    /// A drill from its beginning.
    Restart,
}

impl Action {
    pub const ALL: [Action; 16] = [
        Action::Forward,
        Action::Back,
        Action::Left,
        Action::Right,
        Action::Jump,
        Action::Dash,
        Action::Boost,
        Action::Fire,
        Action::Zoom,
        Action::Scores,
        Action::Chat,
        Action::Taunt,
        Action::Inspect,
        Action::View,
        Action::NextSong,
        Action::Restart,
    ];

    pub fn words(self) -> &'static str {
        match self {
            Action::Forward => "Forward",
            Action::Back => "Back",
            Action::Left => "Left",
            Action::Right => "Right",
            Action::Jump => "Jump",
            Action::Dash => "Dash",
            Action::Boost => "Boost",
            Action::Fire => "Fire",
            Action::Zoom => "Zoom",
            Action::Scores => "Scoreboard",
            Action::Chat => "Chat",
            Action::Taunt => "Taunt",
            Action::Inspect => "Inspect gun",
            Action::View => "Third person",
            Action::NextSong => "Next song",
            Action::Restart => "Restart drill",
        }
    }
}

/// Up to two keys or buttons for each action, the web game's to begin with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Keys(pub [[Option<Bind>; 2]; Action::ALL.len()]);

impl Default for Keys {
    fn default() -> Keys {
        use Code::*;
        let key = |c| [Some(Bind::Key(c)), None];
        let mouse = |b| [Some(Bind::Mouse(b)), None];
        Keys([
            key(KeyW),
            key(KeyS),
            key(KeyA),
            key(KeyD),
            key(Space),
            key(ShiftLeft),
            mouse(MouseButton::Right),
            mouse(MouseButton::Left),
            key(KeyC),
            key(Tab),
            key(KeyY),
            key(KeyG),
            key(KeyF),
            key(KeyV),
            [None, None],
            key(KeyR),
        ])
    }
}

impl Keys {
    pub fn action(&self, bind: Bind) -> Option<Action> {
        self.0.iter().position(|two| two.contains(&Some(bind))).map(|i| Action::ALL[i])
    }

    pub fn first(&self, action: Action) -> Option<Bind> {
        let [a, b] = self.0[action as usize];
        a.or(b)
    }

    /// The first or the second key. Whatever else had this one loses it.
    pub fn set(&mut self, action: Action, nth: usize, bind: Option<Bind>) {
        if bind.is_some() {
            for old in self.0.as_flattened_mut().iter_mut().filter(|old| **old == bind) {
                *old = None;
            }
        }
        self.0[action as usize][nth] = bind;
    }

    /// The same, but whoever had this one gets the old one, so that nothing ends up without a key.
    pub fn give(&mut self, action: Action, nth: usize, bind: Option<Bind>) {
        let old = self.0[action as usize][nth];
        if bind.is_some() {
            for other in self.0.as_flattened_mut().iter_mut().filter(|other| **other == bind) {
                *other = old;
            }
        }
        self.0[action as usize][nth] = bind;
    }
}

/// As browsers call it, where the web game keeps it: `KeyboardEvent.code`, or `Mouse` and the button.
pub(super) fn name_of(bind: &Bind) -> String {
    match bind {
        Bind::Key(code) => code.to_string(),
        Bind::Mouse(MouseButton::Left) => "Mouse0".into(),
        Bind::Mouse(MouseButton::Middle) => "Mouse1".into(),
        Bind::Mouse(MouseButton::Right) => "Mouse2".into(),
        Bind::Mouse(MouseButton::Other(n)) => format!("Mouse{}", n.saturating_sub(1)),
    }
}

pub(super) fn bind_named(name: &str) -> Option<Bind> {
    match name.strip_prefix("Mouse").and_then(|n| n.parse::<u8>().ok()) {
        Some(0) => Some(Bind::Mouse(MouseButton::Left)),
        Some(1) => Some(Bind::Mouse(MouseButton::Middle)),
        Some(2) => Some(Bind::Mouse(MouseButton::Right)),
        Some(n) => Some(Bind::Mouse(MouseButton::Other(n.checked_add(1)?))),
        None => name.parse().ok().map(Bind::Key),
    }
}

fn word(bind: &Bind) -> String {
    match bind {
        Bind::Key(code) => code.to_string(),
        Bind::Mouse(MouseButton::Left) => "Mouse1".into(),
        Bind::Mouse(MouseButton::Right) => "Mouse2".into(),
        Bind::Mouse(MouseButton::Middle) => "Mouse3".into(),
        Bind::Mouse(MouseButton::Other(n)) => format!("Mouse{n}"),
    }
}

fn bind(word: &str) -> Option<Bind> {
    match word.strip_prefix("Mouse").and_then(|n| n.parse::<u8>().ok()) {
        Some(1) => Some(Bind::Mouse(MouseButton::Left)),
        Some(2) => Some(Bind::Mouse(MouseButton::Right)),
        Some(3) => Some(Bind::Mouse(MouseButton::Middle)),
        Some(0) => None,
        Some(n) => Some(Bind::Mouse(MouseButton::Other(n))),
        None => word.parse().ok().map(Bind::Key),
    }
}

impl Serialize for Keys {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let words = |two: &[Option<Bind>; 2]| two.iter().map(|b| b.as_ref().map(word)).collect::<Vec<_>>();
        to.collect_map(Action::ALL.iter().zip(&self.0).map(|(a, two)| (a.words(), words(two))))
    }
}

impl<'de> Deserialize<'de> for Keys {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Keys, D::Error> {
        let named = std::collections::HashMap::<String, Vec<Option<String>>>::deserialize(from)?;
        let mut keys = Keys(Action::ALL.map(|action| {
            let words = named.get(action.words());
            std::array::from_fn(|k| words?.get(k)?.as_deref().and_then(bind))
        }));
        // New since then: its key, unless somebody has given that one to something else.
        for (i, action) in Action::ALL.iter().enumerate() {
            if !named.contains_key(action.words()) {
                keys.0[i] = Keys::default().0[i].map(|b| b.filter(|b| keys.action(*b).is_none()));
            }
        }
        Ok(keys)
    }
}
