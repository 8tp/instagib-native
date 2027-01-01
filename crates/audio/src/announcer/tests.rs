//! `tests/announcer.test.ts` of the web game: what is said, when, and what is left out. And the
//! voices themselves.

use super::queue::{FADE, GAP, Line, Mouth, Queue, Said, WAITS};
use super::words::Group;
use super::*;
use crate::bank::Bank;
use crate::book::Head;
use crate::mixer::Mixer;
use crate::speaker::mixer;
use ig_pack::Pack;

/// Time goes on in such steps: no test minds being so much late.
const TICK: f64 = 0.001;

#[derive(Clone, Debug)]
struct Heard {
    word: Word,
    voice: &'static str,
    from: f64,
    to: f64,
    full: f64,
    edges: Vec<f64>,
}

struct Fake {
    now: f64,
    awake: bool,
    voice: &'static str,
    missing: Vec<Word>,
    coming: Vec<Word>,
    long: f64,
    longer: Vec<(Word, f64)>,
    said: Vec<Heard>,
}

impl Mouth for Fake {
    fn ready(&self) -> bool {
        self.awake
    }

    fn start(&mut self, word: Word, _: f32) -> Said {
        if self.missing.contains(&word) {
            return Said::Never;
        }
        if self.coming.contains(&word) {
            return Said::Wait;
        }
        let full = self.length(word);
        let edges = vec![full * 0.45];
        let (voice, from) = (self.voice, self.now);
        self.said.push(Heard { word, voice, from, to: from + full, full, edges: edges.clone() });
        Said::Now(Line { long: full, edges })
    }

    fn length(&self, word: Word) -> f64 {
        self.longer.iter().find(|(w, _)| *w == word).map_or(self.long, |(_, s)| *s)
    }

    fn fade(&mut self, after: f64, seconds: f64) {
        if let Some(line) = self.said.last_mut() {
            line.to = line.to.min(self.now + after + seconds);
        }
    }
}

struct Rig {
    queue: Queue,
    out: Fake,
    shown: Vec<(Word, bool, f64)>,
}

fn bank() -> Bank {
    let file = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/sounds.pack")).unwrap();
    Bank::read(&Pack::<Head>::read(&file).unwrap()).unwrap()
}

impl Rig {
    fn new() -> Rig {
        let (missing, coming, longer, said) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let out = Fake { now: 0.0, awake: true, voice: "arena", missing, coming, long: 0.95, longer, said };
        Rig { queue: Queue::new(&bank().book.announcer), out, shown: Vec::new() }
    }

    fn step(&mut self) {
        let now = self.out.now;
        self.queue.step(&mut self.out, now);
        self.shown.extend(self.queue.shown.drain(..).map(|s| (s.word, s.voiced, self.out.now)));
    }

    fn enable(&mut self, on: bool) {
        let now = self.out.now;
        self.queue.enable(on, &mut self.out, now);
    }

    fn until(&mut self, to: f64) {
        self.step();
        while self.out.now + TICK / 2.0 < to {
            self.out.now += TICK;
            self.step();
        }
    }

    fn say(&mut self, word: Word) -> bool {
        self.queue.say(word, Say::default(), self.out.now)
    }

    fn show(&mut self, word: Word, banner: Banner) -> bool {
        self.queue.say(word, Say { banner, ..Say::default() }, self.out.now)
    }

    fn words(&self) -> Vec<Word> {
        self.out.said.iter().map(|s| s.word).collect()
    }

    /// No two at once, and whatever ends early fades where a word ends.
    fn clean(&self) {
        for pair in self.out.said.windows(2) {
            assert!(pair[1].from >= pair[0].to - 1e-6, "{pair:?}");
        }
        for s in &self.out.said {
            let ends = s.edges.iter().any(|e| (s.from + e + FADE - s.to).abs() < 1e-6);
            assert!(ends || s.from + s.full - s.to < 1e-6, "cut in the middle of a word: {s:?}");
        }
    }
}

const LADDER: [Word; 8] = [
    Word::DoubleKill,
    Word::TripleKill,
    Word::QuadKill,
    Word::PentaKill,
    Word::Overload,
    Word::Meltdown,
    Word::Blackout,
    Word::Extinction,
];

