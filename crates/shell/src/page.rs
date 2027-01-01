//! How a page speaks with the rest of the game.

use std::cell::Cell;
use std::io::Write;
use std::path::PathBuf;
use std::rc::Rc;

use aim_ui::input::KeyPress;
use aim_ui::prelude::*;
use ig_desk::Desk;
use ig_items::{Loadout, Look};
pub use ig_net::message::{Mode, Room};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::kit::{Symbol, symbols};
use crate::staged::{FilmSaid, Lineup};

/// Every page there is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    Home,
    Create,
    Settings,
    /// None: the match itself.
    Match,
    Pause,
    /// Signing in and up, and what belongs to an account.
    Account,
    Locker,
    Market,
    Cases,
    /// The Top Shelf.
    Shelf,
    Trades,
    Progress,
    Weekly,
    /// The leaderboards.
    Ladder,
    Ranked,
    Friends,
    Mail,
    News,
    /// Somebody's card. Whose, [`Ask::Player`] says.
    Player,
    /// After a match.
    Results,
    Training,
    /// Being in the Drive-in: the world is the page.
    Plaza,
    /// At one of the machines there.
    Machine,
}

impl Page {
    /// By its name in small letters, for tools.
    pub fn named(name: &str) -> Option<Page> {
        use Page::*;
        let all = [
            Home, Create, Settings, Match, Pause, Account, Locker, Market, Cases, Shelf, Trades, Progress, Weekly,
            Ladder, Ranked, Friends, Mail, News, Player, Results, Training, Plaza, Machine,
        ];
        all.into_iter().find(|p| format!("{p:?}").eq_ignore_ascii_case(name))
    }

    /// As it is called on its own top bar.
    pub fn title(self) -> &'static str {
        match self {
            Page::Home => "Home",
            Page::Create => "Create match",
            Page::Settings => "Settings",
            Page::Match | Page::Pause => "Match",
            Page::Account => "Account",
            Page::Locker => "Locker",
            Page::Market => "Market",
            Page::Cases => "Cases",
            Page::Shelf => "Top Shelf",
            Page::Trades => "Trades",
            Page::Progress => "Progress",
            Page::Weekly => "Weekly challenge",
            Page::Ladder => "Leaderboard",
            Page::Ranked => "Ranked",
            Page::Friends => "Friends",
            Page::Mail => "Mail",
            Page::News => "What’s new",
            Page::Player => "Player",
            Page::Results => "Results",
            Page::Training => "Training",
            Page::Plaza => "Drive-in",
            Page::Machine => "Casino",
        }
    }
}

/// What a page asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// The fullest match of this kind, or of any.
    Online(Option<Mode>),
    /// This very one.
    Join(String),
    /// Into the ranked match the server made for us. It keeps nobody else's place for long, and whoever
    /// does not come has lost: nothing else gets in its way.
    Duel(String),
    /// The same only to look on.
    Watch(String),
    /// One of our own.
    Create {
        map: String,
        mode: Mode,
        public: bool,
        capacity: u32,
        bots: bool,
    },
    Bots(Mode),
    /// Bots keep us company until somebody else comes.
    Practise,
    Resume,
    Leave,
    Open(Page),
    /// To the page this one was opened from.
    Back,
    /// The card of somebody, by their name.
    Player(String),
    /// The page of trades, with an offer to somebody begun.
    Trade(String),
    /// A bug or an idea for the people who make the game: the question for it, over whatever page there is.
    Feedback,
    /// The settings have changed.
    Changed,
    Quit,
    /// A sound of the web game by its name there, as "coinIn": `src/game/sfx/ui-sounds.ts`, `samples.ts`.
    /// The number is its `detail` there: which coin of a run, how rare, on or off.
    Sound(&'static str, f32),
    /// Over the game's line, as JSON.
    Say(Value),
    /// A line that stays on top for a moment, whatever page comes.
    Tell(String),
    /// The same for an achievement, and what it paid.
    Earned {
        words: String,
        coins: u64,
    },
    Copy(String),
    /// In the system's browser. Only addresses of the game's own site are opened.
    Browse(String),
    /// What we wear or have on our card has changed, and is saved: the match and the plaza have to hear it.
    Loadout,
}

