//! One version takes the other's place, and gives it back.
//!
//! On Windows and Linux file by file, each new one moved over the old one in a single step and the
//! program last; on a Mac the whole app in a single step. So a player who starts the app at any
//! moment starts one of the two. A program must therefore run whichever of its other files are there.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use crate::disk;
use crate::home::{self, BUNDLE, Home, PROGRAM};
use crate::journal::{self, Build, Journal, State};
use crate::names::SAYS;

/// Only while an app that lies on another disk than the player's folder changes places.
const BESIDE: &str = "-change";

/// Unpacked and checked.
pub fn new(staging: &Path) -> PathBuf {
    staging.join("new")
}

/// The version before.
pub fn old(staging: &Path) -> PathBuf {
    staging.join("old")
}

/// Everything that can be done while the old version is still in its place: a whole copy of it, and
/// what is to be done.
pub fn prepare(home: &Home, files: Vec<String>, from: Build, to: Build) -> io::Result<Journal> {
    let staging = home.staging();
    let half = staging.join("old.tmp");
    let mut files = if BUNDLE { Vec::new() } else { files };
    files.sort_by_key(|f| f == PROGRAM);
    let mut added = Vec::new();
    if BUNDLE {
        disk::copy_all(home.root(), &half)?;
    } else {
        fs::create_dir(&half)?;
        for name in &files {
            let there = home.root().join(name);
            match fs::metadata(&there) {
                Ok(about) if about.is_file() => keep(&there, &half.join(name))?,
                Ok(_) => return Err(io::Error::other(format!("{name} is no file"))),
                Err(e) if e.kind() == ErrorKind::NotFound => added.push(name.clone()),
                // It may well be there, and on the way back it would go.
                Err(e) => return Err(e),
            }
        }
        disk::sync_folder(&half)?;
    }
    if !is_same(&half.join(PROGRAM), &home.program())? {
        return Err(io::Error::other("the copy is not the program that is there"));
    }
    disk::put(&half, &old(staging))?;
    journal::keep_room(staging)?;
    disk::sync_folder(staging)?;
    let more = serde_json::Map::new();
    Ok(Journal { from, to, state: State::Swapping, starts: 0, shown: false, files, added, undos: 0, more })
}

fn keep(there: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to.parent().unwrap_or(to))?;
    // Two names for one file cost nothing; not every disk knows them.
    if fs::hard_link(there, to).is_err() {
        fs::copy(there, to)?;
        fs::File::options().write(true).open(to)?.sync_all()?;
    }
    Ok(())
}

fn is_same(one: &Path, two: &Path) -> io::Result<bool> {
    Ok(disk::read(one)? == disk::read(two)?)
}

/// Moves the new version in. When it fails, everything is where it was. Once the program has moved
/// it has not failed, whatever comes after: the next start finds out where it stands.
pub fn go(home: &Home, journal: &Journal) -> io::Result<()> {
    let staging = home.staging();
    journal.write(staging)?;
    // Nobody would find the way back by one that is not believed.
    if !Journal::find(staging).is_ok_and(|found| found.as_ref() == Some(journal)) {
        Journal::end(staging)?;
        return Err(io::Error::other("the journal does not come back as it was written"));
    }
    crate::step("journal");
    if let Err(e) = move_in(home, journal) {
        // Whatever cannot be put back now is put back by the next start.
        if back(home, journal, false).is_ok() {
            Journal::end(staging)?;
        }
        return Err(e);
    }
    Ok(())
}

fn move_in(home: &Home, journal: &Journal) -> io::Result<()> {
    let staging = home.staging();
    if BUNDLE {
        trade(home, &new(staging))?;
        crate::step("swapped");
        return Ok(());
    }
    for name in &journal.files {
        let to = home.root().join(name);
        fs::create_dir_all(to.parent().unwrap_or(home.root()))?;
        disk::put(&new(staging).join(name), &to)?;
        disk::open_as_around(&to);
        crate::step(if name == PROGRAM { "program" } else { "file" });
    }
    let _ = disk::sync_folder(home.root());
    Ok(())
}

