//! What the announcer can say, and how much each matters: `src/game/announcer/clips.ts`, as the
//! exporter wrote it down.

use std::collections::HashMap;

use serde::Deserialize;

macro_rules! words {
    ($($word:ident $name:literal)*) => {
        /// What the announcer says. Not every voice has all of them.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Word {
            $($word),*
        }

        impl Word {
            pub const ALL: &[Word] = &[$(Word::$word),*];

            /// What its files are called.
            pub fn name(self) -> &'static str {
                match self {
                    $(Word::$word => $name),*
                }
            }

            pub fn named(name: &str) -> Option<Word> {
                Word::ALL.iter().copied().find(|w| w.name() == name)
            }
        }
    };
}

words! {
    DoubleKill "double-kill"
    TripleKill "triple-kill"
    QuadKill "quad-kill"
    PentaKill "penta-kill"
    Overload "overload"
    Meltdown "meltdown"
    Blackout "blackout"
    Extinction "extinction"
    KillingSpree "killing-spree"
    Rampage "rampage"
    Dominating "dominating"
    Unstoppable "unstoppable"
    Godlike "godlike"
    FirstBlood "first-blood"
    Headshot "headshot"
    JumpShot "jump-shot"
    Comeback "comeback"
    Spawn "spawn"
    MatchPoint "match-point"
    OneMinute "one-minute"
    Overtime "overtime"
    Victory "victory"
    Defeat "defeat"
    PlayOfTheGame "play-of-the-game"
    HillCaptured "hill-captured"
    HillLost "hill-lost"
    HillMoved "hill-moved"
    WaterRising "water-rising"
    WeeklyChallenge "weekly-challenge"
    Achievement "achievement"
    Jackpot "jackpot"
}

/// Lines of one group take each other's place while they wait; the newest wins.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Group {
    Multi,
    Streak,
    Flair,
    Match,
    Result,
    Objective,
    #[default]
    Meta,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Rule {
    pub group: Group,
    /// Who speaks first when several wait.
    pub rank: u16,
    /// It always gets through.
    pub must: bool,
    /// Old news after so many seconds.
    pub late: Option<f64>,
}

/// A voice that can be chosen: for each word its takes, and of each how long it is and where in it a
/// word ends.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Pack {
    pub id: String,
    pub name: String,
    pub lines: HashMap<String, Vec<Vec<f32>>>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Script {
    rules: HashMap<String, Rule>,
    late: f64,
    must_late: f64,
    /// What a match needs, the most urgent first.
    pub core: Vec<String>,
    pub packs: Vec<Pack>,
    /// The one everybody has at first.
    pub first: String,
    /// Voices there are no more, and who speaks for them.
    pub retired: HashMap<String, String>,
}

impl Script {
    pub fn rule(&self, word: Word) -> Rule {
        let mut rule = self.rules.get(word.name()).copied().unwrap_or_default();
        rule.late = Some(if rule.must { self.must_late } else { rule.late.unwrap_or(self.late) });
        rule
    }

    /// Any name that was written down once: a voice there is.
    pub fn pack(&self, id: &str) -> Option<&Pack> {
        let named = |id: &str| self.packs.iter().find(|p| p.id == id);
        named(id).or_else(|| named(self.retired.get(id)?)).or_else(|| named(&self.first))
    }
}
