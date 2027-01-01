//! What the player chose, in a small file of their own.

use std::path::{Path, PathBuf};

use aim_gpu::Policy;
use aim_ui::input::{Code, MouseButton};
use aim_ui::widgets::Bind;
use ig_presence::Shows;
use ig_sim::constants::M_YAW_DEG;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::ears::Choice;

pub const SERVER: &str = "wss://instagib.win/ws/instagib";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Frames {
    /// As many as there can be. The newest picture, torn if need be.
    #[default]
    Free,
    /// Just under what the screen shows, for G-Sync and FreeSync.
    Screen,
    /// Never torn.
    VSync,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Shape {
    #[default]
    Cross,
    CrossDot,
    Dot,
    Circle,
}

impl Shape {
    /// As the web game numbers them.
    pub const ALL: [Shape; 4] = [Shape::Cross, Shape::CrossDot, Shape::Dot, Shape::Circle];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Crosshair {
    pub style: Shape,
    pub color: String,
    pub size: f64,
    pub thickness: f64,
    pub gap: f64,
    pub dot: f64,
    pub outline: bool,
    pub outline_width: f64,
    pub outline_color: String,
}

impl Default for Crosshair {
    fn default() -> Crosshair {
        Crosshair {
            style: Shape::Cross,
            color: "#00ff88".into(),
            size: 6.0,
            thickness: 2.0,
            gap: 4.0,
            dot: 0.0,
            outline: true,
            outline_width: 1.0,
            outline_color: "#000000".into(),
        }
    }
}

impl Crosshair {
    /// It has lines on four sides.
    pub fn arms(&self) -> bool {
        matches!(self.style, Shape::Cross | Shape::CrossDot)
    }

    /// From the middle to the edge of its dot.
    pub fn dot_radius(&self) -> f64 {
        match self.style {
            Shape::Dot | Shape::CrossDot => self.dot.max(self.thickness),
            _ => self.dot,
        }
    }

    /// As far as anything of it goes.
    pub fn reach(&self) -> f64 {
        let around = match self.style {
            Shape::Dot => 0.0,
            Shape::Circle => self.gap + self.size + self.thickness,
            _ => self.gap + self.size,
        };
        around.max(self.dot_radius()) + if self.outline { self.outline_width } else { 0.0 }
    }
}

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
}

impl Action {
    pub const ALL: [Action; 11] = [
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
        let mut keys = Keys::default();
        for (i, action) in Action::ALL.iter().enumerate() {
            if let Some(words) = named.get(action.words()) {
                keys.0[i] = std::array::from_fn(|k| words.get(k)?.as_deref().and_then(bind));
            }
        }
        Ok(keys)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub server: String,
    /// Source and CS2: this times 0.022 degrees for each count of the mouse.
    pub sensitivity: f64,
    pub dpi: f64,
    /// Up and down compared with left and right.
    pub vertical: f64,
    /// Compared with a turn that looks as fast as unzoomed.
    pub zoom_sensitivity: f64,
    /// Mouse forward looks down.
    pub flip: bool,
    /// Keeps jumping for as long as the key is down.
    pub hop: bool,
    /// Degrees, up and down.
    pub fov: f64,
    pub zoom_fov: f64,
    /// Everything, then the match and the announcer as shares of it. 0 to 1.
    pub volume: f64,
    pub effects: f64,
    pub announcer: f64,
    /// He says anything at all.
    pub speaks: bool,
    pub sound: Choice,
    pub fullscreen: bool,
    pub frames: Frames,
    /// Frames in a second at most, 0 for no limit. Only with [`Frames::Free`].
    pub limit: f64,
    pub fine: bool,
    pub calm: bool,
    pub speed: bool,
    pub numbers: bool,
    pub names: bool,
    /// What the announcer says, to read.
    pub captions: bool,
    /// Matches begun on this computer, up to as many as somebody new needs.
    pub begun: u8,
    /// On a hill, once. Whoever did needs no telling.
    pub stood: bool,
    /// What Discord shows of us.
    pub discord: Shows,
    pub bots: f64,
    /// How good they are, 0 to 2.
    pub skill: u8,
    /// Where to play next. Empty: anywhere.
    pub map: String,
    /// New versions come by themselves.
    pub updates: bool,
    pub crosshair: Crosshair,
    pub keys: Keys,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            server: SERVER.into(),
            sensitivity: 2.5,
            dpi: 800.0,
            vertical: 1.0,
            zoom_sensitivity: 1.0,
            flip: false,
            hop: true,
            fov: 90.0,
            zoom_fov: 55.0,
            volume: 0.7,
            effects: 1.0,
            announcer: 1.0,
            speaks: true,
            sound: Choice::default(),
            fullscreen: true,
            frames: Frames::Free,
            limit: 0.0,
            fine: true,
            calm: false,
            speed: true,
            numbers: true,
            names: true,
            captions: false,
            begun: 0,
            stood: false,
            discord: Shows::default(),
            bots: 5.0,
            skill: 0,
            map: "causeway".into(),
            updates: true,
            crosshair: Crosshair::default(),
            keys: Keys::default(),
        }
    }
}

