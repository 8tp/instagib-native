//! What the player chose, in a small file of their own. How everything comes at first is the web game's, out
//! of `assets/content.json`, and a code carries it over to a browser and back (`web.rs`).

pub mod auto;
mod binds;
pub mod flat;
pub mod looks;
#[cfg(test)]
#[path = "settings/tests.rs"]
mod more;
pub mod theme;
mod web;

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use aim_gpu::Policy;
use ig_presence::Shows;
use ig_sim::constants::M_YAW_DEG;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::ears::Choice;
pub use binds::{Action, Keys};
use looks::{Beam, Gun, Hit, Hud, Others, Picture, Walls};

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

    fn of(word: &str) -> Option<Shape> {
        ["cross", "cross-dot", "dot", "circle"].iter().position(|w| *w == word).map(|i| Shape::ALL[i])
    }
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
    /// The announcer says something at all.
    pub speaks: bool,
    pub sound: Choice,
    pub fullscreen: bool,
    pub frames: Frames,
    /// Frames in a second at most, 0 for no limit. Only with [`Frames::Free`].
    pub limit: f64,
    /// Simple graphics are the other way round.
    pub fine: bool,
    /// No shake, no flashes.
    pub calm: bool,
    pub gun: Gun,
    pub beam: Beam,
    pub hit: Hit,
    pub hud: Hud,
    pub walls: Walls,
    pub picture: Picture,
    pub others: Others,
    /// The Drive-in has its games hall. Off: its shutters are down.
    pub hall: bool,
    pub speed: bool,
    /// Frames in a second.
    pub numbers: bool,
    /// Over other players. [`Hud::near`] is more exact.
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
    /// Controllers, each kind its own setup, in the web game's format: `ig_pads::Setup`.
    pub pad: Value,
    /// Where the next match begins while the game looks after the picture itself.
    pub sharp: auto::Kept,
    /// What the web game keeps and we have no use for, as it came.
    pub web: Map<String, Value>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings::first().clone()
    }
}

/// A part of what the web game says about its settings.
pub(crate) fn content<T: DeserializeOwned>(part: &str) -> T {
    static ALL: LazyLock<Map<String, Value>> =
        LazyLock::new(|| ig_items::all().part("settings").expect("content.json is what the exporter writes"));
    // It is part of the program, and a test reads all of it.
    serde_json::from_value(ALL[part].clone()).expect("content.json is what the exporter writes")
}

static FIRST: LazyLock<Settings> = LazyLock::new(|| {
    let mut first = Settings::bare();
    web::take(&mut first, web::first());
    // Nothing of it is anybody's yet.
    first.web.clear();
    first
});

impl Settings {
    /// How everything comes.
    pub fn first() -> &'static Settings {
        &FIRST
    }

    /// What this program adds to the web game's, and a place for the rest.
    fn bare() -> Settings {
        let no = String::new;
        let (gun, beam) = (
            Gun { hidden: false, hands: true, motion: 1.0, offset: [0.0; 3], size: 1.0, side: Default::default() },
            Beam { width: 1.0, glow: 1.0, time: 1.0, push: true },
        );
        let hud = Hud {
            theme: no(),
            own: vec![],
            size: 1.0,
            near: false,
            feed: true,
            badge: Default::default(),
            chat: true,
            ping: true,
        };
        let light = flat::FLAT.light;
        let walls = Walls { flat: false, colors: no(), own: None, light, bright: 0.0, tint: no() };
        let picture = Picture {
            auto: None,
            scale: 1.0,
            plain_water: false,
            shadows: true,
            smooth: true,
            corners: true,
            bloom: true,
            bloom_strength: 0.0,
            less_shots: false,
            less_kills: false,
        };
        let others = Others {
            bright: false,
            color: no(),
            outline: true,
            outline_color: no(),
            outline_width: 0.0,
            parting: true,
        };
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
            gun,
            beam,
            hit: Hit { mark: Default::default(), color: no() },
            hud,
            walls,
            picture,
            others,
            hall: true,
            speed: false,
            numbers: false,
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
            pad: Value::Null,
            sharp: Default::default(),
            web: Map::new(),
        }
    }
}

/// How far each setting goes, as the web game has it. The mouse's go further here: a faster one is no
/// mistake.
pub fn range(of: &str) -> [f64; 2] {
    static ALL: LazyLock<Map<String, Value>> = LazyLock::new(|| content("ranges"));
    [0, 1].map(|i| ALL[of][i].as_f64().unwrap_or(i as f64))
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
        let first = Settings::first();
        let within = |v: &mut f64, of: &str, first: f64| {
            let [least, most] = range(of);
            keep(v, least, most, first);
        };
        within(&mut self.gun.size, "gunSize", first.gun.size);
        within(&mut self.beam.width, "beamWidth", first.beam.width);
        within(&mut self.beam.glow, "beamGlow", first.beam.glow);
        within(&mut self.beam.time, "beamTime", first.beam.time);
        within(&mut self.sound.kill, "killVolume", first.sound.kill);
        within(&mut self.others.outline_width, "enemyOutlineWidth", first.others.outline_width);
        // In halves, as its slider goes.
        self.others.outline_width = (self.others.outline_width * 2.0).round() / 2.0;
        self.gun.offset.iter_mut().for_each(|v| within(v, "viewmodelOffset", 0.0));
        for (v, most, other) in [
            (&mut self.gun.motion, 1.0, first.gun.motion),
            (&mut self.walls.light, 1.0, first.walls.light),
            (&mut self.walls.bright, 1.0, first.walls.bright),
            (&mut self.sound.music_volume, 1.0, first.sound.music_volume),
            (&mut self.picture.bloom_strength, 1.5, first.picture.bloom_strength),
        ] {
            keep(v, 0.0, most, other);
        }
        keep(&mut self.hud.size, 0.7, 1.5, 1.0);
        keep(&mut self.picture.scale, 0.5, 2.0, 1.0);
        for (color, first) in [
            (&mut self.hit.color, &first.hit.color),
            (&mut self.walls.tint, &first.walls.tint),
            (&mut self.others.color, &first.others.color),
            (&mut self.others.outline_color, &first.others.outline_color),
        ] {
            if !theme::is_hex(color) {
                color.clone_from(first);
            }
        }
        self.hud.own = theme::clean_own(std::mem::take(&mut self.hud.own));
        if self.walls.own.as_ref().is_some_and(|f| flat::Part::ALL.iter().any(|p| !theme::is_hex(f.of(p.0)))) {
            self.walls.own = None;
        }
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
    use aim_ui::input::{Code, MouseButton};
    use aim_ui::widgets::Bind;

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
