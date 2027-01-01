//! What can be set about a controller, and what comes out of whatever was saved: `src/pad/settings.ts`
//! of the web game. It is kept in the settings under `pad` and nowhere else, for each kind of
//! controller its own, in the web game's format.

use serde_json::{Map, Value};

use crate::code;
use crate::kind::Kind;
use crate::stick::{Limit, Stick, number, plain, switch};

/// By place, not by print: `A` is the lower one, a cross on PlayStation's and B on Nintendo's. In the
/// order browsers count them, and under the names the web game keeps them by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Button {
    A,
    B,
    X,
    Y,
    Lb,
    Rb,
    Lt,
    Rt,
    View,
    Menu,
    Ls,
    Rs,
    Up,
    Down,
    Left,
    Right,
    Home,
    /// The touchpad's click, Share, or Switch's Capture.
    Touch,
    /// What is on the back. Whose is which: [`crate::signs::word`].
    P1,
    P2,
    P3,
    P4,
}

impl Button {
    pub const ALL: [Button; 22] = {
        use Button::*;
        [A, B, X, Y, Lb, Rb, Lt, Rt, View, Menu, Ls, Rs, Up, Down, Left, Right, Home, Touch, P1, P2, P3, P4]
    };
    const NAMES: [&str; 22] = [
        "a", "b", "x", "y", "lb", "rb", "lt", "rt", "view", "menu", "ls", "rs", "up", "down", "left", "right", "home",
        "touch", "p1", "p2", "p3", "p4",
    ];

    pub fn bit(self) -> u32 {
        1 << self as u32
    }

    /// As it is kept.
    pub fn name(self) -> &'static str {
        Button::NAMES[self as usize]
    }

    pub fn named(name: &str) -> Option<Button> {
        Button::NAMES.iter().position(|n| *n == name).map(|i| Button::ALL[i])
    }
}

/// What a button can do in a match.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Does {
    Fire,
    Boost,
    Jump,
    Dash,
    Zoom,
    Center,
    Gyro,
    Inspect,
    Taunt,
    Gg,
    Nice,
    Chat,
    Scores,
    Pause,
}

impl Does {
    pub const ALL: [Does; 14] = {
        use Does::*;
        [Fire, Boost, Jump, Dash, Zoom, Center, Gyro, Inspect, Taunt, Gg, Nice, Chat, Scores, Pause]
    };
    const NAMES: [&str; 14] = [
        "fire", "boost", "jump", "dash", "zoom", "center", "gyro", "inspect", "taunt", "gg", "nice", "chat", "scores",
        "pause",
    ];

    pub fn name(self) -> &'static str {
        Does::NAMES[self as usize]
    }

    pub fn label(self) -> &'static str {
        match self {
            Does::Fire => "Fire",
            Does::Boost => "Boost",
            Does::Jump => "Jump",
            Does::Dash => "Dash",
            Does::Zoom => "Zoom",
            Does::Center => "Center view",
            Does::Gyro => "Gyro pause",
            Does::Inspect => "Inspect gun",
            Does::Taunt => "Taunt",
            Does::Gg => "Say “Good game”",
            Does::Nice => "Say “Nice shot”",
            Does::Chat => "Chat",
            Does::Scores => "Scoreboard",
            Does::Pause => "Menu",
        }
    }

    /// Where there is less room.
    pub fn short(self) -> &'static str {
        match self {
            Does::Inspect => "Inspect",
            Does::Gg => "“Good game”",
            Does::Nice => "“Nice shot”",
            Does::Scores => "Scores",
            other => other.label(),
        }
    }
}

/// Up to two buttons for each thing, in the order of [`Does::ALL`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binds(pub [[Option<Button>; 2]; 14]);

impl Binds {
    /// Nothing you need while you run and aim takes a thumb off a stick: that is what the shoulders are
    /// for. Jump and Dash are on the face too, where people look for them.
    pub const DEFAULT: Binds = {
        use Button::*;
        Binds([
            [Some(Rt), None],
            [Some(Lt), None],
            [Some(Lb), Some(A)],
            [Some(Rb), Some(B)],
            [Some(Ls), Some(Rs)],
            [Some(X), None],
            [Some(Touch), None],
            [Some(Y), None],
            [Some(Up), None],
            [Some(Left), None],
            [Some(Right), None],
            [Some(Down), None],
            [Some(View), None],
            [Some(Menu), None],
        ])
    };

