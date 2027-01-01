//! The bundled icons: solid plates on a 24-unit grid. The second tone takes half the ink.

use crate::color::Color;
use crate::draw::Icon;

/// The name in Aeperion Display 1.500, bold, with the letters of the shop's logo: outlines, never the font
/// itself. The website's `public/wordmark.svg`.
pub const WORDMARK: Icon = Icon::new(
    "wordmark",
    include_str!("../../../assets/icons/wordmark.svg"),
);
pub const WORD_RATIO: f32 = 7.134;

macro_rules! icons {
    ($($name:ident = $file:literal),* $(,)?) => {
        $(pub const $name: Icon = Icon::new($file, include_str!(concat!("../../../assets/icons/", $file, ".svg")));)*
        /// Every plain icon, for the gallery and to check that all of them parse.
        pub const ALL: &[Icon] = &[$($name),*];
    };
}

icons! {
    AIM = "aim",
    ANNOUNCEMENT = "announcement",
    ARROW_DOWN = "arrow-down",
    ARROW_UP = "arrow-up",
    BALL = "ball",
    BESIDE = "beside",
    BIN = "bin",
    BOARD = "board",
    BOLT = "bolt",
    BORDER = "border",
    BRUSH = "brush",
    CALENDAR = "calendar",
    CHAT = "chat",
    CHECK = "check",
    CLANS = "clans",
    CLICK = "click",
    CLIP = "clip",
    CLOCK = "clock",
    COLOURS = "colours",
    COLUMNS = "columns",
    COPY = "copy",
    CROSSHAIR = "crosshair",
    CROWN = "crown",
    CUT_LINE = "cut-line",
    DICE = "dice",
    DISCORD = "discord",
    DOWN = "down",
    DOWNLOAD = "download",
    ENLARGE = "enlarge",
    EVENT = "event",
    EVERYWHERE = "everywhere",
    EYE = "eye",
    FACE = "face",
    FIGURE = "figure",
    FLAG = "flag",
    FLAKE = "flake",
    FOLD = "fold",
    FOLDER = "folder",
    FRAME = "frame",
    FRAME_BACK = "frame-back",
    FRAME_ON = "frame-on",
    GAME = "game",
    GAMEPAD = "gamepad",
    GLOBE = "globe",
    GRID = "grid",
    GYRO = "gyro",
    HALVES = "halves",
    HANDOVER = "handover",
    HAT = "hat",
    HEART = "heart",
    HEART_GIVEN = "heart-given",
    HIDE = "hide",
    HISTORY = "history",
    HUD = "hud",
    IMAGE = "image",
    INBOX = "inbox",
    INFO = "info",
    KEYBOARD = "keyboard",
    KICK = "kick",
    LAYOUT = "layout",
    LEAVE = "leave",
    LEFT = "left",
    LEVEL = "level",
    LINK = "link",
    LIST = "list",
    LOCK = "lock",
    MAGNET = "magnet",
    MARK = "mark",
    MARKS = "marks",
    MARK_BACK = "mark-back",
    MARK_ON = "mark-on",
    MINUS = "minus",
    MONITOR = "monitor",
    MORE = "more",
    MOUSE = "mouse",
    MOUSEPAD = "mousepad",
    MOUSE_LEFT = "mouse-left",
    NEXT = "next",
    NUMBERS = "numbers",
    ONE_LARGE = "one-large",
    OPEN_FILE = "open-file",
    OUT = "out",
    PAUSE = "pause",
    PAW = "paw",
    PENCIL = "pencil",
    PEOPLE = "people",
    PIN = "pin",
    PLAY = "play",
    PLUS = "plus",
    PODIUM = "podium",
    POINTER = "pointer",
    PROMO = "promo",
    REFRESH = "refresh",
    REPORT = "report",
    RESTART = "restart",
    RIGHT = "right",
    RINGS = "rings",
    ROOM = "room",
    SAVE_FILE = "save-file",
    SEARCH = "search",
    SETTINGS = "settings",
    SHARE = "share",
    SHIELD = "shield",
    SHIRT = "shirt",
    SHRINK = "shrink",
    SHUFFLE = "shuffle",
    SIDE_RED = "side-red",
    SILENT = "silent",
    SLIDERS = "sliders",
    SPEAKER = "speaker",
    STACKED = "stacked",
    STATS = "stats",
    STOPWATCH = "stopwatch",
    STYLES = "styles",
    SUPPORT = "support",
    SURVIVE = "survive",
    SWAP = "swap",
    SWITCH = "switch",
    SWITCHING = "switching",
    SWORDS = "swords",
    TALL = "tall",
    TARGET = "target",
    TEAMS = "teams",
    TILES = "tiles",
    TITLE = "title",
    TRACE = "trace",
    TRACK = "track",
    TRAIN = "train",
    TYPE = "type",
    UNDO = "undo",
    UNFOLD = "unfold",
    UP = "up",
    UPDATE = "update",
    USER = "user",
    WEAPON = "weapon",
    WIDE = "wide",
    WRENCH = "wrench",
    X = "x",
}

macro_rules! tier {
    ($name:literal) => {
        Icon::new(
            concat!("tier-", $name),
            include_str!(concat!("../../../assets/icons/tier-", $name, ".svg")),
        )
    };
}

/// The rank tiers, told apart by silhouette first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    Iron,
    Bronze,
    Silver,
    Gold,
    Platinum,
    Diamond,
    Master,
    Boundless,
}

impl Tier {
    pub const ALL: [Tier; 8] = [
        Tier::Iron,
        Tier::Bronze,
        Tier::Silver,
        Tier::Gold,
        Tier::Platinum,
        Tier::Diamond,
        Tier::Master,
        Tier::Boundless,
    ];

    /// Its stroke colour on the panels of the theme in use.
    pub fn color(self) -> Color {
        crate::theme::tiers()[self as usize]
    }

    pub const fn badge(self) -> Icon {
        match self {
            Tier::Iron => tier!("iron"),
            Tier::Bronze => tier!("bronze"),
            Tier::Silver => tier!("silver"),
            Tier::Gold => tier!("gold"),
            Tier::Platinum => tier!("platinum"),
            Tier::Diamond => tier!("diamond"),
            Tier::Master => tier!("master"),
            Tier::Boundless => tier!("boundless"),
        }
    }
}
