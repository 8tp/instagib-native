//! Where this copy of the app lies, and whether it can put another one in its own place.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::journal::Journal;
use crate::known;
pub use crate::names::{LICENCES, PROGRAM};
use crate::{disk, helper, hex, names};

/// On a Mac the app is one folder, which changes places as a whole.
pub const BUNDLE: bool = cfg!(target_os = "macos");
/// Says which copy of the app a folder in `copies` is for.
const WHOSE: &str = "whose.txt";
/// Beside it when that copy lies on the same disk as the player's folder: then it is really gone when it
/// is not there. On another one it may only be unplugged, and come back with a journal in it.
const NEAR: &str = "near";
/// The beginning of the name of a folder whose app is somewhere else by now, while another one is in its place.
const ASIDE: &str = "moved-";
/// So long such an app may come back for what its way back needs.
const MOST_AWAY: Duration = Duration::from_secs(60 * 24 * 60 * 60);

/// Where the program that runs lies. Empty when nobody knows.
pub fn this_program() -> PathBuf {
    let program = by_name(std::env::current_exe().unwrap_or_default());
    // A link to the app is not the app. On Windows that would give a path of another kind.
    if cfg!(windows) { program } else { program.canonicalize().unwrap_or(program) }
}

/// Linux writes this behind the name when another version has taken it since the start.
fn by_name(program: PathBuf) -> PathBuf {
    match program.to_str().and_then(|p| p.strip_suffix(" (deleted)")) {
        Some(name) if !program.exists() => name.into(),
        _ => program,
    }
}

/// A folder with the files of a package, or on a Mac the app itself, which is one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Home {
    root: PathBuf,
    staging: PathBuf,
    own: PathBuf,
}

