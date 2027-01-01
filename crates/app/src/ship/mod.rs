//! What a program for players does besides the game: it is there once, puts newer versions of itself
//! in place, says what is in it, leaves a note when it breaks, and goes without a trace.
//!
//! [`called`] comes first in `main`, [`Ship::begin`] before the window, [`Ship::tick`] once in each turn
//! of the game's loop, [`on_card`] with every graphics card, and [`End::end`] when the window is gone.
//! docs/RELEASES.md has the whole of it.

#[cfg(target_os = "linux")]
mod entry;
mod forget;
mod front;
#[cfg(windows)]
mod installed;
#[cfg(test)]
mod lost;
mod notes;
mod state;
mod system;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use aim_update::trust::Trust;
use aim_update::{App, Life, SYSTEM, Updater, Version, this_program};

pub use notes::on_card;
pub use state::{Press, State};

pub const VERSION: &str = env!("INSTAGIB_VERSION");
/// "dev" in a program that nobody has packed.
pub const COMMIT: &str = env!("INSTAGIB_COMMIT");
/// A build for `tools/try-update.sh`, which believes another server and other keys.
pub const TRIAL: bool = cfg!(feature = "trial");

/// Where somebody finds the game who has to fetch it by hand.
const SITE: &str = "https://instagib.win/download";

/// What a later version may write in a way that this one cannot read.
const DOCUMENTS: &[&str] = &["settings.json"];

/// Filled in a packed program alone.
const FILES: Option<ig_shell::files::Inside> = include!(concat!(env!("OUT_DIR"), "/assets.rs"));

/// The mark, for the window. A Mac has it in the bundle.
pub fn icon() -> Option<winit::window::Icon> {
    winit::window::Icon::from_rgba(include_bytes!("icon/window-64.rgba").to_vec(), 64, 64).ok()
}

/// The first thing of all. `Some`: this start was none of the game, and it is over.
pub fn called() -> Option<ExitCode> {
    system::attach_console();
    if let Some(files) = FILES {
        ig_shell::files::inside(files);
    }
    let given: Vec<OsString> = std::env::args_os().skip(1).collect();
    // Started to put a new version in place, or to say which one this is.
    if let Some(code) = aim_update::called(&given, this_app, can_start) {
        return Some(code);
    }
    let words: Vec<&str> = given.iter().map(|word| word.to_str().unwrap_or_default()).collect();
    match words.as_slice() {
        ["--version"] => println!("instagib {VERSION} {COMMIT}"),
        ["--forget", what, rest @ ..] => return Some(forget::called(what, rest)),
        #[cfg(target_os = "linux")]
        ["--menu-entry", what] => return Some(entry::called(what)),
        _ => return None,
    }
    Some(ExitCode::SUCCESS)
}

/// This program, for the player whose folder that is.
fn this_app(player: PathBuf) -> App {
    let version = VERSION.parse().unwrap_or(Version(0, 0, 0));
    // As text in the program, where the release tool looks for it. A compiler may write so short a one
    // into its instructions.
    let build = std::hint::black_box(COMMIT).into();
    App { version, build, system: SYSTEM, trust: Trust::here(), player, documents: DOCUMENTS }
}

/// What has to work before a window can open, for a new version that is asked about itself. And the sounds:
/// without them the game would open and be mute. They are not in the repository, so a package can have been
/// made with some that belong to another commit.
fn can_start() -> bool {
    let all = crate::picture::assets().and_then(|_| crate::picture::sounds());
    all.inspect_err(|e| eprintln!("instagib: {e}")).is_ok()
}

/// What has come of a [`Ship::tick`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Same,
    /// [`Ship::state`] says something else now.
    News,
    /// Time to close: whoever puts the new version in place waits for that.
    Leave,
}

/// The game thread's end of it. The default keeps nothing and asks nobody.
#[derive(Default)]
pub struct Ship {
    updater: Option<Updater>,
    /// What the player has been told of it, as the updater counts.
    told: Option<u32>,
    automatic: bool,
    quiet: bool,
    state: State,
    /// Where notes of crashes lie.
    notes: Option<PathBuf>,
    leaving: Option<front::Leaving>,
}

/// The main thread's.
#[derive(Default)]
pub struct End {
    life: Option<Life>,
    front: Option<front::Front>,
}

