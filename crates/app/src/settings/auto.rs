//! How fine the picture is for players who never chose it: once from what the graphics card is called, and
//! from then on whatever keeps the game smooth ([`Sharp`]). Whoever changes any of it by hand ends that.
//! `src/settings/gfx-auto.ts`, `gpu.ts` and `src/game/auto-resolution.ts` of the web game.

use aim_rt::histogram::Histogram;
use serde::{Deserialize, Serialize};

use super::Settings;

/// What a graphics card can do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Card {
    /// The processor draws.
    None,
    Weak,
    /// Part of the processor, without memory of its own.
    Shared,
    Strong,
    #[default]
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tier {
    Full,
    Medium,
    Low,
    Lowest,
}

/// Everything that the game picks by itself. The picture's other settings are a matter of taste.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fine {
    scale: f64,
    fine: bool,
    plain_water: bool,
    shadows: bool,
    smooth: bool,
    corners: bool,
    bloom: bool,
}

/// The number behind these letters.
fn number(name: &str, after: &str) -> Option<u32> {
    let rest = &name[name.find(after)? + after.len()..];
    let digits: String = rest.trim_start().chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

impl Card {
    /// From the name that the driver gives.
    pub fn of(info: &wgpu::AdapterInfo) -> Card {
        if info.device_type == wgpu::DeviceType::Cpu { Card::None } else { Card::named(&info.name) }
    }

    fn named(name: &str) -> Card {
        let name = name.to_lowercase();
        let has = |all: &[&str]| all.iter().any(|w| name.contains(w));
        let word = |w: &str| name.split(|c: char| !c.is_alphanumeric()).any(|n| n == w);
        if has(&["swiftshader", "basic render", "llvmpipe", "softpipe", "software", "mesa offscreen"]) || word("warp") {
            return Card::None;
        }
        let small = |n: u32| matches!(n, 500 | 505 | 600 | 605) || (2000..5000).contains(&n);
        let adreno = number(&name, "adreno (tm)").or_else(|| number(&name, "adreno"));
        if has(&["mali-", "powervr", "imagination"])
            || word("mali")
            || adreno.is_some_and(|n| (100..700).contains(&n))
            || number(&name, "hd graphics").is_some_and(small)
        {
            return Card::Weak;
        }
        let intel = word("intel") && (word("uhd") || word("iris") || word("hd") || word("graphics"));
        // A Radeon that is called no more than that, or Vega, or has an M after its number.
        let radeon = name.find("radeon").map(|at| name[at + 6..].trim_start_matches(['(', 't', 'm', ')', '™', ' ']));
        let shared = radeon.is_some_and(|rest| {
            let digits = rest.chars().take_while(char::is_ascii_digit).count();
            rest.starts_with("graphics") || rest.starts_with("vega") || digits == 3 && rest[3..].starts_with('m')
        });
        if intel || shared || has(&["adreno", "geforce mx", "geforce gt "]) {
            return Card::Shared;
        }
        let apple = number(&name, "apple m").is_some();
        if apple || has(&["geforce", "rtx", "gtx", "quadro", "nvidia", "radeon"]) || word("arc") {
            return Card::Strong;
        }
        Card::Unknown
    }

    /// What it gets to begin with. Plain water is for the processor alone: it also says later that this is how
    /// the rest was picked.
    fn fine(self) -> Fine {
        Fine { plain_water: self == Card::None, ..self.tier().fine() }
    }

    fn tier(self) -> Tier {
        match self {
            Card::None => Tier::Lowest,
            Card::Weak => Tier::Low,
            Card::Shared => Tier::Medium,
            Card::Strong | Card::Unknown => Tier::Full,
        }
    }
}

impl Tier {
    const ALL: [Tier; 4] = [Tier::Full, Tier::Medium, Tier::Low, Tier::Lowest];

    fn fine(self) -> Fine {
        let full = Fine::of(Settings::first());
        match self {
            Tier::Full => full,
            Tier::Medium => Fine { bloom: false, shadows: false, corners: false, ..full },
            Tier::Low => Fine { fine: false, scale: 0.85, ..full },
            Tier::Lowest => Fine { fine: false, scale: 0.6, ..full },
        }
    }
}

impl Fine {
    fn of(s: &Settings) -> Fine {
        let p = &s.picture;
        Fine {
            scale: p.scale,
            fine: s.fine,
            plain_water: p.plain_water,
            shadows: p.shadows,
            smooth: p.smooth,
            corners: p.corners,
            bloom: p.bloom,
        }
    }

    fn put(self, s: &mut Settings) {
        let p = &mut s.picture;
        s.fine = self.fine;
        (p.scale, p.plain_water, p.shadows) = (self.scale, self.plain_water, self.shadows);
        (p.smooth, p.corners, p.bloom) = (self.smooth, self.corners, self.bloom);
    }
}

impl Settings {
    /// The game picks how fine the picture is.
    pub fn automatic(&self) -> bool {
        self.picture.auto == Some(true)
    }

    /// Hands it back to the game.
    pub fn automate(&mut self) {
        Tier::Full.fine().put(self);
        self.picture.auto = None;
    }

    /// As the game comes, for this page: what the game itself has picked counts as that.
    pub fn first_here(&self) -> Settings {
        let mut first = Settings::first().clone();
        if self.automatic() {
            Fine::of(self).put(&mut first);
        }
        first
    }

    /// After every change, and once at the start, when there was nothing `before`. Settings that never said
    /// are the game's to pick as long as they are as the game comes.
    pub fn settle(&mut self, before: Option<&Settings>, card: Card) {
        let now = Fine::of(self);
        match self.picture.auto {
            None if now != Tier::Full.fine() => self.picture.auto = Some(false),
            None => {
                card.fine().put(self);
                self.picture.auto = Some(true);
                // They cost such a machine a quarter of a frame. Whoever wants them keeps them.
                if card == Card::None && before.is_none() {
                    self.gun.hands = false;
                }
            }
            Some(true) if before.is_some_and(|b| b.automatic() && Fine::of(b) != now) => {
                self.picture.auto = Some(false);
            }
            // The same settings with another card in the machine.
            Some(true) if before.is_none() && now.plain_water != (card == Card::None) => {
                card.fine().put(self);
            }
            _ => {}
        }
    }

    /// Less of everything, after a match that ran smoothly only with far fewer pixels. True when there was
    /// less to have. A strong card was only busy with something else.
    fn lower(&mut self, card: Card) -> bool {
        if !self.automatic() || card == Card::Strong {
            return false;
        }
        let now = Fine::of(self);
        let at = Tier::ALL.iter().position(|t| t.fine() == now);
        let Some(next) = at.and_then(|i| Tier::ALL.get(i + 1)) else { return false };
        next.fine().put(self);
        true
    }
}

/// How many pixels a machine could draw when it was last asked to. It may only have been busy, so this
/// is not kept for long.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    step: usize,
    /// In seconds, as the system counts them.
    at: u64,
}

