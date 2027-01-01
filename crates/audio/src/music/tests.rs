//! The cases of the web game's `tests/music.test.ts`, on a desk without sound, and the real decks with
//! tones for songs.

use std::collections::HashSet;

use super::player::{CROSS, turn_of};
use super::*;
use crate::bank::Bank;

const LONG: f32 = 120.0;

fn book() -> Songs {
    let file = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/sounds.pack")).unwrap();
    Bank::read(&ig_pack::Pack::read(&file).unwrap()).unwrap().book.music.clone()
}

fn songs() -> Vec<Song> {
    book().songs
}

#[derive(Clone, Default)]
struct Fake {
    id: String,
    plays: bool,
    goal: f32,
    clock: f32,
    ended: bool,
    failed: bool,
}

/// The web's tests have a page that says the time four times a second; here it is asked for.
#[derive(Default)]
struct NoDesk {
    decks: [Fake; 2],
    loads: Vec<String>,
    log: Vec<String>,
    cross: Option<(usize, f64, f32)>,
    crossed: bool,
    level: f32,
}

impl NoDesk {
    fn on(&self) -> Vec<&str> {
        self.decks.iter().filter(|d| d.plays && d.goal == 1.0).map(|d| d.id.as_str()).collect()
    }

    fn plays(&self) -> Vec<&str> {
        self.decks.iter().filter(|d| d.plays).map(|d| d.id.as_str()).collect()
    }

    fn step(&mut self, dt: f32) {
        for deck in self.decks.iter_mut().filter(|d| d.plays) {
            deck.clock += dt;
            (deck.ended, deck.plays) = (deck.clock >= LONG, deck.clock < LONG);
        }
        if let Some((i, _, seconds)) = self.cross.take_if(|(i, at, _)| f64::from(self.decks[*i].clock) >= *at) {
            self.crossed = true;
            self.fade(i, 0.0, seconds);
            self.fade(1 - i, 1.0, seconds);
            self.decks[1 - i].plays = true;
        }
    }
}

impl Desk for NoDesk {
    fn load(&mut self, deck: usize, song: &Song, from: f32) {
        self.decks[deck] = Fake { id: song.id.clone(), clock: from, ..Fake::default() };
        self.loads.push(song.id.clone());
    }

    fn play(&mut self, deck: usize) {
        self.decks[deck].plays = true;
    }

    fn pause(&mut self, deck: usize) {
        self.decks[deck].plays = false;
    }

    fn drop(&mut self, deck: usize) {
        self.decks[deck] = Fake::default();
    }

    fn fade(&mut self, deck: usize, to: f32, seconds: f32) {
        self.decks[deck].goal = to;
        let sign = if to > 0.0 { '+' } else { '-' };
        self.log.push(format!("{sign}{} {seconds}", self.decks[deck].id));
    }

    fn cross(&mut self, deck: usize, at: f64, seconds: f32) {
        self.cross = Some((deck, at, seconds));
    }

    fn stay(&mut self) {
        self.cross = None;
    }

    fn crossed(&mut self, _: usize) -> bool {
        std::mem::take(&mut self.crossed)
    }

    fn time(&self, deck: usize) -> (f32, f32) {
        (self.decks[deck].clock, if self.decks[deck].id.is_empty() { f32::INFINITY } else { LONG })
    }

    fn ended(&self, deck: usize) -> bool {
        self.decks[deck].ended
    }

    fn failed(&self, deck: usize) -> bool {
        self.decks[deck].failed
    }

    fn level(&mut self, v: f32) {
        self.level = v;
    }

    fn room(&mut self, _: Place) {}
}

fn now(place: Place) -> Now {
    Now {
        mode: Mode::All,
        volume: 0.35,
        tunes: 0.7,
        shuffle: true,
        place: Some(place),
        map: "reactor".into(),
        quiet: 1.0,
        hidden: false,
        hold: false,
    }
}

