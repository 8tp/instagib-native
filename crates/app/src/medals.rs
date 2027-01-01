//! What a kill is worth saying something about: `src/game/medals.ts`.

use ig_audio::{Sound, Sting, Word};

/// Kills this many seconds after the last one count together with it.
const TOGETHER: f64 = 3.5;

/// In the order of how much they matter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Medal {
    Airborne,
    Headshot,
    FirstBlood,
    DoubleKill,
    KillingSpree,
    /// Not for a kill: we lead after we were far behind.
    Comeback,
    TripleKill,
    Rampage,
    QuadKill,
    Dominating,
    PentaKill,
    Unstoppable,
    Godlike,
    Overload,
    Meltdown,
    Blackout,
    Extinction,
}

impl Medal {
    pub fn words(self) -> &'static str {
        match self {
            Medal::Airborne => "Jump Shot",
            Medal::Headshot => "Headshot",
            Medal::FirstBlood => "First Blood",
            Medal::DoubleKill => "Double Kill",
            Medal::KillingSpree => "Killing Spree",
            Medal::Comeback => "Comeback",
            Medal::TripleKill => "Triple Kill",
            Medal::Rampage => "Rampage",
            Medal::QuadKill => "Quad Kill",
            Medal::Dominating => "Dominating",
            Medal::PentaKill => "Penta Kill",
            Medal::Unstoppable => "Unstoppable",
            Medal::Godlike => "Godlike",
            Medal::Overload => "Overload",
            Medal::Meltdown => "Meltdown",
            Medal::Blackout => "Blackout",
            Medal::Extinction => "Extinction",
        }
    }

    /// What a caption adds to it.
    pub fn more(self) -> &'static str {
        match self {
            Medal::Airborne => "mid-air",
            Medal::Headshot | Medal::FirstBlood => "",
            Medal::DoubleKill => "×2",
            Medal::TripleKill => "×3",
            Medal::QuadKill => "×4",
            Medal::PentaKill => "×5",
            Medal::Overload => "×6",
            Medal::Meltdown => "×7",
            Medal::Blackout => "×8",
            Medal::Extinction => "×9",
            Medal::KillingSpree => "5 streak",
            Medal::Comeback => "against the odds",
            Medal::Rampage => "10 streak",
            Medal::Dominating => "15 streak",
            Medal::Unstoppable => "20 streak",
            Medal::Godlike => "30 streak",
        }
    }

    /// The picture of its badge.
    pub fn badge(self) -> &'static str {
        match self {
            Medal::Airborne => "badge-air",
            Medal::Headshot => "badge-head",
            Medal::FirstBlood => "badge-first",
            Medal::DoubleKill => "badge-double",
            Medal::KillingSpree => "badge-spree",
            Medal::Comeback => "badge-comeback",
            Medal::TripleKill => "badge-triple",
            Medal::Rampage => "badge-rampage",
            Medal::QuadKill => "badge-quad",
            Medal::Dominating => "badge-dominating",
            Medal::PentaKill => "badge-penta",
            Medal::Unstoppable => "badge-unstoppable",
            Medal::Godlike => "badge-godlike",
            Medal::Overload => "badge-overload",
            Medal::Meltdown => "badge-meltdown",
            Medal::Blackout => "badge-blackout",
            Medal::Extinction => "badge-extinction",
        }
    }

    /// Every match has many of these; they are shown smaller.
    pub fn small(self) -> bool {
        matches!(self, Medal::Airborne | Medal::Headshot)
    }

    /// What the announcer says.
    pub fn said(self) -> Word {
        match self {
            Medal::Airborne => Word::JumpShot,
            Medal::Headshot => Word::Headshot,
            Medal::FirstBlood => Word::FirstBlood,
            Medal::DoubleKill => Word::DoubleKill,
            Medal::KillingSpree => Word::KillingSpree,
            Medal::Comeback => Word::Comeback,
            Medal::TripleKill => Word::TripleKill,
            Medal::Rampage => Word::Rampage,
            Medal::QuadKill => Word::QuadKill,
            Medal::Dominating => Word::Dominating,
            Medal::PentaKill => Word::PentaKill,
            Medal::Unstoppable => Word::Unstoppable,
            Medal::Godlike => Word::Godlike,
            Medal::Overload => Word::Overload,
            Medal::Meltdown => Word::Meltdown,
            Medal::Blackout => Word::Blackout,
            Medal::Extinction => Word::Extinction,
        }
    }

    /// The figure that rings with it at once, one step higher for each kill of a chain. `chain`: how
    /// many it has.
    pub fn sting(self, chain: usize) -> Sound {
        match self {
            Medal::Airborne => Sound::Sting(Sting::JumpShot),
            Medal::Headshot => Sound::Sting(Sting::Headshot),
            Medal::FirstBlood => Sound::Sting(Sting::FirstBlood),
            Medal::KillingSpree => Sound::Streak(1),
            Medal::Comeback => Sound::Sting(Sting::Comeback),
            Medal::Rampage => Sound::Streak(2),
            Medal::Dominating => Sound::Streak(3),
            Medal::Unstoppable => Sound::Streak(4),
            Medal::Godlike => Sound::Streak(5),
            _ => Sound::Multi(chain.min(10) as u8),
        }
    }
}

