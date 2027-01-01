//! `src/game/bot-looks.ts` and `bot-name.ts`: who the bots are. Eight names, each with one look, the
//! same alone and in public rooms: what everybody has from the first visit, so that a bot is as easy to
//! see as a bare robot and rare things stay rare.

use crate::tables::BOTS;

/// Bots of the server are called "BOT Vex" on the wire. No person's name can look like that, for
/// theirs have no spaces.
pub const PREFIX: &str = "BOT ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub name: &'static str,
    /// What it wears: the slot and the item's id, as in a loadout on the wire.
    pub wears: &'static [(&'static str, &'static str)],
}

impl Look {
    fn body(&self) -> &str {
        self.wears.iter().find(|w| w.0 == "body").map_or("", |w| w.1)
    }
}

/// "BOT Vex" is "Vex". None for a person.
pub fn short_name(name: &str) -> Option<&str> {
    name.strip_prefix(PREFIX)
}

/// By the short name or the whole one. Nothing for a name that is not on the list: a bare Classic.
pub fn looks_of(name: &str) -> &'static [(&'static str, &'static str)] {
    let short = short_name(name).unwrap_or(name);
    BOTS.iter().find(|b| b.name == short).map_or(&[], |b| b.wears)
}

/// The next bot where these names are taken: any free one whose robot the bots there wear least, so
/// that three bots are three robots. None when all of them are in; `chance` is asked all the same.
pub fn next_bot(taken: &[&str], chance: &mut dyn FnMut() -> f64) -> Option<&'static Look> {
    let here = |b: &Look| taken.iter().any(|t| *t == b.name || short_name(t) == Some(b.name));
    let worn = |b: &Look| BOTS.iter().filter(|o| here(o) && o.body() == b.body()).count();
    let least = BOTS.iter().filter(|b| !here(b)).map(worn).min();
    let from: Vec<&Look> = BOTS.iter().filter(|b| !here(b) && Some(worn(b)) == least).collect();
    from.get((chance() * from.len() as f64) as usize).copied()
}