#[test]
fn a_fast_chain_says_how_long_it_is_and_never_falls_behind() {
    for kills in 2..=8 {
        let mut r = Rig::new();
        for (i, word) in LADDER[..kills - 1].iter().enumerate() {
            r.until(0.3 * (i + 1) as f64);
            r.show(*word, Banner::Yes);
        }
        r.until(20.0);
        r.clean();
        let words = r.words();
        assert_eq!((words[0], words.last()), (Word::DoubleKill, Some(&LADDER[kills - 2])));
        assert!(words.is_sorted_by_key(|w| r.queue.rule(*w).rank), "they only climb: {words:?}");
        for s in &r.out.said {
            let asked = 0.3 * (1 + LADDER.iter().position(|w| *w == s.word).unwrap()) as f64;
            assert!(s.from - asked <= 1.2 + TICK, "{s:?} is old news");
        }
        assert_eq!(r.shown.last().map(|s| s.0), Some(LADDER[kills - 2]));
    }
}

#[test]
fn at_the_pace_of_the_rail_all_of_a_chain_is_said_in_full() {
    let mut r = Rig::new();
    for (i, word) in LADDER.iter().enumerate() {
        r.until(1.2 * (i + 1) as f64);
        r.say(*word);
    }
    r.until(30.0);
    assert_eq!(r.words(), LADDER);
    assert!(r.out.said.iter().all(|s| (s.to - s.from - s.full).abs() < 1e-6));
}

#[test]
fn a_banner_comes_with_its_voice_but_never_waits_long() {
    let mut r = Rig::new();
    r.until(1.0);
    r.show(Word::DoubleKill, Banner::Yes);
    r.step();
    assert_eq!(r.shown, [(Word::DoubleKill, true, r.out.now)]);
    assert_eq!(r.out.said[0].from, r.out.now);

    let mut r = Rig::new();
    r.out.long = 1.1;
    r.say(Word::DoubleKill);
    r.until(0.3);
    r.show(Word::KillingSpree, Banner::Yes);
    r.until(5.0);
    assert_eq!(r.words(), [Word::DoubleKill, Word::KillingSpree]);
    assert!(r.shown.len() == 1 && r.shown[0].2 <= 0.3 + WAITS + 2.0 * TICK, "{:?}", r.shown);
    r.clean();
}

#[test]
fn of_several_medals_the_greatest_comes_first_and_the_second_with_its_own_line() {
    let mut r = Rig::new();
    r.show(Word::TripleKill, Banner::Yes);
    r.show(Word::KillingSpree, Banner::Voiced);
    r.until(5.0);
    assert_eq!(r.words(), [Word::TripleKill, Word::KillingSpree]);
    r.clean();
    let [(a, _, at), (b, _, then)] = r.shown[..] else { panic!("{:?}", r.shown) };
    assert_eq!((a, b, at), (Word::TripleKill, Word::KillingSpree, 0.0));
    assert!((then - 0.95 - GAP).abs() <= 2.0 * TICK, "{then}");

    // Two kills with one rail.
    let mut r = Rig::new();
    r.say(Word::FirstBlood);
    r.say(Word::DoubleKill);
    r.until(0.01);
    assert_eq!(r.words(), [Word::DoubleKill]);
}

#[test]
fn a_line_about_the_hill_never_cuts_a_chain_short() {
    let multi = |r: &Rig, w: &Word| r.queue.rule(*w).group == Group::Multi;
    let r = Rig::new();
    for word in Word::ALL.iter().filter(|w| multi(&r, w)) {
        for hill in [Word::HillCaptured, Word::HillLost, Word::HillMoved] {
            for (at, long) in [0.0, 0.03, 0.2, 0.7].into_iter().flat_map(|at| [(at, 0.95), (at, 1.8)]) {
                let mut r = Rig::new();
                r.out.long = long;
                r.say(*word);
                r.until(at);
                r.say(hill);
                r.until(4.0);
                let first = &r.out.said[0];
                assert!(
                    first.word == *word && (first.to - first.from - long).abs() < 1e-6,
                    "{hill:?} at {at}: {first:?}"
                );
                r.clean();
            }
        }
    }
}

#[test]
fn a_new_life_does_not_talk_over_a_line() {
    let mut r = Rig::new();
    r.say(Word::TripleKill);
    r.until(0.4);
    r.say(Word::Spawn);
    r.until(5.0);
    assert_eq!(r.words(), [Word::TripleKill]);
    assert_eq!(r.out.said[0].to, r.out.said[0].full);
}