/// On a Mac: the app in this folder takes the place of the one that is there, in one step. The other one lies
/// at the barter place from then on. So the old one comes back from there, without room that the disk may
/// not have by then.
fn trade(home: &Home, wanted: &Path) -> io::Result<()> {
    let around = home.root().parent().unwrap_or(home.root());
    let beside = home.beside(BESIDE);
    let is_one_disk = disk::is_one_disk(home.staging(), around)?;
    let place = if is_one_disk { new(home.staging()) } else { beside.join("app") };
    let program = disk::read(&wanted.join(PROGRAM))?;
    let can_be_there = is_one_disk || disk::is_mine(&beside).unwrap_or(false);
    let found = if can_be_there { disk::read(&place.join(PROGRAM)) } else { Err(ErrorKind::NotFound.into()) };
    if !found.as_ref().is_ok_and(|there| *there == program) {
        if !can_be_there {
            // Where nobody else can reach into it.
            sweep(&beside)?;
            disk::private_new(&beside)?;
        }
        let half = place.with_extension("tmp");
        let bring = || {
            let _ = fs::remove_dir_all(&half);
            disk::copy_all(wanted, &half).inspect_err(|_| drop(fs::remove_dir_all(&half)))
        };
        // What lies there goes only once the other one is here whole. Without room for both it makes some, unless
        // nobody could read it at this moment: it may be the very one that is wanted, and then the next time will do.
        let is_known = found.map_or_else(|e| e.kind() == ErrorKind::NotFound, |_| true);
        bring().or_else(|e| {
            if !disk::is_full(&e) || !is_known || fs::remove_dir_all(&place).is_err() {
                return Err(e);
            }
            bring()
        })?;
        let _ = fs::remove_dir_all(&place);
        disk::put(&half, &place)?;
        crate::step("copied");
    }
    disk::swap(&place, home.root())?;
    let _ = disk::sync_folder(around);
    Ok(())
}

/// What lies beside the app goes. Somebody else's stays, and is in the way.
fn sweep(beside: &Path) -> io::Result<()> {
    if disk::is_mine(beside).unwrap_or(false) { fs::remove_dir_all(beside) } else { Ok(()) }
}

/// The program of the version before, which is the one that runs now and brings itself back.
pub struct Before(Vec<u8>);

impl Before {
    /// As soon as it has started: once the new version is in, its name is the name of that one.
    pub fn this() -> io::Result<Before> {
        // Linux has the file itself under this name, whatever became of its own.
        let place = if cfg!(target_os = "linux") { "/proc/self/exe".into() } else { home::this_program() };
        disk::read(&place).map(Before)
    }

    pub fn is_at(&self, place: &Path) -> bool {
        disk::read(place).is_ok_and(|bytes| bytes == self.0)
    }

    /// Whether on a Mac the app that went out for the new one still lies where the two were exchanged, and its
    /// copy is gone.
    fn is_bartered(&self, home: &Home) -> bool {
        let copy = old(home.staging()).join(PROGRAM);
        BUNDLE && matches!(copy.try_exists(), Ok(false)) && self.is_at(&new(home.staging()).join(PROGRAM))
    }

    /// Sees to it that it waits beside the app, or is in its place already. A virus scanner may have taken
    /// it away, and then it is still known here.
    pub fn mend(&self, home: &Home) -> io::Result<()> {
        let waits = old(home.staging()).join(PROGRAM);
        if self.is_at(&waits) || self.is_at(&home.program()) || self.is_bartered(home) {
            return Ok(());
        }
        // All the rest of the app is in there, and not in the program.
        if BUNDLE && !old(home.staging()).join("Contents/Info.plist").is_file() {
            return Err(io::Error::other("the version before is not there any more"));
        }
        fs::create_dir_all(waits.parent().unwrap_or(&waits))?;
        let again = waits.with_extension("again");
        disk::write_whole(&again, &self.0)?;
        // Before it has the name, for by that it counts as done.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&again, fs::Permissions::from_mode(0o755))?;
        }
        disk::put(&again, &waits)
    }
}

