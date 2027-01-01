//! The Drive-in: the games hall with its music and machines, others' cases and cars, the doors and
//! lamps of the rooms. Whoever shows these calls this.

use ig_audio::{House, Say, Stand, Under, Won, Word};

use super::Ears;

impl Ears {
    /// Every frame in the Drive-in: where we stand, and the hall, if it is open. None: we left it.
    /// `taken`: the games somebody sits at, so that their wins are ready to be heard. Our own machine
    /// is `page("sit/popcorn", …)` and its moments, as on a page.
    pub fn town<'a>(&mut self, stand: Option<Stand>, taken: impl IntoIterator<Item = &'a str>) {
        let (now, here) = (self.now(), stand.is_some());
        if here && !std::mem::replace(&mut self.in_town, here) {
            self.pages.prepare(&mut self.speaker, &["cars", "case"]);
        }
        self.in_town = here;
        let corner = &mut self.pages.corner;
        corner.stand(&mut self.speaker, stand, taken, now);
        let songs = if here { corner.songs(now) } else { 1.0 };
        if let Some(music) = &mut self.music {
            music.under(Under::Hall, songs, None);
        }
    }

    /// Somebody else won at a machine in the hall: what, which game, and where they sit.
    pub fn won(&mut self, what: Won, game: &str, seat: [f32; 3]) {
        let now = self.now();
        self.pages.corner.won(&mut self.speaker, what, game, seat, now);
    }

    /// Of our own jackpot the announcer has a word, a moment later and softly.
    pub(super) fn jackpot(&mut self) {
        let now = self.now();
        if self.pages.corner.word(now) {
            self.say(Word::Jackpot, Say { volume: 0.4, ..Say::default() });
        }
    }

    /// `playAt`: somebody's case battle or car there, as `case-at.ts` names them. `crateDrop`,
    /// `crateRattle`, `crateShot`, `reelTick` (`detail` 0 fast to 1 nearly still), `reelLand`, `reveal`
    /// (`detail`: its tier) and `battleWon`; `carIn`, `carOff`, `carHonk` (`detail`: which car, in the
    /// order of `MOTORS` there) and `carSold`. Of the battles only the nearest three are heard.
    pub fn lot(&mut self, cue: &str, at: [f32; 3], detail: f32) {
        let now = self.now();
        self.scene.lot(&mut self.speaker, cue, at, detail, now);
    }

    /// A case or a battle of ours is open on a page: the songs step back until it is not.
    pub fn case(&mut self, open: bool) {
        if let Some(music) = &mut self.music {
            music.under(Under::Case, if open { 0.2 } else { 1.0 }, None);
        }
    }

    /// `roomSound.lamps`: a block of the lamps in Backrooms goes out, or strikes again. With reduced
    /// effects half as loud.
    pub fn lamps(&mut self, out: bool, at: [f32; 3], loud: f32) {
        self.scene.house(&mut self.speaker, if out { House::Out } else { House::Strike }, at, loud);
    }

    /// Earned something: on a page or in a match, both the sound and the word.
    pub fn achievement(&mut self) {
        self.page("achievement", 0.0);
        self.say(Word::Achievement, Say::default());
    }
}