/// A folder of our own, where the system wants it.
fn folder() -> Option<PathBuf> {
    let var = |name| std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute());
    if cfg!(windows) {
        // Not the one that wanders from computer to computer: new versions wait in it.
        Some(var("LOCALAPPDATA")?.join("Instagib Arena"))
    } else if cfg!(target_os = "macos") {
        Some(var("HOME")?.join("Library/Application Support/Instagib Arena"))
    } else {
        Some(var("XDG_CONFIG_HOME").or_else(|| Some(var("HOME")?.join(".config")))?.join("instagib-arena"))
    }
}

pub fn file() -> Option<PathBuf> {
    Some(folder()?.join("settings.json"))
}

impl Settings {
    /// What cannot be read is as it was at first.
    pub fn load(from: &Path) -> Settings {
        let text = std::fs::read(from).unwrap_or_default();
        serde_json::from_slice::<Settings>(&text).unwrap_or_default().checked()
    }

    /// The old file stays whole when this one cannot be written.
    pub fn save(&self, to: &Path) -> std::io::Result<()> {
        if let Some(folder) = to.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let new = to.with_extension("new");
        std::fs::write(&new, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(new, to)
    }

    /// The web game's limits, whatever the file says.
    pub fn checked(mut self) -> Settings {
        let keep = |v: &mut f64, low: f64, high: f64, other: f64| {
            *v = if v.is_finite() { v.clamp(low, high) } else { other };
        };
        keep(&mut self.sensitivity, 0.05, 30.0, 2.5);
        keep(&mut self.dpi, 50.0, 32_000.0, 800.0);
        keep(&mut self.vertical, 0.1, 3.0, 1.0);
        keep(&mut self.zoom_sensitivity, 0.1, 3.0, 1.0);
        keep(&mut self.fov, 60.0, 110.0, 90.0);
        keep(&mut self.zoom_fov, 20.0, 85.0, 55.0);
        keep(&mut self.volume, 0.0, 1.0, 0.7);
        keep(&mut self.effects, 0.0, 1.0, 1.0);
        keep(&mut self.announcer, 0.0, 1.0, 1.0);
        keep(&mut self.bots, 1.0, 7.0, 5.0);
        keep(&mut self.limit, 0.0, 2000.0, 0.0);
        self.skill = self.skill.min(2);
        if !crate::world::MAPS.iter().any(|m| m.0 == self.map) {
            self.map.clear();
        }
        if self.limit < 30.0 {
            self.limit = 0.0;
        }
        self
    }

    /// Radians for one count.
    pub fn turn(&self) -> f64 {
        (self.sensitivity * M_YAW_DEG).to_radians()
    }

    /// How far the mouse goes for a full turn.
    pub fn cm_for_a_turn(&self) -> f64 {
        360.0 / (self.sensitivity * M_YAW_DEG) / self.dpi * 2.54
    }

    pub fn policy(&self, refresh: f64) -> Policy {
        match self.frames {
            Frames::Free => Policy::Uncapped { cap: (self.limit > 0.0).then_some(self.limit) },
            Frames::Screen => Policy::Vrr { refresh },
            Frames::VSync => Policy::VSync { refresh },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_saved_comes_back() {
        let to = std::env::temp_dir().join(format!("instagib-settings-{}", std::process::id())).join("settings.json");
        let mut s = Settings { sensitivity: 1.23, ..Settings::default() };
        s.keys.set(Action::Jump, 1, Some(Bind::Mouse(MouseButton::Other(5))));
        s.keys.set(Action::Dash, 0, None);
        s.save(&to).unwrap();
        assert_eq!(Settings::load(&to), s);
        // Somebody wrote into it, or an older version did.
        std::fs::write(&to, r#"{"sensitivity": 1e9, "fov": 100, "keys": {"Jump": ["KeyJ"]}, "map": "gone", "new": 1}"#)
            .unwrap();
        let read = Settings::load(&to);
        assert_eq!((read.sensitivity, read.fov, read.zoom_fov), (30.0, 100.0, 55.0));
        assert_eq!(read.map, "");
        assert_eq!(read.keys.action(Bind::Key(Code::KeyJ)), Some(Action::Jump));
        assert_eq!(read.keys.action(Bind::Key(Code::KeyW)), Some(Action::Forward));
        std::fs::write(&to, "{").unwrap();
        assert_eq!(Settings::load(&to), Settings::default());
        std::fs::remove_dir_all(to.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_key_does_one_thing() {
        let mut keys = Keys::default();
        keys.set(Action::Jump, 1, Some(Bind::Key(Code::KeyW)));
        assert_eq!(keys.action(Bind::Key(Code::KeyW)), Some(Action::Jump));
        assert_eq!(keys.action(Bind::Key(Code::Space)), Some(Action::Jump));
        assert_eq!(keys.0[0], [None, None]);
    }

    #[test]
    fn a_full_turn_is_as_long_as_the_web_game_says() {
        // 2.5 at 800 dpi: 360 / (2.5 * 0.022 * 800) * 2.54.
        assert!((Settings::default().cm_for_a_turn() - 20.7818).abs() < 1e-3);
    }
}