const KEEP: u64 = 3 * 24 * 3600;
const STEPS: [f64; 5] = [1.0, 0.85, 0.7, 0.6, 0.5];
/// In milliseconds. The usual frame that is too slow: below some 57 a second. The browser lets 45 pass.
const SLOW: f64 = 17.5;
const WINDOW: f64 = 2000.0;
const LEAST_FRAMES: u64 = 12;
/// After a change, and when play starts.
const SETTLE: f64 = 500.0;
/// A pause, and not a frame.
const STALL: f64 = 250.0;
const GAIN: f64 = 0.92;

/// Fewer pixels while frames are slow. Three steps in a row that bring nothing mean that the processor is
/// the slow one: then the picture goes back to where it last helped, and stays there.
pub struct Sharp {
    level: usize,
    /// Where it began, and when that was found out.
    from: Kept,
    times: Histogram,
    sum: f64,
    wait: f64,
    misses: u32,
    /// The usual frame that the next step is measured against, and the last step that helped.
    best: f64,
    kept: usize,
    done: bool,
}

impl Sharp {
    /// `now` in seconds, as the system counts them.
    pub fn new(from: Kept, now: u64) -> Sharp {
        let from = if now.abs_diff(from.at) < KEEP { from } else { Kept::default() };
        let (sum, misses, best, level) = (0.0, 0, f64::INFINITY, from.step.min(STEPS.len() - 1));
        Sharp { level, from, times: Histogram::new(), sum, wait: SETTLE, misses, best, kept: level, done: false }
    }

    /// Of the pixels along a side.
    pub fn scale(&self) -> f64 {
        STEPS[self.level]
    }

