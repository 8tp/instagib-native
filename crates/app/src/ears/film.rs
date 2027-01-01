//! What is heard of the camera after our death, of replays and intros, and where the settings and the
//! shop let one hear a little of it. Who shows these calls this; the names are the web game's.

use ig_audio::{Mode, Play, Pool, Say, Sound, Under, Word};

use super::{Ears, GIB, HitSound, LITTLE, RAIL, SOME};
use crate::steps::Move;

impl Ears {
    // ── After our death ──────────────────────────────────────────────────────

    /// The range hit us, but not for good. A third of a death.
    pub fn hurt(&mut self) {
        self.scene.death(&mut self.speaker, 0.3, self.pages.now());
    }

    /// `parting`: what whoever got us puts on our screen, with its first picture. `kind` as in
    /// `parting.ts`: `shattered`, `splat`, `frostbite`, `signal`, `denied`, `bite`, `ducks`,
    /// `swallowed` or `curtains`. Any other, like the red border, is our death alone.
    pub fn parting(&mut self, kind: &str) {
        self.scene.parting(&mut self.speaker, kind);
    }

    /// `killcam('zoom')`: the camera leaves for whoever got us, and is there after so many seconds.
    pub fn zoom(&mut self, seconds: f32) {
        self.scene.zoom(&mut self.speaker, seconds);
    }

    /// `killcam('burst')`: our robot bursts in front of it.
    pub fn burst(&mut self) {
        self.scene.burst(&mut self.speaker);
    }

    /// `killcam('end')`: we are back, or it was cut short. [`Ears::news`] does this when we come back.
    pub fn back(&mut self) {
        let now = self.now();
        self.scene.back(&mut self.speaker, now);
    }

    // ── A replay ─────────────────────────────────────────────────────────────

    /// `replayBegin`: what is heard from now on is played back, at this speed, 1 being the usual. It
    /// comes in within so many seconds: 0.08 for slow motion, 0.15 and 0.3 for the play of the game,
    /// 0.25 for the week's. Where the camera is, `step` still has to hear.
    pub fn replay_begin(&mut self, speed: f32, fade: f32) {
        self.speaker.replay(Some(speed), fade);
    }

    /// `replayEnd`.
    pub fn replay_end(&mut self, fade: f32) {
        self.speaker.replay(None, fade);
    }

    /// A shot in it. `star`: by whom it is about, and then it sounds like our own. `to`: where it
    /// struck, if it hit nobody.
    pub fn replay_shot(&mut self, from: [f32; 3], star: bool, to: Option<[f32; 3]>) {
        if star {
            self.ours(Sound::Fire, 0.85, SOME, Pool::Own);
        } else {
            self.there(Sound::FireFar, from, 0.45, (RAIL, 0.38), Pool::Rail);
        }
        if let Some(at) = to {
            self.scene.world(&mut self.speaker, "impact", at, 0.7);
        }
    }

    /// Somebody bursts in it. `finisher`: whoever did it wears this one. `chain`: of how many quick
    /// kills of the star's this is the last. `says`: the announcer speaks in this replay.
    pub fn replay_kill(&mut self, at: [f32; 3], finisher: &str, headshot: bool, star: bool, chain: usize, says: bool) {
        let accent = format!("accent.{finisher}");
        if !star {
            self.there(Sound::GibFar, at, 0.9, (GIB, 0.3), Pool::Impact);
            let how = Play { gain: 0.9, echo: 0.3, at: Some((at, GIB)), pool: Pool::Impact, ..Play::default() };
            self.speaker.named(&accent, how);
            return;
        }
        self.ours(if headshot { Sound::GibHead } else { Sound::Gib }, 0.8, LITTLE, Pool::Own);
        let how = Play { gain: 0.8, echo: LITTLE, pool: Pool::Own, ..Play::default() };
        self.speaker.named(&accent, how);
        self.tick(headshot, 0.55);
        if chain >= 2 {
            self.figure(Sound::Multi(chain.min(10) as u8));
        }
        let word = if chain >= 2 { chain_word(chain) } else { headshot.then_some(Word::Headshot) };
        if let Some(word) = word.filter(|_| says) {
            self.say(word, Say { volume: if chain >= 2 { 0.9 } else { 0.8 }, ..Default::default() });
        }
    }

    /// Somebody moves, as `crate::steps` tells. Whoever a film is about moves as we do.
    pub fn replay_move(&mut self, what: Move, speed: f64, at: [f32; 3], star: bool) {
        if star { self.moves(what, speed) } else { self.moved(what, speed, at) }
    }

    /// `replayTitle`: the title of the play of the game. Together with it the announcer says
    /// [`Word::PlayOfTheGame`], if he can be done within so many seconds: [`Ears::announce_play`].
    pub fn replay_title(&mut self) {
        let said = self.announcer.length(&mut self.speaker, Word::PlayOfTheGame) > 0.0 && self.speaks;
        self.scene.title(&mut self.speaker, said);
    }

    pub fn announce_play(&mut self, within: f32) {
        self.say(Word::PlayOfTheGame, Say { within: Some(within), ..Default::default() });
    }

    // ── An intro ─────────────────────────────────────────────────────────────

    /// `introLoad`: an intro by its id (`touchdown`, `smoke`, `hat`, `tea`, `comic`, `statue`), some
    /// seconds before it is seen. `bare`: whoever plays it wears no hat.
    pub fn intro_load(&mut self, id: &str, bare: bool) {
        self.intro.load(&mut self.speaker, id, bare);
    }

    /// `introBegin`, with its first picture, in a match or on a page. The songs make room until
    /// [`Ears::intro_end`].
    pub fn intro_begin(&mut self, id: &str, bare: bool) {
        let (now, left) = (self.now(), self.announcer.left());
        let music = self.choice.tunes && self.choice.music != Mode::Off;
        self.intro.begin(&mut self.speaker, (id, bare), music, !self.playing, left, now);
        if let Some(music) = self.music.as_mut().filter(|_| !self.playing) {
            music.under(Under::Film, 0.0, None);
        }
    }

    /// `introEnd`: what still rings goes within so many seconds.
    pub fn intro_end(&mut self, fade: f32) {
        self.intro.end(&mut self.speaker, fade);
        if let Some(music) = &mut self.music {
            music.under(Under::Film, 1.0, None);
        }
    }

    // ── To hear how it would be ──────────────────────────────────────────────

    /// `previewHit`: what rings when we hit, for the settings. Also with the pages' clicks off.
    pub fn taste_hit(&mut self, which: HitSound) {
        if let Some([plain, _]) = which.sounds() {
            self.scene.taste(&mut self.speaker, plain, 0.5);
        }
    }

    /// `previewHit('kill')`: a robot of our making bursts, this loud.
    pub fn taste_kill(&mut self, loud: f32) {
        self.scene.taste_kill(&mut self.speaker, 0.7 * loud);
    }

    /// `hearParting`: one on a page, as in the killcam. Another one, or [`Ears::quiet_parting`], ends it.
    pub fn taste_parting(&mut self, kind: &str) {
        self.scene.taste_parting(&mut self.speaker, kind);
    }

    pub fn quiet_parting(&mut self) {
        self.scene.quiet(&mut self.speaker);
    }
}

/// `MULTI_VOICE` of the web game: past the ninth there is no word.
fn chain_word(chain: usize) -> Option<Word> {
    use Word::*;
    const WORDS: [Word; 8] = [DoubleKill, TripleKill, QuadKill, PentaKill, Overload, Meltdown, Blackout, Extinction];
    chain.checked_sub(2).and_then(|i| WORDS.get(i)).copied()
}