    pub fn of(&self, does: Does) -> [Option<Button>; 2] {
        self.0[does as usize]
    }

    /// Whoever had this button gets the old one, so that nothing ends up without. Says who.
    pub fn bind(&mut self, does: Does, slot: usize, button: Option<Button>) -> Option<Does> {
        let old = self.0[does as usize][slot];
        let mut moved = None;
        if button.is_some() {
            for other in Does::ALL {
                for (i, had) in self.0[other as usize].iter_mut().enumerate() {
                    if *had != button || (other == does && i == slot) {
                        continue;
                    }
                    *had = old;
                    if other != does {
                        moved = Some(other);
                    }
                }
            }
        }
        self.0[does as usize][slot] = button;
        moved
    }

    /// What each button does. Menu always opens the menu, or nobody finds back.
    pub fn table(&self) -> [Option<Does>; 22] {
        let mut out = [None; 22];
        for does in Does::ALL {
            for button in self.of(does).into_iter().flatten() {
                out[button as usize] = Some(does);
            }
        }
        out[Button::Menu as usize].get_or_insert(Does::Pause);
        out
    }

    /// Saved ones, over what there is. A button does one thing.
    fn clean(had: &Map<String, Value>) -> Binds {
        let mut taken = 0u32;
        let mut one = |b: Option<Button>| {
            let b = b.filter(|b| taken & b.bit() == 0)?;
            taken |= b.bit();
            Some(b)
        };
        let mut out = Binds([[None; 2]; 14]);
        let saved = |does: Does| had.get(does.name()).and_then(Value::as_array);
        for does in Does::ALL {
            if let Some(two) = saved(does) {
                let at = |i: usize| two.get(i).and_then(Value::as_str).and_then(Button::named);
                out.0[does as usize] = [one(at(0)), one(at(1))];
            }
        }
        // What is new since then gets its own buttons, if they are free.
        for does in Does::ALL {
            if saved(does).is_none() {
                out.0[does as usize] = Binds::DEFAULT.of(does).map(&mut one);
            }
        }
        out
    }

    fn said(&self) -> Value {
        let name = |b: Option<Button>| Value::from(b.map_or("", Button::name));
        Value::Object(Does::ALL.iter().map(|d| (d.name().into(), self.of(*d).map(name).to_vec().into())).collect())
    }
}

/// Whose signs are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Symbols {
    /// Those of the one in the hands.
    #[default]
    Auto,
    Xbox,
    PlayStation,
    Nintendo,
}

/// When turning the controller turns the view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GyroWhen {
    #[default]
    Always,
    Zoom,
    Hold,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setup {
    /// The right stick.
    pub stick: Stick,
    pub binds: Binds,
    /// Of the left stick's way.
    pub dead_move: f64,
    /// How far down a trigger fires.
    pub trigger: f64,
    pub rumble: bool,
    pub symbols: Symbols,
    pub gyro: bool,
    /// A browser asks before it reads a DualSense Edge's back buttons. Here they are simply there; kept
    /// for the web game.
    pub backs: bool,
    pub gyro_when: GyroWhen,
    /// 1: turn it 10°, the view turns 10°.
    pub gyro_turn: f64,
    pub gyro_tilt: f64,
}

impl Setup {
    pub const DEFAULT: Setup = Setup {
        stick: Stick::DEFAULT,
        binds: Binds::DEFAULT,
        dead_move: 0.12,
        trigger: 0.35,
        rumble: true,
        symbols: Symbols::Auto,
        gyro: false,
        backs: false,
        gyro_when: GyroWhen::Always,
        gyro_turn: 2.0,
        gyro_tilt: 1.5,
    };
}

impl Default for Setup {
    fn default() -> Setup {
        Setup::DEFAULT
    }
}

pub const DEAD_MOVE: Limit = Limit { least: 0.0, most: 0.4, step: 0.01 };
pub const TRIGGER: Limit = Limit { least: 0.05, most: 0.9, step: 0.05 };
pub const GYRO: Limit = Limit { least: 0.2, most: 8.0, step: 0.1 };

