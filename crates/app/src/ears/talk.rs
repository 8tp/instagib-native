//! What a match has the announcer say, and the figures that ring with it.

use ig_audio::{Banner, Play, Pool, Result, Say, Sound, Sting, Under, Word, tune_for};

use super::Ears;
use crate::medals::Medal;
use crate::play::Game;

/// A new life gets a word of its own now and then: no sooner than this, and so often.
const SPAWN_AFTER: f64 = 18.0;
const SPAWN_SHARE: u32 = 55;
/// The winner's tune is heard before the announcer says it.
const TUNE_FIRST: f64 = 0.45;
/// The longest chain that has a name.
const NAMED: usize = 9;
const MINUTE: f64 = 60.0;

#[derive(Default)]
pub(super) struct Talk {
    /// What one kill has earned so far, and how many it was of a chain.
    medals: Vec<Medal>,
    chain: usize,
    /// Of our chain, what has rung already.
    rung: usize,
    /// The match has ended, and we have won or not.
    over: Option<bool>,
    /// A line that waits for its time.
    later: Option<(Word, f64)>,
    spawned: Option<f64>,
    /// Since when this match runs for us, and whether it is over.
    since: f64,
    ended: bool,
    /// What was left on its clock. Overtime is negative, and is not said to whoever comes into it.
    left: Option<f64>,
}

impl Talk {
    pub fn enter(&mut self, now: f64) {
        *self = Talk { since: now, spawned: self.spawned, ..Talk::default() };
    }

    /// The match has ended and the next one has not begun.
    pub fn over(&self) -> bool {
        self.ended
    }
}

impl Ears {
    /// Asks the announcer for a line. It decides itself when, and whether at all. With a banner, that
    /// comes out of [`Ears::banner`] when it is to be seen.
    pub fn say(&mut self, word: Word, how: Say) -> bool {
        self.announcer.say(&mut self.speaker, word, how)
    }

    /// The word whose banner comes up now: with its voice, or without if that would take too long.
    /// None: no other. To be asked after every frame until there is none.
    pub fn banner(&mut self) -> Option<Word> {
        self.announcer.banner().map(|shown| shown.word)
    }

    pub(super) fn figure(&mut self, figure: Sound) {
        self.speaker.play(figure, Play { pool: Pool::Hud, ..Play::default() });
    }

    /// Whatever one kill earned belongs together, so it is only heard when all of it is known.
    pub(super) fn earned(&mut self, medal: Medal, chain: usize) {
        self.talk.medals.push(medal);
        self.talk.chain = chain;
    }

    /// `awardMedals` of `game.ts`: every figure at once, and the announcer's line for the greatest. A
    /// chain and a streak in the same kill get one each.
    pub(super) fn award(&mut self) {
        let mut medals = std::mem::take(&mut self.talk.medals);
        medals.sort_by_key(|m| std::cmp::Reverse(*m));
        let chain = self.talk.chain;
        let figures: Vec<Sound> = medals.iter().map(|m| m.sting(chain)).collect();
        let Some(head) = medals.first() else { return };
        let is =
            |s: &&Sound, chain: bool| matches!(s, Sound::Multi(_)) && chain || matches!(s, Sound::Streak(_)) && !chain;
        let (multi, streak) = (figures.iter().find(|s| is(s, true)), figures.iter().find(|s| is(s, false)));
        let has = |what: Sting| figures.contains(&Sound::Sting(what));
        if multi.is_some() {
            self.talk.rung = chain;
        }
        let mut ring: Vec<Sound> = Vec::new();
        if has(Sting::Comeback) {
            ring.push(Sound::Sting(Sting::Comeback));
        } else {
            ring.extend(multi.into_iter().chain(streak));
            if has(Sting::FirstBlood) {
                ring.push(Sound::Sting(Sting::FirstBlood));
            } else if ring.is_empty() {
                // One figure at a time is enough.
                let one = [Sting::JumpShot, Sting::Headshot].into_iter().find(|s| has(*s));
                ring.extend(one.map(Sound::Sting));
            }
        }
        // The other kind, if the greatest is of one of the two.
        let second = match figures[0] {
            Sound::Multi(_) => figures.iter().position(|s| matches!(s, Sound::Streak(_))),
            Sound::Streak(_) => figures.iter().position(|s| matches!(s, Sound::Multi(_))),
            _ => None,
        };
        let words = [(Some(head.said()), Banner::Yes), (second.map(|i| medals[i].said()), Banner::Voiced)];
        ring.into_iter().for_each(|figure| self.figure(figure));
        for (word, banner) in words {
            if let Some(word) = word {
                self.say(word, Say { banner, ..Say::default() });
            }
        }
    }

