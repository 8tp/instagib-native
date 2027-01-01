//! `--forget`: what the setup program asks for before the game is removed. The remover itself is never
//! updated and knows of no file, so everything that has to go is known here.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use aim_update::App;
use aim_update::removal::{Part, Removal, finish, is_link, wipe, wipe_file};

use super::front::{front, is_open};
use crate::{discord, schemes};

/// A copy of the game is open, or a new version is moving in: ask again later.
/// `tools/windows-setup/setup.nsi` has a text for each of these.
const BUSY: u8 = 3;
/// Something could not be removed, and standard error says what.
const FILES_STAY: u8 = 5;

/// What the remover calls the program once it has taken it out of its place, in `setup.nsi` too.
const GONE: &str = "Instagib Arena.removed.exe";

/// What the player is to the server, `window.rs` has it beside the settings. The second one is there while
/// the first is written, and after a game that ended just then.
const SIGN_IN: [&str; 2] = ["session.json", "session.new"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum What {
    SignIn,
    /// The player's folder too.
    All,
    /// What the updater keeps beside a game that is not in its place any more.
    Copy,
}

/// `--forget sign-in|all [--removing]`, and the last: this copy of the game goes as well. On Windows the remover
/// has taken the program out of its place before that, so that nobody starts it meanwhile, and calls it by
/// another name. A player who stops now gets the game back, and for them the version before is kept as well. Only
/// `--forget copy`, after which nobody gets anything back, takes that too.
pub fn called(what: &str, rest: &[&str]) -> ExitCode {
    let what = match what {
        "sign-in" => What::SignIn,
        "all" => What::All,
        "copy" => What::Copy,
        _ => {
            eprintln!("--forget wants sign-in, all or copy");
            return ExitCode::FAILURE;
        }
    };
    let Some(folder) = crate::settings::file().and_then(|file| Some(file.parent()?.to_path_buf())) else {
        eprintln!("there is no home folder");
        return ExitCode::FAILURE;
    };
    let app = super::this_app(folder);
    let program = its_place(aim_update::this_program());
    ExitCode::from(Forget { what, app, program, removes: rest == ["--removing"] }.go())
}

/// Where it belongs: links and the updater know it by that.
fn its_place(program: PathBuf) -> PathBuf {
    if !program.ends_with(GONE) {
        return program;
    }
    program.with_file_name(Path::new(aim_update::names::PROGRAM).file_name().unwrap_or_default())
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
        if self.what == What::Copy {
            return self.forget_copy();
        }
        let folder = self.app.player.clone();
        // A player who keeps the folder somewhere else, and there may be more than ours.
        let elsewhere = is_link(&folder).then(|| std::fs::read_link(&folder).unwrap_or_default());
        if elsewhere.is_some() && is_open(&folder) {
            return BUSY;
        }
        // An open copy would write its own again.
        let is_ours = elsewhere.is_none() && folder.is_dir();
        let front = match is_ours.then(|| front(&folder, None)) {
            None => None,
            Some(Ok(Some(front))) => Some(front),
            Some(Ok(None)) => return BUSY,
            Some(Err(e)) => {
                eprintln!("instagib: {e}");
                None
            }
        };
        let parts: Vec<Part> = [(self.removes, Part::Copy), (self.what == What::All, Part::Player)]
            .into_iter()
            .filter_map(|(goes, part)| goes.then_some(part))
            .collect();
        let mut done = true;
        if !parts.is_empty() {
            let Some(removal) = Removal::begin(&self.app, &self.program) else { return BUSY };
            if self.removes && self.what == What::All && !is_done(removal.keep_way_back()) {
                return FILES_STAY;
            }
            done = is_done(removal.clear(&parts));
        }
        match self.what {
            // Two files and nothing else, also where the player's folder is a link: they are ours there too.
            What::Copy => {}
            What::SignIn => SIGN_IN.iter().for_each(|name| done &= is_done(wipe_file(&folder.join(name)))),
            What::All if let Some(there) = elsewhere => {
                // The link alone. Whoever made it knows what else is in there.
                let _ = is_done(wipe(&folder));
                eprintln!("instagib: {} was a link, and all in {} stays", folder.display(), there.display());
                done = false;
            }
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
        if self.removes {
            done = done && is_done(finish(&self.app, Path::new(&self.program)));
        }
        if done { 0 } else { FILES_STAY }
    }

    fn forget_copy(&self) -> u8 {
        if self.program.exists() {
            eprintln!("instagib: {} is still there, and may need its way back", self.program.display());
            return FILES_STAY;
        }
        let Some(removal) = Removal::begin(&self.app, &self.program) else { return BUSY };
        if is_done(removal.clear(&[Part::Way])) { 0 } else { FILES_STAY }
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
            self.go_and(what, false)
        }

        fn go_and(&self, what: What, removes: bool) -> u8 {
            let app = crate::ship::this_app(self.0.join("player"));
            Forget { what, app, program: self.0.join("instagib-arena"), removes }.go()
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
        fs::write(place.0.join("player/updates/ab.package"), "x").unwrap();
        assert_eq!(place.go(What::SignIn), 0);
        assert!(place.has("player/updates/ab.package") && !place.has("player/session.json"));
        // Another copy of the game may still be there, and what is known of the server stays known.
        fs::write(place.0.join("player/session.json"), "x").unwrap();
        assert_eq!(place.go_and(What::SignIn, true), 0);
        assert!(!place.has("player/updates/ab.package") && !place.has("player/session.json"));
        assert!(place.has("player/settings.json") && place.has("player/updates/seen.json"));
        assert_eq!(place.go(What::All), 0);
        assert!(!place.has("player") && place.has("instagib-arena"));
        assert_eq!(place.go(What::All), 0, "there is nothing any more");
    }

    /// A game that ended while it wrote the cookie.
    #[test]
    fn a_half_written_sign_in_goes_too() {
        let place = Place::new("half");
        fs::write(place.0.join("player/session.new"), "x").unwrap();
        assert_eq!(place.go(What::SignIn), 0);
        assert!(!place.has("player/session.new") && !place.has("player/session.json"));
    }

    /// A folder of that name is none of ours, whatever is in it.
    #[test]
    fn a_folder_with_the_name_of_the_sign_in_stays() {
        let place = Place::new("odd");
        fs::create_dir(place.0.join("player/session.new")).unwrap();
        fs::write(place.0.join("player/session.new/mine.txt"), "x").unwrap();
        assert_eq!(place.go(What::SignIn), FILES_STAY);
        assert!(place.has("player/session.new/mine.txt") && !place.has("player/session.json"));
    }

    /// The player's folder itself is a link, to a disk with more on it than ours.
    #[test]
    fn what_the_players_folder_leads_to_stays() {
        let place = Place::new("link");
        let (folder, disk) = (place.0.join("player"), place.0.join("disk"));
        fs::rename(&folder, &disk).unwrap();
        fs::write(disk.join("photo.jpg"), "x").unwrap();
        fs::write(disk.join("running"), "").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&disk, &folder).unwrap();
        #[cfg(windows)]
        {
            let [at, to] = [&folder, &disk].map(|path| path.components().collect::<PathBuf>());
            let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(at).arg(to).status().unwrap();
            if !made.success() {
                // Wine knows none. On Windows every account may make one.
                assert!(std::env::var_os("WINEPREFIX").is_some());
                return;
            }
        }
        // Somebody plays with it.
        let open = fs::File::open(disk.join("running")).unwrap();
        open.lock().unwrap();
        assert_eq!((place.go(What::All), place.go(What::SignIn)), (BUSY, BUSY));
        drop(open);
        assert_eq!(place.go(What::SignIn), 0);
        assert!(!place.has("disk/session.json") && place.has("disk/updates/seen.json"));
        assert_eq!(place.go(What::All), FILES_STAY);
        assert!(fs::symlink_metadata(&folder).is_err(), "the link is gone");
        let mut left: Vec<_> = fs::read_dir(&disk).unwrap().map(|e| e.unwrap().file_name()).collect();
        left.sort();
        assert_eq!(left, ["photo.jpg", "running", "settings.json", "updates"]);
        assert!(place.has("disk/updates/seen.json"));
        assert_eq!(place.go(What::All), 0, "and after that there is nothing any more");
    }

    /// The remover stops in the middle, or the program does not go: whoever keeps the game keeps its way back.
    #[cfg(not(target_os = "macos"))]
    #[test]
    fn the_way_back_goes_after_the_program() {
        let place = Place::new("way");
        let name = aim_update::names::PROGRAM;
        for file in [name, aim_update::names::LICENCES, ".instagib-update/old/it"] {
            fs::create_dir_all(place.0.join(file).parent().unwrap()).unwrap();
            fs::write(place.0.join(file), "x").unwrap();
        }
        let go = |what, removes| {
            let app = crate::ship::this_app(place.0.join("player"));
            Forget { what, app, program: place.0.join(name), removes }.go()
        };
        assert_eq!(go(What::Copy, false), FILES_STAY);
        assert!(place.has(".instagib-update/old/it"));
        if cfg!(windows) {
            assert_eq!(go(What::All, true), 0);
            assert!(place.has(".instagib-update/old/it") && !place.has("player"));
        }
        fs::remove_file(place.0.join(name)).unwrap();
        assert_eq!((go(What::Copy, false), go(What::Copy, false)), (0, 0));
        assert!(!place.has(".instagib-update") && !place.has("player/updates/copies"));
    }

    #[test]
    fn out_of_its_place_it_still_knows_it() {
        let folder = Path::new("Instagib Arena");
        let name = Path::new(aim_update::names::PROGRAM).file_name().unwrap();
        assert_eq!(its_place(folder.join(GONE)), folder.join(name));
        assert_eq!(its_place(folder.join("another.exe")), folder.join("another.exe"));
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