impl Setup {
    /// Anything at all in, a setup that works out: it was typed in as a code, or an older version saved it.
    pub fn clean(s: &Map<String, Value>) -> Setup {
        let mut out = Setup { stick: Stick::clean(s), ..Setup::DEFAULT };
        number(s, "deadMove", DEAD_MOVE, &mut out.dead_move);
        number(s, "trigger", TRIGGER, &mut out.trigger);
        number(s, "gyroTurn", GYRO, &mut out.gyro_turn);
        number(s, "gyroTilt", GYRO, &mut out.gyro_tilt);
        switch(s, "rumble", &mut out.rumble);
        switch(s, "gyro", &mut out.gyro);
        switch(s, "backs", &mut out.backs);
        out.symbols = match s.get("symbols").and_then(Value::as_str) {
            Some("xbox") => Symbols::Xbox,
            Some("playstation") => Symbols::PlayStation,
            Some("nintendo") => Symbols::Nintendo,
            _ => Symbols::Auto,
        };
        out.gyro_when = match s.get("gyroWhen").and_then(Value::as_str) {
            Some("zoom") => GyroWhen::Zoom,
            Some("hold") => GyroWhen::Hold,
            _ => GyroWhen::Always,
        };
        if let Some(had) = s.get("binds").and_then(Value::as_object) {
            out.binds = Binds::clean(had);
        }
        out
    }

    fn all(&self) -> Map<String, Value> {
        let mut all = self.stick.said();
        let symbols = match self.symbols {
            Symbols::Auto => "auto",
            Symbols::Xbox => "xbox",
            Symbols::PlayStation => "playstation",
            Symbols::Nintendo => "nintendo",
        };
        let when = match self.gyro_when {
            GyroWhen::Always => "always",
            GyroWhen::Zoom => "zoom",
            GyroWhen::Hold => "hold",
        };
        for (name, v) in [
            ("binds", self.binds.said()),
            ("deadMove", plain(self.dead_move)),
            ("trigger", plain(self.trigger)),
            ("rumble", self.rumble.into()),
            ("symbols", symbols.into()),
            ("gyro", self.gyro.into()),
            ("backs", self.backs.into()),
            ("gyroWhen", when.into()),
            ("gyroTurn", plain(self.gyro_turn)),
            ("gyroTilt", plain(self.gyro_tilt)),
        ] {
            all.insert(name.into(), v);
        }
        all
    }

    /// Only what differs from how the game comes.
    pub fn less(&self) -> Map<String, Value> {
        let new = Setup::DEFAULT.all();
        self.all().into_iter().filter(|(k, v)| new.get(k) != Some(v)).collect()
    }

    /// To give away, like the crosshair's.
    pub fn code(&self) -> String {
        format!("IGP-{}", code::write(Value::Object(self.less()).to_string().as_bytes()))
    }

    pub fn from_code(code: &str) -> Option<Setup> {
        let code = code.trim();
        let body = code.get(4..).filter(|b| code[..4].eq_ignore_ascii_case("IGP-") && (2..=4000).contains(&b.len()))?;
        match serde_json::from_slice(&code::read(body)?).ok()? {
            Value::Object(all) => Some(Setup::clean(&all)),
            _ => None,
        }
    }

    /// The setup of a kind, out of everything that is kept about controllers.
    pub fn of(saved: &Value, kind: Kind) -> Setup {
        let own = saved.get("by").and_then(|by| by.get(kind.name())).unwrap_or(saved);
        own.as_object().map_or(Setup::DEFAULT, Setup::clean)
    }

    /// Puts the setup of a kind into what is kept, and leaves what the others have. None puts it back to
    /// how the game comes. Null: there is nothing left to keep.
    pub fn save(saved: &Value, kind: Kind, next: Option<&Setup>) -> Value {
        let mut old = saved.as_object().cloned().unwrap_or_default();
        let by = old.remove("by").unwrap_or_default();
        old.remove("last");
        let mut all = Map::new();
        for k in Kind::ALL {
            let own = if k == kind {
                next.map(Setup::less).or_else(|| (!old.is_empty()).then(Map::new))
            } else {
                by.get(k.name()).and_then(Value::as_object).cloned()
            };
            // An empty one says "as it comes", where there is an older one for all.
            if let Some(own) = own.filter(|o| !o.is_empty() || !old.is_empty()) {
                all.insert(k.name().into(), own.into());
            }
        }
        if all.is_empty() && old.is_empty() {
            return Value::Null;
        }
        old.insert("by".into(), all.into());
        old.insert("last".into(), kind.name().into());
        old.into()
    }

    /// Whose setup is shown before a controller said what it is.
    pub fn last(saved: &Value) -> Kind {
        saved.get("last").and_then(Value::as_str).and_then(Kind::named).unwrap_or_default()
    }
}