/// A player and its clock.
struct Room {
    p: Player<NoDesk>,
    time: f64,
}

fn room(now: Now, seed: u64) -> Room {
    let all = songs();
    let rotation = Rotation::new(all.clone(), now.shuffle, &[], Dice::new(seed));
    Room { p: Player::new(NoDesk::default(), rotation, &all, now), time: 0.0 }
}

impl Room {
    fn tick(&mut self, seconds: f64) {
        for _ in 0..(seconds * 60.0).round() as usize {
            self.time += 1.0 / 60.0;
            self.p.desk.step(1.0 / 60.0);
            self.p.step(self.time);
        }
    }

    fn is(&mut self, change: impl FnOnce(&mut Now)) {
        let mut now = self.p.now().clone();
        change(&mut now);
        self.p.update(now, self.time);
    }

    fn on(&self) -> Vec<&str> {
        self.p.desk.on()
    }
}

#[test]
fn all_are_heard_and_two_takes_of_a_piece_are_never_within_four_songs() {
    let all = songs();
    for seed in 1..=200 {
        for anywhere in [false, true] {
            let may = |i: usize| anywhere || !all[i].menu();
            let mut r = Rotation::new(all.clone(), true, &[], Dice::new(seed));
            let heard: Vec<usize> = (0..60).map(|_| r.next(may).unwrap()).collect();
            for (k, i) in heard.iter().enumerate() {
                let before = &heard[k.saturating_sub(4)..k];
                assert!(before.iter().all(|b| all[*b].piece != all[*i].piece), "{seed}: {heard:?}");
            }
            let first = if anywhere { 16 } else { 10 };
            let some: HashSet<_> = heard[..first].iter().collect();
            assert_eq!(some.len(), if anywhere { 12 } else { 10 }, "every song once before any comes back");
        }
    }
}

#[test]
fn also_from_the_menu_into_matches_and_back_and_into_the_next_visit() {
    let all = songs();
    for seed in 1..=100 {
        let mut dice = Dice::new(seed);
        let mut r = Rotation::new(all.clone(), true, &[], dice.clone());
        let (mut heard, mut again) = (Vec::new(), HashSet::new());
        for visit in 0..12 {
            let own = r.own(|_| true, dice.roll() < 0.5);
            if own.is_some_and(|own| r.recent().contains(&own)) {
                again.insert(heard.len());
            }
            own.into_iter().for_each(|own| r.go(own));
            heard.push(own.or_else(|| r.next(|_| true)).unwrap());
            for _ in 0..1 + (dice.roll() * 5.0) as usize {
                heard.push(r.next(|i| !all[i].menu()).unwrap());
            }
            if visit == 6 {
                let recent: Vec<String> = r.recent().iter().map(|i| all[*i].id.clone()).collect();
                r = Rotation::new(all.clone(), true, &recent, Dice::new(seed + 1000));
            }
        }
        for (k, i) in heard.iter().enumerate() {
            let near = heard[k.saturating_sub(4)..k].iter().any(|b| all[*b].piece == all[*i].piece);
            assert!(again.contains(&k) || !near, "{seed}: {heard:?}");
        }
        let menu: HashSet<_> = heard.iter().filter(|i| all[**i].menu()).collect();
        assert_eq!(menu.len(), 2, "both takes of the menu's song");
    }
}

#[test]
fn without_shuffle_they_come_in_order_and_previous_goes_back_the_way_it_came() {
    let all = songs();
    let (any, last) = (|_: usize| true, all.len() - 1);
    let mut r = Rotation::new(all.clone(), false, &[], Dice::new(1));
    assert!((0..all.len()).all(|i| r.next(any) == Some(i)));
    assert_eq!(r.next(any), Some(0));
    assert_eq!((r.prev(any), r.prev(any)), (Some(last), Some(last - 1)));
    assert_eq!((r.peek(any), r.next(any)), (Some(last), Some(last)));
}

