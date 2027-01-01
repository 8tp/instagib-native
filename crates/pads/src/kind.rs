//! What a controller is: whose signs are on it, and which setup is its own. `src/pad/families.ts`.

use aim_sdl::About;
use aim_ui::pad::Maker;

/// Whose buttons it has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Family {
    #[default]
    Xbox,
    PlayStation,
    Nintendo,
}

impl Family {
    /// For the toolkit's own signs.
    pub fn maker(self) -> Maker {
        match self {
            Family::Xbox => Maker::Xbox,
            Family::PlayStation => Maker::PlayStation,
            Family::Nintendo => Maker::Nintendo,
        }
    }
}

/// The ones with more buttons than the others.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Model {
    #[default]
    Plain,
    Elite,
    Edge,
    Switch2,
    /// Steam's own, and the Deck.
    Steam,
}

/// Each keeps a setup of its own: their sticks and triggers are not alike. `PAD_KINDS`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Kind {
    #[default]
    Xbox,
    Elite,
    PlayStation,
    Edge,
    Nintendo,
    Switch2,
    Other,
}

impl Kind {
    pub const ALL: [Kind; 7] =
        [Kind::Xbox, Kind::Elite, Kind::PlayStation, Kind::Edge, Kind::Nintendo, Kind::Switch2, Kind::Other];

    /// As it is kept.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Xbox => "xbox",
            Kind::Elite => "elite",
            Kind::PlayStation => "playstation",
            Kind::Edge => "edge",
            Kind::Nintendo => "nintendo",
            Kind::Switch2 => "switch2",
            Kind::Other => "other",
        }
    }

    pub fn named(name: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.name() == name)
    }

    /// Which one this setup is, in the settings.
    pub fn words(self) -> &'static str {
        match self {
            Kind::Xbox => "Xbox",
            Kind::Elite => "Xbox Elite",
            Kind::PlayStation => "PlayStation",
            Kind::Edge => "DualSense Edge",
            Kind::Nintendo => "Nintendo",
            Kind::Switch2 => "Switch 2 Pro",
            Kind::Other => "Other controllers",
        }
    }
}

/// The one in the hands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Make {
    pub family: Family,
    pub model: Model,
    pub kind: Kind,
    pub vendor: u16,
    pub product: u16,
    /// It has a sensor that can be read.
    pub gyro: bool,
    pub rumble: bool,
}

const SONY: u16 = 0x054c;
const NINTENDO: u16 = 0x057e;
const MICROSOFT: u16 = 0x045e;
const VALVE: u16 = 0x28de;

impl Make {
    /// How far off the middle a stick of it may rest.
    pub fn rests_within(&self) -> f64 {
        if self.model == Model::Switch2 { 0.2 } else { 0.12 }
    }

    pub fn of(about: &About) -> Make {
        let name = about.name.to_lowercase();
        let says = |words: &[&str]| words.iter().any(|w| name.contains(w));
        let family = match about.vendor {
            SONY => Some(Family::PlayStation),
            NINTENDO => Some(Family::Nintendo),
            MICROSOFT => Some(Family::Xbox),
            _ if says(&["playstation", "dualsense", "dualshock", "ps3", "ps4", "ps5"]) => Some(Family::PlayStation),
            _ if says(&["nintendo", "switch", "joy-con", "joycon", "pro controller"]) => Some(Family::Nintendo),
            _ if says(&["xbox", "xinput"]) => Some(Family::Xbox),
            _ => None,
        };
        let model = match (about.vendor, about.product) {
            (SONY, 0x0df2) => Model::Edge,
            (NINTENDO, 0x2069) => Model::Switch2,
            (MICROSOFT, 0x02e3 | 0x0b00 | 0x0b05 | 0x0b22) => Model::Elite,
            (VALVE, _) => Model::Steam,
            _ => Model::Plain,
        };
        let kind = match (model, family) {
            (Model::Elite, _) => Kind::Elite,
            (Model::Edge, _) => Kind::Edge,
            (Model::Switch2, _) => Kind::Switch2,
            (_, Some(Family::Xbox)) => Kind::Xbox,
            (_, Some(Family::PlayStation)) => Kind::PlayStation,
            (_, Some(Family::Nintendo)) => Kind::Nintendo,
            (_, None) => Kind::Other,
        };
        Make {
            family: family.unwrap_or_default(),
            model,
            kind,
            vendor: about.vendor,
            product: about.product,
            gyro: about.gyro,
            rumble: about.rumble,
        }
    }
}
