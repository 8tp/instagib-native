//! `--forget`: what the setup program asks for before the game is removed or written over. The
//! remover itself is never updated and knows of no file, so everything that has to go is known here.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use aim_update::App;
use aim_update::removal::{Part, Removal, finish, wipe};

use super::front::front;
use crate::{discord, schemes};

/// A copy of the game is open, or a new version is moving in: ask again later.
/// `tools/windows-setup/setup.nsi` has a text for each of these.
const BUSY: u8 = 3;
/// Something could not be removed, and standard error says what.
const FILES_STAY: u8 = 5;

/// What the player is to the server, `window.rs` has it beside the settings.
const SIGN_IN: &str = "session.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum What {
    /// The new version that waits for this copy. The player keeps everything.
    Update,
    SignIn,
    /// The player's folder too.
    All,
}

/// `--forget update|sign-in|all [--removing]`, and the last: what came with the program goes as well.
pub fn called(what: &str, rest: &[&str]) -> ExitCode {
    let what = match what {
        "update" => What::Update,
        "sign-in" => What::SignIn,
        "all" => What::All,
        _ => {
            eprintln!("--forget wants update, sign-in or all");
            return ExitCode::FAILURE;
        }
    };
    let Some(folder) = crate::settings::file().and_then(|file| Some(file.parent()?.to_path_buf())) else {
        eprintln!("there is no home folder");
        return ExitCode::FAILURE;
    };
    let app = super::this_app(folder);
    ExitCode::from(Forget { what, app, program: aim_update::this_program(), removes: rest == ["--removing"] }.go())
}

struct Forget {
    what: What,
    app: App,
    program: PathBuf,
    removes: bool,
}

impl Forget {
    /// Does it, and answers with the code the program ends with.
    fn go(self) -> u8 {
        let folder = self.app.player.clone();
        // An open copy would write its own again. For an update it is not in the way.
        let front = match (self.what != What::Update && folder.is_dir()).then(|| front(&folder, None)) {
            None => None,
            Some(Ok(Some(front))) => Some(front),
            Some(Ok(None)) => return BUSY,
            Some(Err(e)) => {
                eprintln!("instagib: {e}");
                None
            }
        };
        let Some(removal) = Removal::begin(&self.app, &self.program) else { return BUSY };
        let part = match (self.what, self.removes) {
            (What::Update, _) => Part::OnItsWay,
            (_, true) => Part::Copy,
            _ => Part::Updater,
        };
        let mut done = is_done(removal.clear(part));
        match self.what {
            What::Update => {}
            What::SignIn => done &= is_done(wipe(&folder.join(SIGN_IN))),
            What::All => {
                // Once while nobody else gets in, and once more for the lock itself.
                let _ = wipe(&folder);
                drop(front);
                done &= is_done(wipe(&folder));
            }
        }
        if self.removes || self.what == What::All {
            // What leads to this copy from elsewhere. Another copy keeps its own.
            done &= is_done(schemes::forget(&self.program, &discord::application()));
            #[cfg(target_os = "linux")]
            (done &= is_done(super::entry::remove_of(&self.program)));
        }
        if part == Part::Copy {
            done = done && is_done(finish(&self.app, Path::new(&self.program)));
        }
        if done { 0 } else { FILES_STAY }
    }
}

fn is_done<E: std::fmt::Display>(result: Result<(), E>) -> bool {
    result.inspect_err(|e| eprintln!("instagib: {e}")).is_ok()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    struct Place(PathBuf);

    impl Place {
        /// A program beside a player's folder with settings, a sign-in and an update that waits.
        fn new(name: &str) -> Place {
            let place = Place(std::env::temp_dir().join(format!("instagib-forget-{name}-{}", std::process::id())));
            let _ = fs::remove_dir_all(&place.0);
            for file in ["player/settings.json", "player/session.json", "player/updates/seen.json"] {
                fs::create_dir_all(place.0.join(file).parent().unwrap()).unwrap();
                fs::write(place.0.join(file), "x").unwrap();
            }
            fs::write(place.0.join("instagib-arena"), "x").unwrap();
            place
        }

        fn has(&self, file: &str) -> bool {
            self.0.join(file).exists()
        }

        fn go(&self, what: What) -> u8 {
            let app = crate::ship::this_app(self.0.join("player"));
            Forget { what, app, program: self.0.join("instagib-arena"), removes: false }.go()
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn each_word_takes_what_it_says() {
        let place = Place::new("words");
        assert_eq!(place.go(What::Update), 0);
        assert!(place.has("player/updates/seen.json") && place.has("player/session.json"));
        assert_eq!(place.go(What::SignIn), 0);
        assert!(!place.has("player/updates") && !place.has("player/session.json"));
        assert!(place.has("player/settings.json"));
        assert_eq!(place.go(What::All), 0);
        assert!(!place.has("player") && place.has("instagib-arena"));
        assert_eq!(place.go(What::All), 0, "there is nothing any more");
    }

    #[test]
    fn an_open_game_loses_nothing() {
        let place = Place::new("open");
        let open = front(&place.0.join("player"), None).unwrap().unwrap();
        assert_eq!(place.go(What::All), BUSY);
        assert!(place.has("player/settings.json") && place.has("player/updates/seen.json"));
        drop(open);
        assert_eq!(place.go(What::All), 0);
    }

    #[cfg(windows)]
    #[test]
    fn a_file_that_stays_is_said() {
        use std::os::windows::fs::OpenOptionsExt;
        let place = Place::new("held");
        let held = place.0.join("player/session.json");
        let _held = fs::OpenOptions::new().read(true).share_mode(1).open(held).unwrap();
        assert_eq!(place.go(What::All), FILES_STAY);
        assert!(!place.has("player/settings.json"), "everything else is gone");
    }
}