#[test]
fn one_song_changes_over_into_the_next_on_a_bar_line() {
    let mut r = room(now(Place::Match), 4);
    let first = r.on()[0].to_owned();
    let bpm = songs().iter().find(|s| s.id == first).unwrap().bpm;
    let (turn, bar) = (turn_of(LONG, bpm), 240.0 / bpm);
    assert!((turn / bar - (turn / bar).round()).abs() < 1e-6);
    assert!((f64::from(CROSS)..f64::from(CROSS) + bar).contains(&(f64::from(LONG) - turn)));
    r.tick(turn - 21.0);
    assert_eq!(r.p.desk.loads.len(), 1, "the next one is not read yet");
    r.tick(2.0);
    assert_eq!(r.p.desk.loads.len(), 2, "now it is");
    r.tick(18.5);
    assert_eq!(r.on(), [&first], "still the first");
    r.tick(1.0);
    let second = r.on()[0].to_owned();
    assert_eq!(second, r.p.desk.loads[1]);
    assert!(
        r.p.desk.log.contains(&format!("-{first} {CROSS}")) && r.p.desk.log.contains(&format!("+{second} {CROSS}"))
    );
    assert_eq!(r.p.desk.plays().len(), 2, "both, while they change over");
    r.tick(f64::from(CROSS));
    assert_eq!(r.p.desk.plays(), [&second]);
    let name = &songs().iter().find(|s| s.id == second).unwrap().name.clone();
    let playing = r.p.playing().unwrap();
    assert!(playing.on && playing.name == *name && (3.5..5.0).contains(&playing.since), "{playing:?}");
}

#[test]
fn skipping_takes_a_second_and_a_third_song_waits_until_the_first_is_gone() {
    let mut r = room(now(Place::Match), 9);
    let first = r.on()[0].to_owned();
    r.p.skip(r.time);
    let second = r.on()[0].to_owned();
    assert_ne!(second, first);
    assert!(r.p.desk.log.contains(&format!("-{first} 1")) && r.p.desk.log.contains(&format!("+{second} 1")));
    r.p.skip(r.time);
    assert_eq!(r.on(), [&second], "not at once");
    r.tick(0.1);
    let third = r.on()[0].to_owned();
    assert!(third != second && third != first);
    r.tick(1.5);
    assert_eq!(r.p.desk.plays(), [&third]);
    r.p.back(r.time);
    r.tick(1.5);
    assert_eq!(r.on(), [&second]);
    r.tick(5.0);
    r.p.back(r.time);
    r.tick(1.5);
    assert_eq!(r.on(), [&second], "later than that it starts again");
    assert!(r.p.desk.time(r.p.desk.decks.iter().position(|d| d.goal == 1.0).unwrap()).0 < 2.0);
}

#[test]
fn skipping_in_the_moment_of_a_change_leaves_one_song() {
    for early in [0.0, 0.5, 1.9, 2.1, 30.0] {
        let mut r = room(now(Place::Match), 4);
        let bpm = songs().iter().find(|s| s.id == r.on()[0]).unwrap().bpm;
        r.tick(turn_of(LONG, bpm) - early);
        r.p.skip(r.time);
        r.tick(2.0);
        r.p.toggle(r.time);
        r.tick(1.0);
        assert!(r.p.desk.plays().is_empty() && !r.p.playing().unwrap().on, "paused: {early}");
        r.p.toggle(r.time);
        r.tick(5.0);
        assert_eq!(r.p.desk.plays().len(), 1, "{early}");
        assert_eq!(r.on().len(), 1, "{early}");
    }
}