impl Home {
    /// `None`: the program lies somewhere else than in what we handed out, such as in a folder of
    /// a distribution or under another name. Nothing there is ours to replace. `updates`: the
    /// player's own folder for this.
    pub fn of(program: &Path, updates: &Path) -> Option<Home> {
        let depth = PROGRAM.split('/').count();
        let root = program.ancestors().nth(depth)?;
        let fits = program.strip_prefix(root).ok()? == Path::new(PROGRAM);
        let known = if BUNDLE {
            root.extension().is_some_and(|e| e == "app") && root.join("Contents/Info.plist").is_file()
        } else {
            root.join(LICENCES).is_file()
        };
        let own = copies(&std::path::absolute(updates).ok()?).join(number(root));
        // Beside an app on a Mac others may be able to write, and in it nothing may lie: its seal
        // would break.
        let staging = if BUNDLE { own.clone() } else { root.join(names::STAGING) };
        (fits && known).then(|| Home { root: root.into(), staging, own })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn program(&self) -> PathBuf {
        self.root.join(PROGRAM)
    }

    /// Where the new version is made ready and the old one waits.
    pub fn staging(&self) -> &Path {
        &self.staging
    }

    /// In the player's folder and for this copy of the app alone: another one may share that folder.
    pub fn own(&self) -> &Path {
        &self.own
    }

    /// Makes that folder, which says whose it is. On a full disk one that is there is good enough.
    pub fn make_own(&self) -> io::Result<()> {
        disk::private_folder(&self.own)?;
        let (whose, root) = (self.own.join(WHOSE), self.root.to_string_lossy());
        if !std::fs::read(&whose).is_ok_and(|bytes| bytes == root.as_bytes()) {
            disk::write_whole(&whose, root.as_bytes())?;
        }
        let near = self.own.join(NEAR);
        if !disk::is_one_disk(&self.root, &self.own).unwrap_or(false) {
            let _ = std::fs::remove_file(near);
        } else if !near.exists() {
            // Without it the folder stays, which costs some room and nothing else.
            let _ = disk::write_whole(&near, b"");
        }
        Ok(())
    }

    /// Of this app on a Mac, in the folder it lies in: there two apps can change places by their
    /// names alone.
    pub fn beside(&self, end: &str) -> PathBuf {
        let mut name = OsString::from(".");
        name.push(self.root.file_name().unwrap_or_default());
        name.push(end);
        self.root.with_file_name(name)
    }

    /// Tries it, for rights alone do not tell: a disk may be read-only, and macOS runs an app that
    /// was never moved from a place that is none.
    pub fn can_change(&self) -> bool {
        let is_others = self.staging.exists() && !disk::can_be_mine(&self.staging);
        if is_others || self.root.components().any(|c| c.as_os_str() == "AppTranslocation") {
            return false;
        }
        let end = format!(".{}.try", std::process::id());
        let tried = if BUNDLE { self.beside(&end) } else { self.staging.with_extension(&end[1..]) };
        let fine = try_there(&tried).is_ok() && (!BUNDLE || self.keeps_a_journal());
        let _ = std::fs::remove_dir_all(&tried);
        fine
    }

    /// On a Mac it lies on another disk than the app, perhaps.
    fn keeps_a_journal(&self) -> bool {
        let tried = self.own.with_extension(format!("{}.try", std::process::id()));
        let _ = std::fs::create_dir_all(self.own.parent().unwrap_or(&self.own));
        let fine = disk::private_new(&tried).is_ok() && disk::keeps_ours(&tried);
        let _ = std::fs::remove_dir_all(&tried);
        // Unless there is something in it.
        let _ = std::fs::remove_dir(self.own.parent().unwrap_or(&self.own));
        fine
    }
}

fn copies(updates: &Path) -> PathBuf {
    updates.join("copies")
}

/// The same for a path however Windows is asked for it.
fn number(root: &Path) -> String {
    let mut name = root.as_os_str().as_encoded_bytes().to_vec();
    if cfg!(windows) {
        name.make_ascii_lowercase();
    }
    hex::write(&Sha256::digest(name)[..8])
}

/// Whether the copy of the app that this folder is for is where it was no more. `None`: the folder does not say
/// whose it is.
fn is_gone(folder: &Path) -> Option<bool> {
    let root = std::fs::read_to_string(folder.join(WHOSE)).ok()?;
    Some(folder.join(NEAR).is_file() && matches!(Path::new(&root).try_exists(), Ok(false)))
}

/// Whether nobody needs this folder any more. Whatever leaves that open, leaves the folder: it may hold the only
/// way back of an app that was moved, and not removed, since a new version was put in its place. Such an app is
/// waited for as well, and not for ever.
fn is_over(folder: &Path) -> bool {
    let is_aside = folder.file_name().is_some_and(|name| name.as_encoded_bytes().starts_with(ASIDE.as_bytes()));
    match is_gone(folder) {
        Some(gone) => (gone || is_aside) && (Journal::is_over(folder) || Journal::is_older(folder, MOST_AWAY)),
        // Begun, and nothing came of it.
        None => std::fs::remove_dir(folder).is_ok(),
    }
}

fn all_copies(updates: &Path) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(copies(updates)).into_iter().flatten().flatten().map(|entry| entry.path())
}

/// On a Mac all that the way back needs lies under the name of the place where the app was, and is about one app
/// and no other: that one may have been moved since, and another one may have taken its place. Here each finds
/// its own. Elsewhere it lies beside the app.
pub fn follow(home: &Home, updates: &Path) {
    if !BUNDLE {
        return;
    }
    let goes_on = |folder: &Path| !matches!(Journal::find(folder), Ok(None));
    if let Err(e) = find_own(home, updates, goes_on) {
        eprintln!("{}: the way back of an app that was moved: {e}", names::SAYS);
    }
}

fn find_own(home: &Home, updates: &Path, goes_on: impl Fn(&Path) -> bool) -> io::Result<()> {
    if goes_on(&home.own) {
        // Before anything has changed places it goes by the place.
        if known::knows(&home.own, &home.root)? != Some(false) || !helper::frees(&home.own.join("lock"), Duration::ZERO)
        {
            return Ok(());
        }
        let mut name = [0; 8];
        getrandom::fill(&mut name).map_err(io::Error::other)?;
        std::fs::rename(&home.own, copies(updates).join(format!("{ASIDE}{}", hex::write(&name))))?;
    }
    let is_mine = |folder: &PathBuf| {
        *folder != home.own
            && known::knows(folder, &home.root).is_ok_and(|knows| knows == Some(true))
            && goes_on(folder)
    };
    let Some(folder) = all_copies(updates).find(is_mine) else { return Ok(()) };
    // Nothing goes on in it.
    let _ = std::fs::remove_dir_all(&home.own);
    std::fs::rename(&folder, &home.own)?;
    home.make_own()
}