#[test]
fn what_must_be_said_gets_through() {
    // The end of a match: the medal fades where a word ends, and nothing comes after the result.
    let mut r = Rig::new();
    r.say(Word::QuadKill);
    r.until(0.1);
    for word in [Word::MatchPoint, Word::KillingSpree, Word::Victory] {
        r.say(word);
    }
    r.until(10.0);
    assert_eq!(r.words(), [Word::QuadKill, Word::Victory]);
    r.clean();
    assert!(r.out.said[1].from < 0.6);

    let mut r = Rig::new();
    r.out.long = 2.4;
    r.say(Word::Godlike);
    r.until(0.2);
    r.say(Word::MatchPoint);
    r.until(10.0);
    assert_eq!(r.words(), [Word::Godlike, Word::MatchPoint]);
    r.clean();
    assert!(r.out.said[1].from < 1.3);
}

#[test]
fn the_play_of_the_game_is_announced_before_the_name_lands_or_not_at_all() {
    // The result has begun 2.2 s before. How long it is, how long the line is, and when that begins.
    let cases = [(1.1, 1.2, Some(2.2)), (2.5, 1.2, Some(2.5 + GAP)), (2.9, 1.2, Some(2.2 + FADE)), (2.9, 1.62, None)];
    for (result, line, at) in cases {
        let mut r = Rig::new();
        r.out.longer = vec![(Word::Victory, result), (Word::PlayOfTheGame, line)];
        r.say(Word::Victory);
        r.until(2.2);
        r.queue.say(Word::PlayOfTheGame, Say { within: Some(1.65), ..Say::default() }, r.out.now);
        r.until(10.0);
        let won = r.out.said[0].clone();
        match (r.out.said.get(1), at) {
            (None, None) => assert_eq!(won.to, won.full, "nothing is cut for what comes too late anyway"),
            (Some(play), Some(at)) => {
                assert!((play.from - at).abs() < 3.0 * TICK, "{result}: {play:?}");
                assert!(play.to <= 2.2 + 1.65 + 1e-6 && (play.to - play.from - line).abs() < 1e-9);
                assert!(won.to <= play.from + 1e-6);
            }
            other => panic!("{result} {line}: {other:?}"),
        }
    }
}

#[test]
fn another_voice_waits_for_the_line_to_end() {
    let mut r = Rig::new();
    r.say(Word::DoubleKill);
    r.until(0.5);
    r.out.voice = "pirate";
    r.say(Word::TripleKill);
    r.until(5.0);
    assert_eq!(r.out.said.iter().map(|s| s.voice).collect::<Vec<_>>(), ["arena", "pirate"]);
    r.clean();
}

#[test]
fn switched_off_the_banner_still_comes_at_once() {
    let mut r = Rig::new();
    r.enable(false);
    assert!(!r.show(Word::DoubleKill, Banner::Yes) && !r.show(Word::Rampage, Banner::Voiced));
    r.step();
    assert_eq!(r.shown, [(Word::DoubleKill, false, 0.0)]);
    r.enable(true);
    r.say(Word::DoubleKill);
    r.until(0.2);
    r.show(Word::TripleKill, Banner::Yes);
    r.step();
    r.enable(false);
    r.until(5.0);
    assert_eq!(r.words(), [Word::DoubleKill]);
    assert!((r.out.said[0].to - 0.2 - FADE).abs() < 2.0 * TICK);
    assert_eq!(r.shown.len(), 2);
    r.enable(true);
    r.say(Word::QuadKill);
    r.until(9.0);
    assert_eq!(r.words().last(), Some(&Word::QuadKill), "it found its tongue again");
}

#[test]
fn without_a_device_medals_are_dropped_and_the_result_waits() {
    let mut r = Rig::new();
    r.out.awake = false;
    r.show(Word::DoubleKill, Banner::Yes);
    r.until(2.0);
    assert!(r.shown.len() == 1 && r.shown[0].2 <= WAITS + 2.0 * TICK);
    r.say(Word::Victory);
    r.until(4.0);
    r.out.awake = true;
    r.until(9.0);
    assert_eq!(r.words(), [Word::Victory]);

    let mut r = Rig::new();
    r.say(Word::DoubleKill);
    r.until(0.3);
    r.out.awake = false;
    r.until(30.0);
    r.out.awake = true;
    r.say(Word::TripleKill);
    r.until(40.0);
    assert_eq!(r.words(), [Word::DoubleKill, Word::TripleKill]);
}