    /// One frame, `ms` after the one before, where `limit` is what the player lets one last at least. True
    /// when the scale is another one now.
    pub fn frame(&mut self, ms: f64, limit: f64) -> bool {
        if self.done {
            return false;
        }
        if ms > STALL {
            self.clear();
            return false;
        }
        if self.wait > 0.0 {
            self.wait -= ms;
            return false;
        }
        self.times.record((ms * 1e6) as u64);
        self.sum += ms;
        if self.sum < WINDOW || self.times.count() < LEAST_FRAMES {
            return false;
        }
        let usual = self.times.quantile(0.5) as f64 / 1e6;
        self.clear();
        self.judge(usual, SLOW.max(limit * 1.3))
    }

    /// Nothing that is drawn now says how the match runs: another window is in front, or a page.
    pub fn pause(&mut self) {
        if self.wait < SETTLE || self.sum > 0.0 {
            self.clear();
            self.wait = SETTLE;
        }
    }

    fn judge(&mut self, usual: f64, slow: f64) -> bool {
        let from = self.level;
        if self.level == self.kept {
            // The match as it is now, and not as it was in some quiet minute.
            (self.best, self.misses) = (usual, 0);
        } else if usual < self.best * GAIN {
            (self.best, self.kept, self.misses) = (usual, self.level, 0);
        } else {
            self.misses += 1;
        }
        if usual > slow {
            let last = self.level == STEPS.len() - 1;
            if self.misses >= 3 || last && self.misses > 0 {
                (self.level, self.done) = (self.kept, true);
            } else if !last {
                self.level += 1;
            }
        } else if self.level > self.kept {
            self.kept = self.level;
        }
        if self.level != from {
            self.wait = SETTLE;
        }
        self.level != from
    }

    fn clear(&mut self) {
        self.times.clear();
        self.sum = 0.0;
    }