    pub(super) fn match_point(&mut self) {
        self.figure(Sound::Sting(Sting::MatchPoint));
        self.say(Word::MatchPoint, Say { banner: Banner::Yes, ..Say::default() });
    }

    pub(super) fn ended(&mut self, won: bool) {
        self.talk.over = Some(won);
    }

    pub(super) fn respawned(&mut self) {
        let now = self.now();
        if self.talk.spawned.is_none_or(|t| now - t >= SPAWN_AFTER) && self.speaker.chance(SPAWN_SHARE) {
            self.talk.spawned = Some(now);
            self.say(Word::Spawn, Say::default());
        }
    }

    /// After all that happened in a frame of a match.
    pub(super) fn talk(&mut self, game: &Game) {
        self.award();
        let now = self.now();
        // The chain goes on past the last that has a name, and keeps ringing.
        let chain = game.medals.chain;
        if chain > NAMED && chain > self.talk.rung {
            self.figure(Sound::Multi(10));
        }
        self.talk.rung = chain;
        if let Some(won) = self.talk.over.take() {
            self.verdict(won, game);
        }
        if game.vote.is_some() != self.talk.ended {
            if self.talk.ended {
                self.talk.enter(now);
            }
            self.talk.ended = game.vote.is_some();
            // Nothing blows or drips behind the results.
            self.speaker.calm(self.talk.ended);
            self.place();
        }
        if !self.talk.ended {
            self.time(game.time_left());
        }
    }

    /// Won or lost: a tune of its own if there is one, and a moment later the word. Otherwise both at
    /// once.
    fn verdict(&mut self, won: bool, game: &Game) {
        let (word, figure) = if won { (Word::Victory, Sting::Victory) } else { (Word::Defeat, Sting::Defeat) };
        let result = Result {
            won,
            place: game.rank() as usize,
            people: crate::board::lines(game).len(),
            sides: game.teams(),
            seconds: (self.now() - self.talk.since) as f32,
        };
        let Ears { speaker, music, .. } = self;
        let tune = tune_for(result).is_some_and(|v| music.as_mut().is_some_and(|m| m.tune(speaker, v)));
        if tune {
            self.talk.later = Some((word, self.now() + TUNE_FIRST));
        } else {
            self.figure(Sound::Sting(figure));
            self.say(word, Say::default());
        }
    }

    /// What the clock of an online match has to say: one minute as that passes, overtime as it begins.
    /// Whoever comes later hears neither.
    fn time(&mut self, left: Option<f64>) {
        let before = std::mem::replace(&mut self.talk.left, left);
        let (Some(before), Some(left)) = (before, left) else { return };
        if left < 0.0 && before >= 0.0 {
            self.figure(Sound::Sting(Sting::MatchPoint));
            self.say(Word::Overtime, Say::default());
        } else if before > MINUTE && left > 0.0 && left <= MINUTE {
            self.say(Word::OneMinute, Say::default());
        }
    }

    /// Once a frame on every page.
    pub(super) fn speak(&mut self) {
        let now = self.now();
        if let Some((word, _)) = self.talk.later.take_if(|(_, at)| now >= *at) {
            self.say(word, Say::default());
        }
        if let Some(seconds) = self.announcer.step(&mut self.speaker) {
            self.intro.duck(&mut self.speaker, seconds, now);
            if let Some(music) = &mut self.music {
                music.under(Under::Word, 0.5, Some(seconds));
            }
        }
    }
}