impl Ship {
    /// Before the window opens. `folder`: the player's own; without one, as in a run that nobody sees,
    /// nothing is kept and nobody is asked. `link`: what we were started for. `None`: another copy is open
    /// and has been told to come forward, with that link, or the version before this one takes over. Either
    /// way this process ends.
    pub fn begin(folder: Option<&Path>, link: Option<&str>) -> Option<(Ship, End)> {
        let Some(folder) = folder else { return Some(Default::default()) };
        let notes = folder.join("crashes");
        notes::watch(&notes);
        let front = match front::front(folder, link) {
            Ok(Some(front)) => front,
            Ok(None) => return None,
            // A game that keeps nothing is better than none.
            Err(e) => {
                eprintln!("instagib: {e}");
                return Some(Default::default());
            }
        };
        let mut life = Life::begin(this_app(folder.into()), this_program(), std::env::args_os().skip(1).collect())?;
        // A version that answers well for itself and breaks all the same: tools/try-update.sh.
        #[cfg(feature = "trial")]
        assert!(std::env::var("INSTAGIB_TRIAL_BREAKS").is_err(), "this version breaks, as it was asked to");
        #[cfg(windows)]
        installed::tell_version(VERSION);
        // Nobody has packed a "dev", and without keys there is nobody to ask.
        let can_be_new = COMMIT != "dev" && SYSTEM != "no-package" && Trust::here().has_keys();
        let updater = can_be_new.then(|| life.updater(false).inspect_err(|e| eprintln!("instagib: no updates: {e}")));
        let mut state = State::new(can_be_new);
        (state.fault, state.stuck) = (notes::is_new(&notes), life.is_stuck());
        let leaving = Some(front.leaving());
        let ship =
            Ship { updater: updater.and_then(Result::ok), state, notes: Some(notes), leaving, ..Ship::default() };
        Some((ship, End { life: Some(life), front: Some(front) }))
    }

    /// The window is there to be seen, or not. A new version that shows nothing in one that is, goes back
    /// to the one before.
    pub fn seen(&self, yes: bool) {
        self.updater.iter().for_each(|updater| updater.set_in_sight(yes));
    }

    /// Once in each turn of the loop, also when nobody can see the window. `quiet`: the player is on a
    /// page, in no match and not on the way to one. `automatic`: new versions may come by themselves.
    /// `drawn`: this turn made a picture.
    pub fn tick(&mut self, quiet: bool, automatic: bool, drawn: bool) -> Turn {
        let Some(updater) = &self.updater else { return Turn::Same };
        updater.turn(drawn);
        if let Some(yes) = (!drawn).then(system::is_in_front).flatten() {
            updater.set_in_sight(yes);
        }
        if automatic != self.automatic {
            updater.set_automatic(automatic);
            self.automatic = automatic;
        }
        updater.set_quiet(quiet);
        // Asked in the same turn in which the window closes: nothing can begin in between.
        if updater.leaves(quiet) {
            return Turn::Leave;
        }
        let changes = updater.changes();
        if self.told == Some(changes) && self.quiet == quiet {
            return Turn::Same;
        }
        (self.told, self.quiet) = (Some(changes), quiet);
        self.state.follow(&updater.stage(), &updater.facts(), quiet);
        Turn::News
    }

    /// The server has said that it plays by other rules, so there may be a new version. It is looked for now,
    /// and nothing is fetched that would not have come by itself: nobody has pressed anything.
    pub fn refresh(&self) {
        self.updater.iter().for_each(Updater::refresh);
    }

    /// For the pages.
    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn press(&mut self, what: Press) {
        match (what, &self.updater) {
            (Press::Look, Some(updater)) => updater.look_now(),
            (Press::Afresh, Some(updater)) => updater.begin_again(),
            (Press::Restart(version), Some(updater)) => updater.restart(version),
            (Press::Look | Press::Afresh | Press::Restart(_), None) => {}
            (Press::Fetch, _) => {
                if let Err(e) = crate::browser::open(SITE) {
                    eprintln!("{SITE} could not be opened: {e}");
                }
            }
            (Press::Licences, _) => match licences() {
                Ok(file) => system::open(&file),
                Err(e) => eprintln!("instagib: the licences: {e}"),
            },
            (Press::Notes, _) => {
                self.state.fault = false;
                self.notes.iter().for_each(|folder| system::open(folder));
            }
            (Press::Dismiss, _) => self.state.fault = false,
        }
    }
}

impl Drop for Ship {
    /// The window is about to go. Whoever starts the game now waits for us instead of calling us.
    fn drop(&mut self) {
        if let Some(leaving) = &self.leaving {
            leaving.say();
        }
    }
}

impl End {
    /// `each`: another start asks for this one's window, and was perhaps started for a link.
    pub fn listen(&mut self, each: impl Fn(Option<String>) + Send + 'static) {
        if let Some(front) = &mut self.front {
            front.listen(each);
        }
    }

    /// The last thing the program does; only the first call counts. A failure is written down and told in
    /// a box, unless the version before this one takes over.
    pub fn end(&mut self, result: &Result<(), String>) {
        let Some(life) = self.life.take() else { return };
        let note = result.as_ref().err().and_then(|why| notes::failed(why));
        let goes_on = life.end(result.is_ok());
        if let (Err(why), false, false) = (result, goes_on, TRIAL) {
            system::tell("Instagib Arena could not go on", why, note.as_deref());
        }
    }
}

/// Whose work is in the game, as it lies beside every program that was packed.
fn licences() -> std::io::Result<PathBuf> {
    let program = this_program();
    let beside = program.parent().unwrap_or(Path::new("")).join(if cfg!(target_os = "macos") {
        "../Resources/Licences.txt"
    } else {
        aim_update::names::LICENCES
    });
    beside.canonicalize().or_else(|_| {
        // Somebody runs the program alone.
        let file = std::env::temp_dir().join("Instagib Arena licences.txt");
        std::fs::write(&file, include_str!("licences.txt")).map(|()| file)
    })
}