#[test]
fn a_line_it_has_not_is_passed_over_and_one_on_its_way_is_waited_for() {
    let mut r = Rig::new();
    r.out.missing = vec![Word::Overload];
    r.show(Word::Overload, Banner::Yes);
    r.step();
    assert_eq!(r.shown, [(Word::Overload, false, 0.0)]);
    r.out.coming = vec![Word::DoubleKill];
    r.say(Word::DoubleKill);
    r.until(0.5);
    r.out.coming.clear();
    r.until(3.0);
    assert_eq!(r.words(), [Word::DoubleKill]);
    r.out.coming = vec![Word::TripleKill];
    r.say(Word::TripleKill);
    r.until(6.0);
    r.out.coming.clear();
    r.until(9.0);
    assert_eq!(r.words(), [Word::DoubleKill], "it came too late to be news");
}

// ── The voices ───────────────────────────────────────────────────────────────

struct Stage {
    announcer: Announcer,
    speaker: Speaker,
    mixer: Mixer,
    now: f64,
}

/// A frame of a hundredth of a second.
const FRAME: usize = 480;

impl Stage {
    fn new(recordings: bool) -> Stage {
        let (mut speaker, mixer) = mixer(Arc::new(bank()), 48_000);
        if recordings {
            speaker.recordings(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/recorded").into());
        }
        speaker.volume(1.0, 1.0, 1.0);
        let announcer = Announcer::new(&mut speaker);
        let mut stage = Stage { announcer, speaker, mixer, now: 0.0 };
        stage.announcer.clock.tell(0.0);
        stage.speaker.settle();
        stage.hear(0.1);
        stage
    }

    /// How loud each hundredth of a second is, and the seconds of the lines that begin in them.
    fn hear(&mut self, seconds: f64) -> (Vec<f32>, Vec<f32>) {
        let (mut loud, mut begun) = (Vec::new(), Vec::new());
        for _ in 0..(seconds * 100.0).round() as usize {
            begun.extend(self.announcer.step(&mut self.speaker));
            let mut out = [0.0; FRAME * 2];
            self.mixer.render(&mut out, 2);
            loud.push((out.iter().map(|v| v * v).sum::<f32>() / out.len() as f32).sqrt());
            self.now += 0.01;
            self.announcer.clock.tell(self.now);
        }
        (loud, begun)
    }
}

#[test]
fn the_free_voice_says_what_it_knows() {
    let mut s = Stage::new(false);
    assert!(s.announcer.voices(&s.speaker).is_empty(), "nothing to choose");
    let how = Say { banner: Banner::Yes, ..Say::default() };
    s.announcer.say(&mut s.speaker, Word::DoubleKill, how);
    let (loud, begun) = s.hear(2.0);
    assert!(begun.len() == 1 && loud.iter().any(|v| *v > 0.03));
    assert_eq!(s.announcer.banner(), Some(Shown { word: Word::DoubleKill, voiced: true }));
    s.announcer.say(&mut s.speaker, Word::Victory, how);
    assert!(s.hear(1.0).1.is_empty(), "it never learned that");
    assert_eq!(s.announcer.banner(), Some(Shown { word: Word::Victory, voiced: false }));
    assert_eq!(s.announcer.banner(), None);
}

#[test]
fn every_voice_has_every_word_and_fades_where_one_ends() {
    let mut s = Stage::new(true);
    let voices = s.announcer.voices(&s.speaker);
    if voices.is_empty() {
        return; // No recordings here.
    }
    for (id, _) in &voices {
        s.announcer.choose(&mut s.speaker, id);
        s.speaker.settle();
        for word in Word::ALL {
            s.announcer.say(&mut s.speaker, *word, Say { patient: true, ..Say::default() });
            s.hear(0.05);
            let long = s.announcer.left();
            assert!(long > 0.2, "{id} has no {word:?}");
            assert!(s.announcer.length(&mut s.speaker, *word) + 0.01 > long);
            s.announcer.hush(&mut s.speaker);
            s.hear(0.2);
        }
    }
    // Cut off by the result where its first word ends, and silent from there on.
    s.announcer.choose(&mut s.speaker, "nobody");
    s.speaker.settle();
    s.announcer.say(&mut s.speaker, Word::QuadKill, Say::default());
    s.hear(0.1);
    s.announcer.say(&mut s.speaker, Word::Victory, Say::default());
    let (_, begun) = s.hear(3.0);
    assert!(begun.len() == 1, "the result was said");
}