    /// The match is over. Where its next one begins; if it took far fewer pixels, that one has less to draw
    /// instead. True when the settings are others now.
    pub fn end(self, s: &mut Settings, card: Card, now: u64) -> bool {
        let lowered = self.kept >= 2 && s.lower(card);
        // What was found out days ago is not found out again by playing like that: after a while it is tried
        // with all of them once more.
        let at = if self.kept == self.from.step { self.from.at } else { now };
        s.sharp = if lowered || self.kept == 0 { Kept::default() } else { Kept { step: self.kept, at } };
        lowered
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_is_known_by_its_name() {
        for (name, card) in [
            ("NVIDIA GeForce RTX 4090", Card::Strong),
            ("NVIDIA GeForce GTX 1060 6GB", Card::Strong),
            ("NVIDIA GeForce MX150", Card::Shared),
            ("NVIDIA GeForce GT 1030", Card::Shared),
            ("AMD Radeon RX 7800 XT", Card::Strong),
            ("AMD Radeon(TM) Graphics", Card::Shared),
            ("AMD Radeon 780M Graphics", Card::Shared),
            ("AMD Radeon(TM) Vega 8 Graphics", Card::Shared),
            ("Radeon RX Vega", Card::Strong),
            ("Apple M5 Pro", Card::Strong),
            ("Intel(R) UHD Graphics 620", Card::Shared),
            ("Intel(R) Iris(R) Xe Graphics", Card::Shared),
            ("Intel(R) HD Graphics 4000", Card::Weak),
            ("Intel(R) UHD Graphics 605", Card::Weak),
            ("Intel(R) Arc(TM) A770 Graphics", Card::Shared),
            ("Qualcomm(R) Adreno(TM) 690 GPU", Card::Shared),
            ("Mali-G78", Card::Weak),
            ("llvmpipe (LLVM 15.0.7, 256 bits)", Card::None),
            ("Microsoft Basic Render Driver", Card::None),
            ("™", Card::Unknown),
            ("", Card::Unknown),
        ] {
            assert_eq!(Card::named(name), card, "{name}");
        }
    }

    #[test]
    fn the_game_picks_until_somebody_does() {
        let mut s = Settings::default();
        s.settle(None, Card::Shared);
        assert!(s.automatic() && s.fine && !s.picture.shadows && !s.picture.bloom && s.gun.hands);
        // Another setting is no choice of this, and what was picked is no change.
        let before = s.clone();
        s.fov = 100.0;
        s.settle(Some(&before), Card::Shared);
        assert!(s.automatic());
        assert!(!s.first_here().picture.shadows);

        let before = s.clone();
        s.picture.shadows = true;
        s.settle(Some(&before), Card::Shared);
        assert!(s.picture.auto == Some(false) && s.picture.shadows && s.first_here().picture.bloom);
        let before = s.clone();
        s.automate();
        s.settle(Some(&before), Card::Shared);
        assert!(s.automatic() && !s.picture.shadows);

        // Whoever had chosen before there was a choice keeps it.
        let mut s = Settings { fine: false, ..Settings::default() };
        s.settle(None, Card::Strong);
        assert!(!s.fine && s.picture.auto == Some(false));
        // Without a card there are no hands at first, and with the next one the picture comes back.
        let mut s = Settings::default();
        s.settle(None, Card::None);
        assert!(!s.fine && s.picture.plain_water && !s.gun.hands);
        s.settle(None, Card::Strong);
        assert!(s.fine && s.automatic() && !s.picture.plain_water);
        // What a weak one has learned stays learned.
        let mut s = Settings::default();
        s.settle(None, Card::Weak);
        assert!(s.lower(Card::Weak) && s.picture.scale == 0.6 && !s.lower(Card::Weak));
        let learned = Fine::of(&s);
        s.settle(None, Card::Weak);
        assert_eq!(Fine::of(&s), learned);
    }

    /// Two seconds at so many milliseconds a frame, and the pause after a change.
    fn play(sharp: &mut Sharp, ms: impl Fn(f64) -> f64) {
        for _ in 0..1000 {
            let frame = ms(sharp.scale());
            if sharp.frame(frame, 0.0) {
                break;
            }
        }
    }

    #[test]
    fn slow_frames_take_pixels_away_as_long_as_that_helps() {
        let mut s = Settings::default();
        s.settle(None, Card::Shared);
        // The card is the slow one: 30 ms with all pixels.
        let mut sharp = Sharp::new(Kept::default(), 100);
        (0..8).for_each(|_| play(&mut sharp, |k| 2.0 + 28.0 * k * k));
        assert_eq!(sharp.scale(), 0.7);
        assert!(sharp.end(&mut s, Card::Shared, 100), "two steps are a lot");
        assert!(!s.fine && s.automatic() && s.sharp == Kept::default());

        // The processor is.
        let mut sharp = Sharp::new(Kept::default(), 100);
        (0..8).for_each(|_| play(&mut sharp, |_| 30.0));
        assert!(sharp.done && sharp.scale() == 1.0);
        assert!(!sharp.end(&mut s, Card::Shared, 100));

        // One step is where the next match begins, for a while.
        let mut sharp = Sharp::new(Kept::default(), 100);
        (0..8).for_each(|_| play(&mut sharp, |k| 20.0 * k));
        assert_eq!(sharp.scale(), 0.85);
        assert!(!sharp.end(&mut s, Card::Shared, 100));
        assert_eq!(Sharp::new(s.sharp, 200).scale(), 0.85);
        assert_eq!(Sharp::new(s.sharp, 200 + KEEP).scale(), 1.0);
        // Played every day it is still tried with all pixels again.
        let found = s.sharp;
        for day in 1..=2 {
            let later = 100 + day * 24 * 3600;
            assert!(!Sharp::new(s.sharp, later).end(&mut s, Card::Shared, later));
            assert_eq!(s.sharp, found);
        }
        let mut sharp = Sharp::new(s.sharp, 200 + KEEP);
        (0..8).for_each(|_| play(&mut sharp, |k| 20.0 * k));
        assert!(!sharp.end(&mut s, Card::Shared, 200 + KEEP));
        assert_eq!(s.sharp, Kept { step: 1, at: 200 + KEEP }, "and found out anew");

        // A quiet minute first, and then it is busy: the steps are measured against that.
        let mut sharp = Sharp::new(Kept::default(), 100);
        (0..3).for_each(|_| play(&mut sharp, |_| 8.0));
        (0..8).for_each(|_| play(&mut sharp, |k| 40.0 * k * k));
        assert!(!sharp.done && sharp.scale() == 0.6, "{}", sharp.scale());

        // Half a look at it before a pause is none.
        let mut sharp = Sharp::new(Kept::default(), 100);
        (0..50).for_each(|_| _ = sharp.frame(30.0, 0.0));
        sharp.pause();
        assert!(sharp.wait == SETTLE && sharp.sum == 0.0);
        assert_eq!(Sharp::new(Kept { step: 99, at: 0 }, 0).scale(), 0.5);

        // Fast enough, or as slow as the player wants it.
        let mut sharp = Sharp::new(Kept::default(), 100);
        (0..4).for_each(|_| play(&mut sharp, |_| 1.0));
        (0..1000).for_each(|_| _ = sharp.frame(1000.0 / 30.0, 1000.0 / 30.0));
        assert_eq!(sharp.scale(), 1.0);
    }
}