/// Something in three dimensions, drawn by the game where the page leaves room for it: behind
/// everything the page draws itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Doll {
    /// Where, in the page's own pixels.
    pub at: Rect,
    pub what: Shown,
    /// How far it is turned, in radians.
    pub turn: f32,
    /// 1 fills the place, 2 is twice as near.
    pub near: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shown {
    /// A robot in these clothes, with the railgun in its hands.
    Robot {
        looks: Loadout,
        /// Its own colour, where no dye covers it: one of the ten.
        skin: usize,
        /// What it does: an emote's id, and for how many seconds. None: it stands.
        doing: Option<(String, f32)>,
    },
    /// The railgun in this finish.
    Gun(Look),
    /// The same robot, who shows once what it would wear: a shot, a finisher, how it comes back or a
    /// trail. The seconds are since it was picked: when those begin anew, so does it.
    Plays { looks: Loadout, skin: usize, what: Look, since: f32 },
    /// Over the whole window: an intro, or for as long as [`crate::film_lasts`] what the Parting Shot of
    /// this robot leaves on the screen of whoever it got. The page draws nothing but what is behind it.
    Film {
        looks: Loadout,
        skin: usize,
        /// Whose robot it is.
        name: String,
        what: Look,
        since: f32,
        /// An intro has to be made ready first. Until it is on, the page is drawn as ever, and this is the
        /// robot on it.
        said: Rc<Cell<FilmSaid>>,
    },
    /// A hat, something for the face or the back, alone.
    Thing(Look),
    /// A shot in this colour, and how far it is, 0 to 1.
    Beam(Look, f32),
    /// A closed case of this kind, and how far it is open, 0 to 1.
    Case(String, f32),
    /// A car of the Drive-in.
    Car(Look),
    /// Not in a place of the page, but the whole picture behind it: everyone on a block, on the map that
    /// is loaded ([`crate::staged`]). The seconds are since the blocks began to come up. None: it is only
    /// made ready, and says so in [`Lineup::said`].
    Row(Rc<Lineup>, Option<f32>),
}

/// Small things a page wants to find again next time. One file each, `<name>.json`.
#[derive(Clone, Debug, Default)]
pub struct Keep(pub Option<PathBuf>);

impl Keep {
    fn file(&self, name: &str) -> Option<PathBuf> {
        Some(self.0.as_ref()?.join(format!("{name}.json")))
    }

    pub fn read<T: DeserializeOwned + Default>(&self, name: &str) -> T {
        let text = self.file(name).and_then(|f| std::fs::read(f).ok());
        text.and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default()
    }

    pub fn write(&self, name: &str, value: &impl Serialize) {
        self.put(name, value, false);
    }

    /// The same, and it waits until the disk has it: not for the thread that draws. False: that did not work.
    pub fn write_through(&self, name: &str, value: &impl Serialize) -> bool {
        self.put(name, value, true)
    }

    fn put(&self, name: &str, value: &impl Serialize, through: bool) -> bool {
        let Some(file) = self.file(name) else { return true };
        // Beside it first: whatever stops us halfway, the old one is still there.
        let beside = file.with_extension("new");
        let write = || {
            let mut out = std::fs::File::create(&beside)?;
            out.write_all(&serde_json::to_vec(value)?)?;
            if through {
                out.sync_all()?;
            }
            drop(out);
            std::fs::rename(&beside, &file)
        };
        let done = write();
        if let Err(e) = &done {
            eprintln!("{}: {e}", file.display());
            let _ = std::fs::remove_file(&beside);
        }
        done.is_ok()
    }
}

/// What is known of playing, for the pages that lead to it.
#[derive(Clone, Debug, Default)]
pub struct Lobby {
    /// The matches that run. None: the server has not said yet.
    pub rooms: Option<Vec<Room>>,
    /// The server looks for a match, or lets us in.
    pub waiting: bool,
    /// Why that did not work, or why there is no line at all.
    pub trouble: Option<String>,
    /// Where a new match would be, when there is none to join.
    pub fallback: &'static str,
    /// What a match with bots would be: how many, and where ("" is anywhere).
    pub bots: u32,
    pub map: String,
    /// A match is on, or the plaza, whatever page lies over it.
    pub playing: bool,
    /// That match is over, and only its replays still run.
    pub over: bool,
    /// Somebody is in the middle of something on the page that is shown: [`Pages::holds`].
    pub held: bool,
}