#[test]
fn a_quick_trip_finds_the_menu_song_where_it_was() {
    let mut r = room(now(Place::Menu), 2);
    let menu = r.on()[0].to_owned();
    assert!(songs().iter().any(|s| s.id == menu && s.menu()));
    r.tick(30.0);
    r.is(|n| n.place = None);
    assert!(r.on().is_empty() && r.p.desk.log.contains(&format!("-{menu} 1.4")));
    r.tick(5.0);
    assert!(r.p.desk.plays().is_empty(), "silence while the match is read");
    r.is(|n| n.place = Some(Place::Match));
    assert!(songs().iter().any(|s| s.id == r.on()[0] && !s.menu()));
    r.tick(10.0);
    r.is(|n| n.place = Some(Place::Menu));
    r.tick(0.1);
    assert_eq!(r.on(), [&menu]);
    let at = r.p.desk.decks.iter().find(|d| d.goal == 1.0).unwrap().clock;
    assert!((at - 30.0).abs() < 0.5, "{at}");
}

#[test]
fn the_song_goes_before_the_winner_is_shown_and_the_next_waits_for_the_tune() {
    let mut r = room(now(Place::Match), 3);
    let first = r.on()[0].to_owned();
    r.tick(20.0);
    r.is(|n| n.place = Some(Place::End));
    r.tick(1.5);
    assert!(r.p.desk.plays().is_empty());
    r.is(|n| (n.place, n.hold) = (Some(Place::After), true));
    r.tick(0.5);
    assert!(r.on().is_empty());
    r.is(|n| n.hold = false);
    r.tick(0.5);
    assert!(r.on().len() == 1 && r.on()[0] != first);
}

#[test]
fn a_match_gets_no_more_than_leaves_steps_to_be_heard() {
    // The volume of everything is 0.7 at first.
    let r = room(Now { volume: 0.7 * Wishes::default().volume, ..now(Place::Match) }, 1);
    assert!(r.p.desk.level > 0.0 && r.p.desk.level <= 0.15 + 1e-6, "{}", r.p.desk.level);
}

#[test]
fn off_or_silent_or_not_in_matches_nothing_is_read() {
    let quiet: [fn(&mut Now); 7] = [
        |n| n.mode = Mode::Off,
        |n| n.volume = 0.0,
        |n| (n.mode, n.place) = (Mode::Menu, Some(Place::Match)),
        |n| (n.place, n.map) = (Some(Place::Match), "backrooms".into()),
        |n| n.place = None,
        |n| n.hidden = true,
        |n| n.hold = true,
    ];
    for (k, change) in quiet.into_iter().enumerate() {
        let mut is = now(Place::Menu);
        change(&mut is);
        let mut r = room(is, 1);
        r.tick(5.0);
        assert!(r.p.desk.loads.is_empty(), "{k}");
    }
}

#[test]
fn a_song_that_is_not_there_is_passed_over_and_with_none_there_is_silence() {
    let mut r = room(now(Place::Match), 5);
    let first = r.on()[0].to_owned();
    for _ in 0..40 {
        for deck in r.p.desk.decks.iter_mut().filter(|d| d.plays) {
            deck.failed = true;
        }
        r.tick(0.1);
        assert!(r.on().is_empty() || r.on()[0] != first);
        r.tick(0.1);
    }
    assert!(r.p.desk.loads.len() <= 10, "none is asked for twice");
    assert!(r.p.playing().is_none_or(|p| !p.on));
}

// ── Win and lose ────────────────────────────────────────────────────────────

#[test]
fn who_hears_what() {
    let m = Result { won: false, place: 5, people: 8, sides: false, seconds: 300.0 };
    let is = [
        (Result { won: true, place: 1, ..m }, Some(Verdict::Win)),
        (Result { place: 2, ..m }, Some(Verdict::Bright)),
        (Result { place: 3, ..m }, Some(Verdict::Bright)),
        (Result { place: 4, ..m }, Some(Verdict::Lose)),
        (Result { place: 2, people: 2, ..m }, Some(Verdict::Lose)),
        (Result { place: 2, sides: true, ..m }, Some(Verdict::Lose)),
        (Result { won: true, place: 6, sides: true, ..m }, Some(Verdict::Win)),
        (Result { won: true, seconds: 44.0, ..m }, None),
        (Result { won: true, people: 1, ..m }, None),
    ];
    for (result, heard) in is {
        assert_eq!(tune_for(result), heard, "{result:?}");
    }
}

