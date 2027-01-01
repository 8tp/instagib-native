//! Puts what was signed where players find it, in an order that leaves nobody with half of it. The
//! channel comes last, and until then nothing has changed. No key is needed or asked for here.

use std::time::Duration;

use aim_update::channel::WrittenPackage;
use aim_update::live::{Live, Trouble};
use aim_update::{Package, hex};

use crate::builds::is_installer;
use crate::desk::{Shown, shown};
use crate::outside::{Keep, Outside};
use crate::parcel::Parcel;
use crate::record::{Record, name};
use crate::{Failure, Scratch};

/// The new channel can take a moment to be seen everywhere.
const LOOKS: u32 = 5;

pub struct Publisher<'a> {
    pub live: &'a Live,
    pub outside: &'a dyn Outside,
    /// Between two looks.
    pub nap: Duration,
}

/// Whether what the server shows is what we published last.
#[derive(Debug, PartialEq, Eq)]
pub enum Found {
    Same(String),
    Differs(String),
    NoAnswer(String),
}

impl Publisher<'_> {
    /// `told` hears of each step once it is done.
    pub fn publish(&self, parcel: &Parcel, record: &mut Record, told: &mut dyn FnMut(&str)) -> Result<(), Failure> {
        if record.find(&parcel.signed.mark).is_none() {
            return Err("the record does not know this channel: was it signed in another checkout?".into());
        }
        if !self.is_up(parcel)? {
            self.may_go_up(parcel, record)?;
            self.others_are_out(parcel, record)?;
            let scratch = Scratch::new("down")?;
            for package in &parcel.packages {
                self.bring(parcel, package, &scratch)?;
                told(&package.path);
            }
            // The packages took a while.
            self.may_go_up(parcel, record)?;
            self.put_channel(parcel)?;
        }
        told("channel.json");
        record.set_published(&parcel.signed)
    }

    fn is_up(&self, parcel: &Parcel) -> Result<bool, Failure> {
        Ok(shown(self.live)?.word == parcel.signed.mark.to_string())
    }

    /// It replaces what it was made to replace. The one that was published last may come back too,
    /// when somebody has put another one in its place.
    fn may_go_up(&self, parcel: &Parcel, record: &Record) -> Result<(), Failure> {
        let Shown { out, word } = shown(self.live)?;
        let is_last = record.published().is_some_and(|s| s.mark == parcel.signed.mark);
        if word != parcel.replaces && !is_last {
            return Err("somebody else has changed the channel meanwhile; nothing of it is touched. Sign again".into());
        }
        let trust = self.live.trust();
        let place = |key: &str, serial: u64| (trust.rank(key), serial);
        let ours = place(&parcel.channel.key, parcel.channel.serial);
        match out {
            Some(o) if place(&o.channel.key, o.channel.serial) >= ours => {
                let shown = name(&o.channel.key, &o.channel.written(""), trust);
                Err(format!("the server shows {shown}, and apps that saw it refuse this one. Sign again with --mend"))
            }
            _ => Ok(()),
        }
    }

    /// A share or a pause brings no packages: they went up with the release it is about. Nothing else may go
    /// without them, or players are led to what is not there. A pause leads nobody anywhere, and is in a hurry: it
    /// goes up also when a file is gone, or when the server takes its time.
    fn others_are_out(&self, parcel: &Parcel, record: &Record) -> Result<(), Failure> {
        let others = parcel.channel.packages().iter().filter(|package| !parcel.packages.contains(package));
        for package in others {
            let path = &package.path;
            let is_same = |p: &WrittenPackage| p.path == *path && p.sha256 == hex::write(&package.sha256);
            if !record.published().is_some_and(|last| last.channel.packages.iter().any(is_same)) {
                return Err(format!("{path} was never published, and it is not beside this channel. Sign again"));
            }
            if !parcel.channel.paused && !self.live.has(path).map_err(|why| format!("{path}: {why}"))? {
                return Err(format!("{path} is gone from the server"));
            }
        }
        Ok(())
    }

    /// Up, and down again over the address the players have.
    fn bring(&self, parcel: &Parcel, package: &Package, scratch: &Scratch) -> Result<(), Failure> {
        let path = &package.path;
        let is_there = self.live.has(path).map_err(|why| format!("{path}: {why}"))?;
        if !is_there {
            self.outside.put(&parcel.file(path), path, Keep::ForEver)?;
        }
        self.live.fetch(package, &scratch.0).map(drop).map_err(|why| match why {
            // Caches keep the old one for a year, so its name is spent.
            Trouble::Spoiled | Trouble::Refused(_) if is_there => {
                format!("{path}: another file has this name already. It needs a new commit.")
            }
            why => format!("{path}: {why}"),
        })
    }

    fn put_channel(&self, parcel: &Parcel) -> Result<(), Failure> {
        self.outside.put(&parcel.channel_file(), "channel.json", Keep::Not)?;
        for look in 0..LOOKS {
            if look > 0 {
                std::thread::sleep(self.nap);
            }
            if self.is_up(parcel).unwrap_or(false) {
                return Ok(());
            }
        }
        Err("channel.json is up, but the public address does not show it. In a few minutes: aim-release publish".into())
    }
}

/// For a timer: somebody who changed the channel is seen by us before players tell.
pub fn check(live: &Live, record: &Record) -> Found {
    let shown = match shown(live) {
        Ok(shown) => shown,
        Err(why) => return Found::NoAnswer(why),
    };
    if shown.out.is_none() && shown.word != "nothing" {
        return Found::Differs(format!("the server shows {}", shown.word));
    }
    if let Err(why) = record.agrees(shown.out.as_ref(), live.trust()) {
        return Found::Differs(why);
    }
    let Some(out) = shown.out else { return Found::Same("nothing is out yet, here and there".into()) };
    for package in out.channel.packages() {
        match live.has(&package.path) {
            Ok(true) => {}
            Ok(false) => return Found::Differs(format!("{} is gone from the server", package.path)),
            Err(why) => return Found::NoAnswer(format!("{}: {why}", package.path)),
        }
    }
    // An app looks at its package itself. An installer is run by whoever downloads it.
    let installers = || out.channel.packages().iter().filter(|p| is_installer(&p.system));
    if let Some(found) = installers().find_map(|installer| other_than_signed(live, installer)) {
        return found;
    }
    Found::Same(format!("the server shows {}", name(&out.channel.key, &out.channel.written(""), live.trust())))
}

fn other_than_signed(live: &Live, package: &Package) -> Option<Found> {
    let scratch = match Scratch::new("check") {
        Ok(scratch) => scratch,
        Err(why) => return Some(Found::NoAnswer(why)),
    };
    match live.fetch(package, &scratch.0).err()? {
        Trouble::Spoiled | Trouble::Refused(_) => {
            Some(Found::Differs(format!("{} is not the file we signed", package.path)))
        }
        why => Some(Found::NoAnswer(format!("{}: {why}", package.path))),
    }
}

/// What is out, and whether all of it is there.
pub fn status(live: &Live) -> Result<String, Failure> {
    let shown = shown(live)?;
    let Some(out) = shown.out else { return Ok(format!("the server shows {}", shown.word)) };
    let channel = out.channel;
    let mut all = format!("{}, of {}\n", name(&channel.key, &channel.written(""), live.trust()), channel.date);
    for package in channel.packages() {
        let there = match live.has(&package.path) {
            Ok(true) => "there".into(),
            Ok(false) => "MISSING".into(),
            Err(why) => why.to_string(),
        };
        all += &format!("{} {:.1} MB, {there}\n", package.path, package.size as f64 / 1e6);
    }
    Ok(all)
}