/// What a page is given each time it is built.
pub struct Cx<'a> {
    pub desk: &'a mut Desk,
    pub asks: &'a mut Vec<Ask>,
    /// What is to be drawn in three dimensions behind the page. Empty before every build.
    pub dolls: &'a mut Vec<Doll>,
    pub keep: &'a Keep,
    /// Seconds since the program began.
    pub now: f64,
    /// Milliseconds since 1970 by the server's clock, which is what its times mean.
    pub clock: f64,
    /// Nothing flies about: the player wants it calm.
    pub calm: bool,
    /// The good picture. Otherwise whatever costs much is left out.
    pub fine: bool,
    /// The game's line is up.
    pub online: bool,
    /// The name others see us under.
    pub name: &'a str,
    pub lobby: &'a Lobby,
}

impl Cx<'_> {
    pub fn ask(&mut self, ask: Ask) {
        self.asks.push(ask);
    }

    pub fn open(&mut self, page: Page) {
        self.asks.push(Ask::Open(page));
    }

    pub fn sound(&mut self, name: &'static str) {
        self.asks.push(Ask::Sound(name, 0.0));
    }

    /// One that depends on something: `playUi(name, detail)` of the web game.
    pub fn sound_of(&mut self, name: &'static str, detail: f32) {
        self.asks.push(Ask::Sound(name, detail));
    }
}

/// A crate's pages, with everything they remember.
pub trait Pages {
    /// The pages that are its own.
    fn has(&self, page: Page) -> bool;

    /// Builds one of them. May be called more than once in a frame; what it asks for counts once.
    fn view(&mut self, page: Page, ui: &mut Ui, cx: &mut Cx);

    /// On top of every page, a match included: an invitation, a match that was found. Most have none.
    fn over(&mut self, _page: Page, _ui: &mut Ui, _cx: &mut Cx) {}

    /// Something the server said over the game's line that is none of a match's business. `kind` is
    /// its `type`.
    fn heard(&mut self, _kind: &str, _message: &Value, _cx: &mut Cx) {}

    /// A key while a match has the keyboard. True: it was for something of ours that is up, and the
    /// match does not get it.
    fn key(&mut self, _press: &KeyPress, _cx: &mut Cx) -> bool {
        false
    }

    /// Once a frame, whatever page is shown.
    fn step(&mut self, _dt: f32, _cx: &mut Cx) {}

    /// Another page is shown now.
    fn opened(&mut self, _page: Page, _cx: &mut Cx) {}

    /// The player's level, if one of its pages knows it: for what others see of us in Discord.
    fn level(&mut self, _cx: &mut Cx) -> Option<u32> {
        None
    }

    /// The server looks for a ranked match for us.
    fn searching(&self) -> bool {
        false
    }

    /// From the first wish for a ranked match until we are in it, or nobody waits for us any more: the program
    /// does not end by itself now.
    fn is_promised(&self) -> bool {
        false
    }

    /// Its page is not to be taken away now: a case is being opened on it.
    fn holds(&self) -> bool {
        false
    }

    /// One of its pages is to show the card of this player.
    fn player(&mut self, _name: &str) {}

    /// The page of trades is to begin an offer to this player.
    fn trade(&mut self, _name: &str) {}

    /// Somebody has something to say to the people who make the game.
    fn feedback(&mut self) {}
}

pub fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Ffa => "Free for all",
        Mode::Tdm => "Team match",
        Mode::Duel => "Duel",
        Mode::Hill => "King of the Hill",
        Mode::Hub => "The Drive-in",
        Mode::Other => "Another mode",
    }
}

pub fn mode_sym(mode: Mode) -> Symbol {
    match mode {
        Mode::Tdm => symbols::TEAMS,
        Mode::Duel => symbols::DUEL,
        Mode::Hill => symbols::HILL,
        _ => symbols::FFA,
    }
}
