//! The recordings that are left as the files they are. A thread of its own reads them, each set when
//! something is about to need it; until then, and where there are none, the sounds of the pack do.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use crate::clip::Clip;
use crate::disk;
use crate::mp3;

struct Ask {
    name: String,
    file: PathBuf,
    /// To go round without a seam.
    round: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Found {
    Coming,
    /// Its place on the shelf.
    Here(u16),
    Missing,
}

#[derive(Default)]
pub(crate) struct Library {
    root: Option<PathBuf>,
    line: Option<(Sender<Ask>, Receiver<(String, Option<Clip>)>)>,
    found: HashMap<String, Found>,
    waiting: usize,
}

fn read(asks: Receiver<Ask>, done: Sender<(String, Option<Clip>)>) {
    for Ask { name, file, round } in asks {
        let clip = disk::read(&file).ok().and_then(|bytes| mp3::clip(&bytes, round));
        if clip.is_none() {
            eprintln!("No recording {}", file.display());
        }
        if done.send((name, clip)).is_err() {
            return;
        }
    }
}

impl Library {
    /// The folder they are in. Without it there are none.
    pub fn open(&mut self, root: PathBuf) {
        self.root = disk::is_folder(&root).then_some(root);
    }

    /// One of the folders in it, if it is there.
    pub fn folder(&self, name: &str) -> Option<PathBuf> {
        self.root.as_ref().map(|r| r.join(name)).filter(|f| disk::is_folder(f))
    }

    pub fn is_there(&self, name: &str) -> bool {
        self.root.as_ref().is_some_and(|r| disk::is_file(&r.join(format!("{name}.mp3"))))
    }

    /// Where a recording is, by its folder and name. The first time it is asked for it is sent for.
    pub fn find(&mut self, name: &str, round: bool) -> Found {
        if let Some(found) = self.found.get(name) {
            return *found;
        }
        let Some(root) = &self.root else { return Found::Missing };
        let (line, _) = self.line.get_or_insert_with(|| {
            let (line, asks) = channel();
            let (done, got) = channel();
            // It ends when we are gone.
            let reads = thread::Builder::new().name("recordings".into()).spawn(move || read(asks, done));
            if let Err(e) = reads {
                eprintln!("The recordings cannot be read: {e}");
            }
            (line, got)
        });
        let ask = Ask { name: name.into(), file: root.join(format!("{name}.mp3")), round };
        let found = if line.send(ask).is_ok() { Found::Coming } else { Found::Missing };
        self.waiting += usize::from(found == Found::Coming);
        self.found.insert(name.into(), found);
        found
    }

    /// One that has arrived since. `wait`: if one is on its way, not before it is here.
    pub fn next(&mut self, wait: bool) -> Option<(String, Clip)> {
        loop {
            let (_, got) = self.line.as_ref()?;
            let (name, clip) = if wait && self.waiting > 0 { got.recv().ok()? } else { got.try_recv().ok()? };
            self.waiting -= 1;
            match clip {
                // Nobody wants it any more.
                _ if !self.found.contains_key(&name) => {}
                Some(clip) => return Some((name, clip)),
                None => _ = self.found.insert(name, Found::Missing),
            }
        }
    }

    pub fn put(&mut self, name: String, place: u16) {
        self.found.insert(name, Found::Here(place));
    }

    /// Forgets those that `gone` says yes to, and gives back their places.
    pub fn drop_those(&mut self, gone: impl Fn(&str) -> bool) -> Vec<u16> {
        let mut places = Vec::new();
        self.found.retain(|name, found| {
            let goes = gone(name) && *found != Found::Missing;
            if let (true, Found::Here(place)) = (goes, *found) {
                places.push(place);
            }
            !goes
        });
        places
    }
}
