//! Every change of what players get, as a plan that can be read before it is signed.

use std::fmt;

use aim_update::Version;
use aim_update::channel::{self, Channel, SCHEMA, Written};
use aim_update::live::{Live, Trouble};
use aim_update::trust::PublicKey;

use crate::builds::Build;
use crate::commit::Head;
use crate::record::{self, Out, Record};
use crate::{Failure, keys};

pub struct Desk<'a> {
    pub live: &'a Live,
    pub record: &'a Record,
    /// The public half of the key that will sign.
    pub key: PublicKey,
    /// Goes on from the record although the server shows something else, after a person has looked.
    pub mend: bool,
}

/// What will be otherwise afterwards.
pub struct Plan {
    before: Option<Channel>,
    /// What the server shows until then, in one word.
    pub replaces: String,
    pub after: Written,
    /// In the programs it leads to, see `Signed::keys`.
    pub keys: Vec<String>,
    pub builds: Vec<Build>,
}

/// What the server shows.
pub struct Shown {
    pub out: Option<Out>,
    /// Compared again before a finished channel goes up.
    pub word: String,
}

pub fn shown(live: &Live) -> Result<Shown, Failure> {
    match record::out(live) {
        Ok(None) => Ok(Shown { out: None, word: "nothing".into() }),
        Ok(Some(out)) => Ok(Shown { word: out.mark.to_string(), out: Some(out) }),
        // There is something, and no app takes it.
        Err(Trouble::Refused(why)) => Ok(Shown { out: None, word: format!("no channel: {why}") }),
        Err(why) => Err(format!("the channel that is out: {why}")),
    }
}

/// Who gets a release.
#[derive(Clone, Copy, Debug)]
pub struct To {
    /// So many of a hundred players, at first.
    pub share: u8,
    /// Older versions do not fit the server any more: everybody who has one.
    pub needed: bool,
}

impl Desk<'_> {
    pub fn release(&self, head: &Head, builds: Vec<Build>, to: To, date: String) -> Result<Plan, Failure> {
        keys::are_there(self.live.trust())?;
        let shown = self.look()?;
        let version: Version = head.version.parse().map_err(|e| format!("{}: {e}", head.version))?;
        if let Some(last) = self.record.published() {
            let last: Version = last.channel.version.parse().map_err(String::from)?;
            if last >= version {
                return Err(format!("{last} is out already, and {version} is not newer"));
            }
        }
        let after = Written {
            schema: SCHEMA,
            channel: self.live.trust().channel_name().into(),
            serial: self.serial(shown.out.as_ref())?,
            version: head.version.clone(),
            date,
            notes: head.notes.clone(),
            share: to.share,
            paused: false,
            // What did not fit the server before does not fit it now.
            least: match to.needed {
                true => head.version.clone(),
                false => self.record.published().map(|last| last.channel.least.clone()).unwrap_or_default(),
            },
            packages: builds.iter().map(|b| b.package.clone()).collect(),
        };
        self.plan(shown, after, self.live.trust().keys().collect(), builds)
    }

    pub fn share(&self, share: u8) -> Result<Plan, Failure> {
        self.with(|after| after.share = share)
    }

    pub fn pause(&self, paused: bool) -> Result<Plan, Failure> {
        self.with(|after| after.paused = paused)
    }

    /// The last release again, but for one word. It is taken from our record and never from the
    /// server, which may show what a thief has signed. And from the record as one of our keys has signed
    /// it: whoever can write into that file must not get a word of theirs under the next signature.
    fn with(&self, change: impl Fn(&mut Written)) -> Result<Plan, Failure> {
        let shown = self.look()?;
        let last = self.record.published().ok_or("nothing is out yet")?;
        last.is_signed(self.live.trust())?;
        let mut after = last.channel.clone();
        change(&mut after);
        let is_same = (after.share, after.paused) == (last.channel.share, last.channel.paused);
        if is_same && !self.mend && last.mark.key == self.key.id() {
            return Err("it is like that already".into());
        }
        after.serial = self.serial(shown.out.as_ref())?;
        self.plan(shown, after, last.keys.clone(), Vec::new())
    }

    fn look(&self) -> Result<Shown, Failure> {
        let shown = shown(self.live)?;
        if !self.mend {
            if shown.out.is_none() && shown.word != "nothing" {
                return Err(format!("the server shows {}", shown.word));
            }
            self.record.agrees(shown.out.as_ref(), self.live.trust())?;
        }
        Ok(shown)
    }

    /// A plan is only one if every app would take what it leads to.
    fn plan(&self, shown: Shown, after: Written, keys: Vec<String>, builds: Vec<Build>) -> Result<Plan, Failure> {
        // A release may bring players new keys, and it has to be signed with one they know already.
        if let Some(last) = self.record.published().filter(|last| !last.keys.contains(&self.key.to_string())) {
            let known: Vec<_> = last.keys.iter().filter_map(|k| PublicKey::read(k)).map(|k| k.id()).collect();
            return Err(format!(
                "{} is not in {}, which players have, so none of them would take this. They know {}",
                self.key.id(),
                last.channel.version,
                known.join(" and ")
            ));
        }
        channel::check(after.clone(), self.key.id()).map_err(|why| format!("no app would take this channel: {why}"))?;
        Ok(Plan { before: shown.out.map(|o| o.channel), replaces: shown.word, after, keys, builds })
    }

    /// Apps count for each key by itself, and a channel of the spare ends the release key.
    fn serial(&self, out: Option<&Out>) -> Result<u64, Failure> {
        let trust = self.live.trust();
        let mine = self.key.id();
        let last = self.record.published().map(|s| s.mark.key.as_str());
        if [last, out.map(|o| o.channel.key.as_str())].into_iter().flatten().any(|k| trust.rank(k) > trust.rank(&mine))
        {
            return Err("the spare key has signed: apps do not take this one any more".into());
        }
        let shown = out.filter(|o| o.channel.key == mine).map_or(0, |o| o.channel.serial);
        let highest = shown.max(self.record.highest(&mine));
        highest.checked_add(1).ok_or_else(|| "somebody has used up the serials of this key".into())
    }
}

/// The versions that fit the server.
fn fits(least: &str) -> String {
    if least.is_empty() { "all versions".into() } else { format!("{least} and later") }
}

impl fmt::Display for Plan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let was = |of: fn(&Channel) -> String| self.before.as_ref().map_or("nothing".into(), of);
        let mut line = |name: &str, from: String, to: String| {
            if from == to { writeln!(f, "  {name:8} {to}") } else { writeln!(f, "  {name:8} {from} -> {to}") }
        };
        line("version", was(|c| c.version.to_string()), self.after.version.clone())?;
        line("share", was(|c| format!("{}%", c.share)), format!("{}%", self.after.share))?;
        line("paused", was(|c| c.paused.to_string()), self.after.paused.to_string())?;
        line("fits", was(|c| fits(&c.written("").least)), fits(&self.after.least))?;
        line("serial", was(|c| c.serial.to_string()), self.after.serial.to_string())?;
        for p in &self.after.packages {
            writeln!(f, "  {:8} {:.1} MB, SHA-256 {}", "package", p.size as f64 / 1e6, p.sha256)?;
            writeln!(f, "  {:8} {}", "", p.path)?;
        }
        let new = if self.builds.is_empty() { &[][..] } else { &self.after.notes.en };
        new.iter().try_for_each(|line| writeln!(f, "  {:8} {line}", "new"))
    }
}