/// Takes away what was kept for copies of the app that are there no more. `ours` stays.
pub fn sweep(updates: &Path, ours: Option<&Path>) {
    if disk::clear_way(&copies(updates)).is_err() {
        return;
    }
    for path in all_copies(updates).filter(|path| Some(&**path) != ours) {
        // None of ours is a file, or a link.
        let _ = disk::clear_way(&path);
        if is_over(&path) {
            let _ = std::fs::remove_dir_all(&path);
        }
    }
    // Only an empty one goes.
    let _ = std::fs::remove_dir(copies(updates));
}

fn try_there(tried: &Path) -> io::Result<()> {
    let (one, two) = (tried.join("one"), tried.join("two"));
    disk::private_new(tried)?;
    if !disk::keeps_ours(tried) {
        return Err(io::Error::other("this disk does not keep whose a file is"));
    }
    std::fs::create_dir(&one)?;
    std::fs::create_dir(&two)?;
    // On a Mac the whole app changes places at once, which not every disk can do.
    if BUNDLE { disk::swap(&one, &two) } else { disk::put(&one, &tried.join("three")) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Folder, install};

    #[test]
    fn it_knows_what_we_handed_out() {
        let (folder, player) = (Folder::new("home"), Folder::new("home-player"));
        let program = install(&folder.0, "Instagib one", b"x");
        let updates = player.0.join("updates");
        let of = |program: &Path| Home::of(program, &updates);
        let home = of(&program).unwrap();
        assert_eq!((home.program(), home.root().parent()), (program.clone(), Some(folder.0.as_path())));
        assert!(home.can_change());
        // Under another name, in a folder of something else, and by itself.
        assert_eq!(of(&program.with_file_name("game")), None);
        let alone = folder.0.join("bin").join(PROGRAM);
        std::fs::create_dir_all(alone.parent().unwrap()).unwrap();
        std::fs::copy(&program, &alone).unwrap();
        assert_eq!(of(&alone), None);
        assert_eq!(of(Path::new(PROGRAM)), None);
        assert_eq!(of(Path::new("")), None);
        // Two apps here, or a program and its licences: nothing of the try is left.
        let there = if BUNDLE { &folder.0 } else { home.root() };
        assert_eq!(std::fs::read_dir(there).unwrap().count(), 2);
    }

    #[test]
    fn a_program_whose_name_was_taken_meanwhile_knows_its_place() {
        let folder = Folder::new("home-taken");
        let (program, marked) = (folder.0.join(PROGRAM), folder.0.join(format!("{PROGRAM} (deleted)")));
        assert_eq!(by_name(marked.clone()), program);
        assert_eq!(by_name(program.clone()), program);
        std::fs::create_dir_all(marked.parent().unwrap()).unwrap();
        std::fs::write(&marked, "x").unwrap();
        assert_eq!(by_name(marked.clone()), marked);
        assert!(this_program().is_file());
    }

    /// The player's folder is one, and two copies of the app may work with it.
    #[test]
    fn each_copy_has_a_folder_of_its_own() {
        let folder = Folder::new("home-copies");
        let updates = folder.0.join("updates");
        let [one, two] = ["one", "two"].map(|name| {
            let home = Home::of(&install(&folder.0, name, b"x"), &updates).unwrap();
            home.make_own().unwrap();
            home
        });
        assert_ne!(one.own(), two.own());
        std::fs::remove_dir_all(one.root()).unwrap();
        std::fs::write(copies(&updates).join("odd"), "x").unwrap();
        sweep(&updates, None);
        assert!(!one.own().exists() && two.own().exists() && !copies(&updates).join("odd").exists());
        std::fs::remove_dir_all(two.root()).unwrap();
        sweep(&updates, Some(two.own()));
        assert!(two.own().exists());
        sweep(&updates, None);
        assert!(!copies(&updates).exists());
        std::fs::write(copies(&updates), "in the way").unwrap();
        sweep(&updates, None);
        two.make_own().unwrap();
        let begun = copies(&updates).join("begun");
        std::fs::create_dir(&begun).unwrap();
        sweep(&updates, Some(two.own()));
        assert!(!begun.exists());
        #[cfg(windows)]
        assert_eq!(number(Path::new(r"C:\Instagib")), number(Path::new(r"c:\instagib")));
    }

    /// The app is on a stick, which is not plugged in while another copy tidies up: the version before, which
    /// waits in the player's folder, is still wanted.
    #[test]
    fn what_was_kept_for_a_disk_that_is_away_stays() {
        let folder = Folder::new("home-stick");
        let updates = folder.0.join("updates");
        let [stick, odd, closed] = ["stick", "odd", "closed"].map(|name| {
            let home = Home::of(&install(&folder.0, name, b"x"), &updates).unwrap();
            home.make_own().unwrap();
            std::fs::write(home.own().join("journal.json"), "x").unwrap();
            assert!(home.own().join(NEAR).exists());
            std::fs::remove_dir_all(home.root()).unwrap();
            home
        });
        // As `make_own` leaves it for another disk.
        std::fs::remove_file(stick.own().join(NEAR)).unwrap();
        // Nobody can say any more whose this was, and nobody can look there.
        std::fs::remove_file(odd.own().join(WHOSE)).unwrap();
        std::fs::write(closed.own().join(WHOSE), "no\0place").unwrap();
        (0..2).for_each(|_| sweep(&updates, None));
        assert!([&stick, &odd, &closed].iter().all(|home| home.own().join("journal.json").exists()));
        // The app is really gone, or was moved: with a journal in it the folder is still wanted.
        std::fs::write(stick.own().join(NEAR), "").unwrap();
        sweep(&updates, None);
        assert!(stick.own().exists());
        std::fs::remove_file(stick.own().join("journal.json")).unwrap();
        sweep(&updates, None);
        assert!(!stick.own().exists() && odd.own().exists());
    }

    /// On another disk of the player's nothing is ours.
    #[cfg(unix)]
    #[test]
    fn what_a_link_leads_to_is_not_swept() {
        let folder = Folder::new("home-link");
        let (updates, disk) = (folder.0.join("updates"), folder.0.join("disk"));
        std::fs::create_dir_all(disk.join("photos")).unwrap();
        std::fs::create_dir_all(&updates).unwrap();
        std::fs::write(disk.join("photos/a.jpg"), "x").unwrap();
        std::fs::write(disk.join("mine.txt"), "x").unwrap();
        std::os::unix::fs::symlink(&disk, copies(&updates)).unwrap();
        sweep(&updates, None);
        assert!(disk.join("photos/a.jpg").exists() && disk.join("mine.txt").exists());
        assert!(std::fs::symlink_metadata(copies(&updates)).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn what_cannot_be_written_to_is_left_alone() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new("home-closed");
        let home = Home::of(&install(&folder.0, "Instagib", b"x"), &folder.0).unwrap();
        let closed = if BUNDLE { folder.0.clone() } else { home.root().to_path_buf() };
        let rights = |mode| std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(mode)).unwrap();
        rights(0o555);
        let can = home.can_change();
        // Nothing is closed to the superuser.
        let is_closed = std::fs::create_dir(closed.join("mine")).is_err();
        rights(0o755);
        assert_eq!(can, !is_closed);
        assert!(home.can_change());
    }

    #[test]
    fn an_app_that_macos_runs_from_nowhere_is_left_alone() {
        let folder = Folder::new("home-nowhere");
        let place = folder.0.join("AppTranslocation");
        assert!(!Home::of(&install(&place, "Instagib", b"x"), &folder.0).unwrap().can_change());
    }
}
