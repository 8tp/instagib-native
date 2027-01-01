//! What the player has in their folder and a later version may write in a way this one cannot read.
//! It is copied before a new version starts for the first time. Runs that wait to be sent, tapes
//! and looks are left alone in both directions.

use std::fs;
use std::io;
use std::path::PathBuf;

use crate::journal::Journal;
use crate::{App, disk};

/// Copies of so many versions stay.
const MOST: usize = 3;

fn folder(app: &App, version: &str) -> PathBuf {
    app.updates().join("kept").join(version)
}

/// As this version has left them.
pub fn keep(app: &App) -> io::Result<()> {
    disk::clear_way(&app.updates().join("kept"))?;
    let to = folder(app, &app.version.to_string());
    let _ = fs::remove_dir_all(&to);
    disk::private_folder(&to)?;
    for name in app.documents {
        match fs::copy(app.player.join(name), to.join(name)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    let old = fs::read_dir(app.updates().join("kept"))?.flatten().filter(|e| e.path() != to);
    let mut old: Vec<_> = old.filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
    old.sort();
    let over = (old.len() + 1).saturating_sub(MOST);
    old.drain(..over).for_each(|(_, path)| drop(fs::remove_dir_all(path)));
    Ok(())
}

/// On the way back from a version that did not run. A document that this version can still read stays
/// as it is, with all that has been played since; the others go aside, not away.
pub fn put_back(app: &App, journal: &Journal) {
    let (from, aside) = (folder(app, &journal.from.version), folder(app, &journal.to.version));
    for name in app.documents {
        let (kept, now) = (from.join(name), app.player.join(name));
        let Ok(before) = fs::read(&kept) else { continue };
        let is_known = fs::read(&now).is_ok_and(|bytes| form(&bytes).is_some_and(|f| Some(f) == form(&before)));
        if is_known {
            continue;
        }
        let there = aside.join(name);
        let is_aside = disk::private_folder(&aside).and_then(|()| fs::copy(&now, &there)).is_ok() || !now.exists();
        // A full disk takes no copy, and a move all the same.
        if is_aside || disk::put(&now, &there).is_ok() {
            let _ = disk::write_whole(&now, &before).or_else(|_| disk::put(&kept, &now));
        }
    }
}

/// A document whose older readers could not read it any more says so by another `version`, or by
/// being another kind of thing altogether (docs/RELEASES.md).
fn form(bytes: &[u8]) -> Option<(bool, Option<serde_json::Value>)> {
    let document: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    Some((document.is_object(), document.get("version").cloned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::{Build, State};
    use crate::known::Seal;
    use crate::testing::{Folder, app};

    fn journal(from: &str, to: &str) -> Journal {
        let build = |version: &str| Build { version: version.into(), build: "abcdef1".into() };
        Journal {
            from: build(from),
            to: build(to),
            seal: Seal { program: String::new(), whole: String::new() },
            state: State::Failed,
            starts: 1,
            shown: false,
            files: vec![],
            added: vec![],
            undos: 0,
            more: Default::default(),
        }
    }

    #[test]
    fn the_way_back_loses_nothing_that_was_played() {
        let folder = Folder::new("documents");
        let app = app(&folder.0, "0.0.2");
        let write = |name: &str, text: &str| fs::write(app.player.join(name), text).unwrap();
        let read = |name: &str| fs::read_to_string(app.player.join(name)).unwrap();
        write("settings.json", r#"{"a":1}"#);
        write("choices.json", r#"{"version":1,"b":1}"#);
        write("history.json", r#"[1]"#);
        keep(&app).unwrap();
        // The new version has added a score, and writes the choices in its own way.
        write("history.json", r#"[1,2]"#);
        write("choices.json", r#"{"version":2,"c":1}"#);
        write("settings.json", "{");
        write("later.json", "{}");
        put_back(&app, &journal("0.0.2", "0.0.3"));
        assert_eq!(read("history.json"), "[1,2]");
        assert_eq!(read("choices.json"), r#"{"version":1,"b":1}"#);
        assert_eq!(read("settings.json"), r#"{"a":1}"#);
        let aside = |name: &str| fs::read_to_string(app.updates().join("kept/0.0.3").join(name)).unwrap();
        assert_eq!((aside("choices.json").as_str(), aside("settings.json").as_str()), (r#"{"version":2,"c":1}"#, "{"));
    }

    /// On a full disk nothing can be written beside them, which here a folder of that name sees to.
    #[test]
    fn the_way_back_needs_no_room_for_the_settings() {
        let folder = Folder::new("documents-full");
        let app = app(&folder.0, "0.0.2");
        let now = app.player.join("settings.json");
        fs::write(&now, r#"{"version":1}"#).unwrap();
        keep(&app).unwrap();
        fs::write(&now, r#"{"version":2}"#).unwrap();
        fs::create_dir(now.with_extension("half")).unwrap();
        put_back(&app, &journal("0.0.2", "0.0.3"));
        assert_eq!(fs::read_to_string(&now).unwrap(), r#"{"version":1}"#);
    }

    /// A player's own disk: what lies there is not ours to tidy.
    #[cfg(unix)]
    #[test]
    fn what_a_link_leads_to_is_not_tidied() {
        let folder = Folder::new("documents-link");
        let (app, disk) = (app(&folder.0, "0.0.2"), folder.0.join("disk"));
        for name in ["a", "b", "c", "d", "0.0.2"] {
            fs::create_dir_all(disk.join(name)).unwrap();
            fs::write(disk.join(name).join("mine.txt"), "x").unwrap();
        }
        fs::create_dir_all(app.updates()).unwrap();
        std::os::unix::fs::symlink(&disk, app.updates().join("kept")).unwrap();
        fs::write(app.player.join("settings.json"), "{}").unwrap();
        keep(&app).unwrap();
        assert!(fs::read_dir(&disk).unwrap().flatten().all(|e| e.path().join("mine.txt").exists()));
        assert_eq!(fs::read_dir(&disk).unwrap().count(), 5);
        assert!(app.updates().join("kept/0.0.2/settings.json").exists());
    }

    #[test]
    fn a_few_earlier_versions_are_kept() {
        let folder = Folder::new("documents-many");
        for n in 1..6 {
            let app = app(&folder.0, &format!("0.0.{n}"));
            fs::write(app.player.join("settings.json"), "{}").unwrap();
            keep(&app).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        let kept = fs::read_dir(folder.0.join("updates/kept")).unwrap().count();
        assert_eq!(kept, MOST);
        assert!(folder.0.join("updates/kept/0.0.5/settings.json").exists());
    }
}