const QUICK: [Medal; 8] = [
    Medal::DoubleKill,
    Medal::TripleKill,
    Medal::QuadKill,
    Medal::PentaKill,
    Medal::Overload,
    Medal::Meltdown,
    Medal::Blackout,
    Medal::Extinction,
];

/// Our own kills since we last died.
#[derive(Default)]
pub struct Medals {
    last: Option<f64>,
    /// Each soon enough after the one before.
    pub chain: usize,
    pub streak: u32,
    pub best: u32,
}

impl Medals {
    /// What this kill earned, the one that matters most last.
    pub fn killed(&mut self, now: f64, headshot: bool, first: bool, airborne: bool) -> Vec<Medal> {
        self.chain = if self.last.is_some_and(|t| now - t <= TOGETHER) { self.chain + 1 } else { 1 };
        self.last = Some(now);
        self.streak += 1;
        self.best = self.best.max(self.streak);
        let quick = self.chain.checked_sub(2).and_then(|i| QUICK.get(i)).copied();
        let long = match self.streak {
            5 => Some(Medal::KillingSpree),
            10 => Some(Medal::Rampage),
            15 => Some(Medal::Dominating),
            20 => Some(Medal::Unstoppable),
            30 => Some(Medal::Godlike),
            _ => None,
        };
        let special = [
            first.then_some(Medal::FirstBlood),
            headshot.then_some(Medal::Headshot),
            airborne.then_some(Medal::Airborne),
        ];
        let mut all: Vec<Medal> = special.into_iter().chain([quick, long]).flatten().collect();
        all.sort();
        all
    }

    pub fn died(&mut self) {
        (self.streak, self.chain, self.last) = (0, 0, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_greatest_of_them_comes_last() {
        let mut m = Medals::default();
        assert_eq!(m.killed(0.0, false, false, false), []);
        assert_eq!(m.killed(1.0, true, false, true), [Medal::Airborne, Medal::Headshot, Medal::DoubleKill]);
        assert_eq!(m.killed(9.0, true, true, false), [Medal::Headshot, Medal::FirstBlood]);
        assert_eq!(m.killed(20.0, false, false, true), [Medal::Airborne]);
        // The fifth in a row counts for more than the second in three seconds.
        assert_eq!(m.killed(21.0, false, false, false), [Medal::DoubleKill, Medal::KillingSpree]);
        m.died();
        assert_eq!((m.streak, m.best), (0, 5));
        assert_eq!(m.killed(22.0, true, false, false), [Medal::Headshot], "the chain ended with us");
        // Each within three and a half seconds of the one before, however long all of them took.
        for (i, medal) in QUICK.into_iter().enumerate() {
            let t = 25.0 + 3.0 * i as f64;
            let greatest = medal.max(if i == 3 { Medal::KillingSpree } else { medal });
            assert_eq!(m.killed(t, false, false, false).last(), Some(&greatest));
        }
    }
}