#[derive(Default)]
struct NoBell {
    got: HashSet<String>,
    /// What was started, from where, and its level; below 0: stopped.
    rung: Vec<(String, f32, f32)>,
}

impl Bell for NoBell {
    fn get(&mut self, id: &str) -> Option<f32> {
        (!self.got.insert(id.into())).then_some(8.0)
    }

    fn forget(&mut self, _: &str) {}

    fn start(&mut self, id: &str, from: f32, gain: f32) -> Option<Tag> {
        self.rung.push((id.into(), from, gain));
        Some(Tag(self.rung.len() as u32 - 1))
    }

    fn level(&mut self, Tag(i): Tag, share: f32, _: f32) {
        self.rung[i as usize].2 = share;
    }
}

#[test]
fn a_tune_by_chance_and_never_the_same_twice_running() {
    let (all, now) = (book().tunes, now(Place::Match));
    let (mut last, mut heard) = (Vec::new(), [Vec::new(), Vec::new()]);
    for k in 0..60 {
        // Another visit every time.
        let (mut t, mut bell) = (Tunes::new(all.clone(), &last, Dice::new(k * 7919 + 3)), NoBell::default());
        assert!(!t.play(&mut bell, Verdict::Win, &now, 0.0), "not read: the sting has to do");
        t.fetch(&mut bell, &now);
        for (kind, verdict) in [Verdict::Win, Verdict::Lose].into_iter().enumerate() {
            assert!(t.play(&mut bell, verdict, &now, 0.0));
            heard[kind].push(bell.rung.last().unwrap().0.clone());
        }
        last = t.last.clone();
    }
    for (kind, name) in ["win", "lose"].into_iter().enumerate() {
        assert!(heard[kind].windows(2).all(|w| w[0] != w[1]), "{:?}", heard[kind]);
        let some: HashSet<_> = heard[kind].iter().collect();
        assert_eq!(some.len(), all.iter().filter(|t| t.place == name).count());
        assert!(some.iter().all(|id| all.iter().any(|t| t.id == **id && t.place == name)));
    }
}

#[test]
fn a_tune_goes_under_a_voice_and_stays_behind_with_its_match() {
    let (all, mut is) = (book().tunes, now(Place::Match));
    let (mut t, mut bell) = (Tunes::new(all.clone(), &[], Dice::new(1)), NoBell::default());
    t.fetch(&mut bell, &is);
    assert!(t.play(&mut bell, Verdict::Bright, &is, 10.0));
    let tune = all.iter().find(|x| x.id == bell.rung[0].0).unwrap();
    assert_eq!(Some(bell.rung[0].1), tune.turn, "second and third hear the end of a win");
    assert!(all.iter().all(|t| (t.place == "win") == t.turn.is_some()));
    (is.place, is.quiet) = (Some(Place::After), 0.25);
    t.level(&mut bell, &is);
    assert!(bell.rung[0].2 == 0.25 && t.busy(11.0) && !t.busy(18.0));
    is.place = Some(Place::Match);
    t.level(&mut bell, &is);
    assert!(bell.rung[0].2 == 0.0 && !t.busy(11.0));
}

#[test]
fn switched_off_or_no_music_in_matches_and_no_tune_is_read() {
    let off: [fn(&mut Now); 4] =
        [|n| n.tunes = 0.0, |n| n.mode = Mode::Off, |n| n.mode = Mode::Menu, |n| n.volume = 0.0];
    for change in off {
        let (mut is, mut bell) = (now(Place::Match), NoBell::default());
        change(&mut is);
        let mut t = Tunes::new(book().tunes, &[], Dice::new(1));
        t.fetch(&mut bell, &is);
        assert!(bell.got.is_empty() && !t.play(&mut bell, Verdict::Win, &is, 0.0));
    }
}
