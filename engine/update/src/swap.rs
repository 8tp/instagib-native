//! One version takes the other's place, and gives it back.
//!
//! On Windows and Linux file by file, each new one moved over the old one in a single step and the
//! program last; on a Mac the whole app in a single step. So a player who starts the app at any
//! moment starts one of the two. A program must therefore run whichever of its other files are there.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use crate::home::{self, BUNDLE, Home, PROGRAM};
use crate::journal::{self, Build, Journal, State};
use crate::known::{self, Seal};
use crate::names::SAYS;
use crate::{disk, helper};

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
    let seal = Seal::of(&half)?;
    if !seal.is_on(home.root()) {
        return Err(io::Error::other("the copy is not what is there"));
    }
    disk::put(&half, &old(staging))?;
    journal::keep_room(staging)?;
    known::begin(staging)?;
    disk::sync_folder(staging)?;
    let (state, starts, shown, undos) = Default::default();
    Ok(Journal { from, to, seal, files, added, state, starts, shown, undos, more: serde_json::Map::new() })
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
        let new = new(staging);
        trade(home, &new, &Seal::of(&new)?, true)?;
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

/// Ours too, beside an app on another disk than the player's folder.
pub fn beside(home: &Home) -> PathBuf {
    home.beside(BESIDE)
}

/// Where two apps change places on a Mac: in the player's folder, or beside the app when that is on another disk.
fn barter(home: &Home) -> io::Result<PathBuf> {
    let around = home.root().parent().unwrap_or(home.root());
    let is_one_disk = disk::is_one_disk(home.staging(), around)?;
    Ok(if is_one_disk { new(home.staging()) } else { beside(home).join("app") })
}

/// On a Mac: the app in this folder, which is this one, takes the place of the one that is there, in one step.
/// The other one lies at the barter place from then on. So the old one comes back from there, without room that
/// the disk may not have by then. `to_be_known`: only if that can be written down for both, for by it the one that
/// goes in finds its way back wherever the player puts it.
fn trade(home: &Home, wanted: &Path, seal: &Seal, to_be_known: bool) -> io::Result<()> {
    let (around, beside) = (home.root().parent().unwrap_or(home.root()), beside(home));
    let place = barter(home)?;
    let can_be_there = !place.starts_with(&beside) || disk::is_mine(&beside).unwrap_or(false);
    let found = if can_be_there { Seal::of(&place) } else { Err(ErrorKind::NotFound.into()) };
    if !found.as_ref().is_ok_and(|there| there == seal) {
        if !can_be_there {
            // Where nobody else can reach into it.
            sweep(&beside)?;
            disk::private_new(&beside)?;
        }
        let half = place.with_extension("tmp");
        let bring = || {
            let _ = fs::remove_dir_all(&half);
            let whole = disk::copy_all(wanted, &half).and_then(|()| Ok(Seal::of(&half)? == *seal));
            let done =
                whole.and_then(|whole| if whole { Ok(()) } else { Err(io::Error::other("a copy of it is not whole")) });
            done.inspect_err(|_| drop(fs::remove_dir_all(&half)))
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
    let is_noted = [home.root(), &place].into_iter().try_for_each(|app| known::is_about(home.staging(), app));
    if to_be_known {
        is_noted?;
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

    /// Sees to it that it waits beside the app, or is in its place already. A virus scanner may have taken
    /// it away, and then it is still known here.
    pub fn mend(&self, home: &Home, seal: &Seal) -> io::Result<()> {
        if waits(home, seal).is_some() || seal.is_on(home.root()) {
            return Ok(());
        }
        let app = old(home.staging());
        let waits = app.join(PROGRAM);
        // On a Mac all the rest of the app has to be there.
        if BUNDLE && !app.is_dir() {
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
        disk::put(&again, &waits)?;
        if seal.is_on(&app) { Ok(()) } else { Err(io::Error::other("the version before is not whole any more")) }
    }
}

/// The player's folder is about to go. On Windows a copy of the version before lies in there, and when it is the
/// only good one, it is put back where the other one should be, beside the app.
pub fn keep_beside(home: &Home) -> io::Result<()> {
    let seal = match Journal::find(home.staging()) {
        Ok(Some(journal)) => journal.seal,
        Err(e) if e.kind() != ErrorKind::InvalidData => return Err(e),
        // Nothing is going on, or nobody goes by it.
        _ => return Ok(()),
    };
    let other = helper::place(home);
    if waits(home, &seal).is_some() || !seal.is_of(&other) {
        return Ok(());
    }
    Before(disk::read(&other)?).mend(home, &seal)
}

/// Where the version before waits while the new one is in its place, with nothing missing. On a Mac there are two
/// of it: a copy, and the app itself, which went out for the new one.
pub fn waits(home: &Home, seal: &Seal) -> Option<PathBuf> {
    let itself = BUNDLE.then(|| [Some(new(home.staging())), barter(home).ok()]).into_iter().flatten().flatten();
    std::iter::once(old(home.staging())).chain(itself).find(|app| seal.is_on(app))
}

/// Puts the old version back. It can be called again after it was cut short. `whole`: the new
/// program is in place, and the old one goes there last.
pub fn back(home: &Home, journal: &Journal, whole: bool) -> io::Result<()> {
    let staging = home.staging();
    if BUNDLE {
        // Without the swap there is nothing to take back.
        if whole {
            let waits = waits(home, &journal.seal).ok_or_else(|| io::Error::from(ErrorKind::NotFound))?;
            // On a full disk it comes back without that too.
            trade(home, &waits, &journal.seal, false)?;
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
/// no journal tells. `note` hears of a version that was tried and came to nothing. As long as nobody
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
        // It may be about an app that was moved, and this is another one in its place.
        Ok(_) if known::knows(staging, home.root()).is_err() => return Err(ErrorKind::ResourceBusy.into()),
        Err(e) if e.kind() == ErrorKind::InvalidData => {
            eprintln!("{SAYS}: {e}");
            None
        }
        // One of two other versions, or of this one and the one before it, is done with.
        found => found?.filter(|journal| journal.from == *me),
    };
    let is_there = match &journal {
        Some(journal) => Seal::of(home.root())?.program == journal.seal.program,
        None => is_there()?,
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
        let _ = sweep(&beside(home));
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
    let beside = BUNDLE.then(|| beside(home)).filter(|beside| disk::is_mine(beside).unwrap_or(false));
    [home.own().to_path_buf(), home.staging().to_path_buf()].into_iter().chain(beside).collect()
}