/// Where the version before waits while the new one is in its place. On a Mac there are two of it on one disk: a
/// copy, and the app itself, which went out for the new one.
pub fn waits(home: &Home) -> PathBuf {
    let (copy, itself) = (old(home.staging()), new(home.staging()));
    let has = |app: &Path| app.join(PROGRAM).exists();
    if BUNDLE && !has(&copy) && has(&itself) { itself } else { copy }
}

/// Puts the old version back. It can be called again after it was cut short. `whole`: the new
/// program is in place, and the old one goes there last.
pub fn back(home: &Home, journal: &Journal, whole: bool) -> io::Result<()> {
    let staging = home.staging();
    if BUNDLE {
        // Without the swap there is nothing to take back.
        if whole {
            trade(home, &waits(home))?;
            crate::step("swapped back");
        }
        return Ok(());
    }
    for name in &journal.files {
        let to = home.root().join(name);
        if journal.added.contains(name) {
            let _ = fs::remove_file(to);
        } else if whole || name != PROGRAM {
            match disk::put(&old(staging).join(name), &to) {
                // It is back already.
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                done => done?,
            }
        }
        crate::step(if name == PROGRAM { "program back" } else { "file back" });
    }
    disk::sync_folder(home.root())
}

/// Ends whatever somebody has left behind here, for a version that is known to run and has the app to itself.
/// That it runs does not say that it is the one that lies there: it may have been started in the very moment in
/// which another one took its place, and then that one still needs its way back. `is_there` finds that out where
/// the files alone do not tell. `note` hears of a version that was tried and came to nothing. As long as nobody
/// can say, all stays as it is, and that is an error.
pub fn settle(
    home: &Home,
    me: &Build,
    is_there: impl FnOnce() -> io::Result<bool>,
    mut note: impl FnMut(&Journal) -> io::Result<()>,
) -> io::Result<()> {
    let staging = home.staging();
    let journal = match Journal::find(staging) {
        Ok(None) => {
            clear(home);
            return Ok(());
        }
        Err(e) if e.kind() == ErrorKind::InvalidData => {
            eprintln!("{SAYS}: {e}");
            None
        }
        // One of two other versions, or of this one and the one before it, is done with.
        found => found?.filter(|journal| journal.from == *me),
    };
    // Its copy waits here until it is back in its place.
    let is_back = match &journal {
        Some(_) => is_same(&old(staging).join(PROGRAM), &home.program()),
        None => Err(ErrorKind::NotFound.into()),
    };
    let is_there = match is_back {
        Err(e) if e.kind() == ErrorKind::NotFound => is_there()?,
        done => done?,
    };
    if !is_there {
        return Err(ErrorKind::ResourceBusy.into());
    }
    if let Some(journal) = &journal {
        back(home, journal, false)?;
    }
    let tried = journal.filter(|journal| journal.state == State::Failed || journal.starts > 0);
    let noted = tried.as_ref().map_or(Ok(()), &mut note);
    Journal::end(staging)?;
    clear(home);
    // A disk that was full has room for it now.
    noted.or_else(|_| tried.as_ref().map_or(Ok(()), note))
}

/// What is left of a change of versions that is over. As long as there is a journal, or nobody can say,
/// everything stays. What cannot go now goes after the next start.
pub fn clear(home: &Home) {
    if !Journal::is_over(home.staging()) {
        return;
    }
    let _ = fs::remove_dir_all(home.staging());
    if BUNDLE {
        let _ = sweep(&home.beside(BESIDE));
    }
    if cfg!(windows) {
        // The helper, unless it is the one that clears up here. Whatever else has its name would be in the
        // way of the next one.
        let _ = disk::clear_way(home.own());
        let helper = fs::remove_file(home.own().join(PROGRAM));
        if helper.map_or_else(|e| e.kind() == ErrorKind::NotFound, |()| true) {
            let _ = fs::remove_dir_all(home.own());
        }
    }
}

/// All of it, whatever is in there: the app itself goes.
pub fn places(home: &Home) -> Vec<PathBuf> {
    let beside = BUNDLE.then(|| home.beside(BESIDE)).filter(|beside| disk::is_mine(beside).unwrap_or(false));
    [home.own().to_path_buf(), home.staging().to_path_buf()].into_iter().chain(beside).collect()
}
