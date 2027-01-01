//! The end of a match from start to finish: the final kill and the winner, then the play of the game:
//! their portrait, the play, its last picture. Everybody in the room gets the same play from the
//! server, and each client films it from its own recording. `EndCinematic` of `replay-cinematic.ts`:
//! the order and the clock. What is drawn, said and heard is up to whoever steps it.

use crate::Actor;
use crate::camera::lead_in;
use crate::film::{Film, Happened, Set, Side};
use crate::pick::{GOOD, play_score};
use crate::program::*;
use crate::recorder::{Clip, Ending, Named, Recorder};

/// A press this soon after a part began is left over from playing.
const GRACE: f64 = 0.8;
/// The words of a portrait come in for so long, and go before the cut.
const ENTER: f64 = 0.4;
pub const LEAVE: f64 = 0.2;
/// A run-in is at least this long, however late the first victim comes into view.
const LEAST_LEAD: f64 = 0.55;
const LEAST_FINAL_LEAD: f64 = 0.9;
/// The last picture stays until the results cover it.
const HOLD: f64 = 0.5;
/// A portrait comes down over the picture before it, which stands still until it is covered.
const COVERED: f64 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Final,
    Winner,
    Intro,
    Play,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beat {
    Enter,
    Hold,
    Leave,
}

/// How the match ended.
pub struct Start<K> {
    /// None: nobody is known to have won.
    pub winner: Option<K>,
    /// The server's choice of the play. None: there is no server, or it says nothing of that, and the
    /// same is done here.
    pub named: Option<Named<K>>,
    pub by_kill: bool,
    /// On a hill: whoever won it.
    pub hill: Option<Vec<K>>,
    /// Seconds of the live picture first, while the last moments arrive.
    pub tail: f64,
}

/// For whoever shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue<K> {
    /// Another picture, at once: nothing of the last one may stay, no beam and no piece.
    Cut(Part, K),
    /// It is to be said who won: with their portrait, or when that is skipped or never comes.
    Result,
    /// The last picture is there, and the results may come up over it.
    Done,
}

pub struct Finish<K> {
    start: Start<K>,
    parts: Vec<(Part, Clip<K>, K)>,
    /// None: the picture is still the live one.
    at: Option<usize>,
    film: Option<Film<K>>,
    /// The film before this portrait, as long as something of it is to be seen.
    under: Option<Film<K>>,
    /// The portrait right before this part.
    before: Option<(Part, K)>,
    /// Seconds into this part, and how long it is.
    t: f64,
    total: f64,
    /// For the play itself, if the break is short.
    budget: f64,
    told: bool,
    /// Seconds the last picture stays.
    held: Option<f64>,
}

impl<K: Actor> Finish<K> {
    /// None when there is nothing to show: nobody was hit.
    pub fn new(start: Start<K>, recorder: &Recorder<K>) -> Option<Finish<K>> {
        let some = !recorder.tape.kills.is_empty() && !recorder.tape.frames.is_empty();
        some.then(|| Finish {
            start,
            parts: Vec::new(),
            at: None,
            film: None,
            under: None,
            before: None,
            t: 0.0,
            total: 0.0,
            budget: PLAY,
            told: false,
            held: None,
        })
    }

    /// The match is over but the picture is still the live one.
    pub fn in_tail(&self) -> bool {
        self.at.is_none()
    }

    /// The last picture only waits for the results.
    pub fn held(&self) -> bool {
        self.held.is_some()
    }

    /// It is over, its last picture included.
    pub fn over(&self) -> bool {
        self.held.is_some_and(|left| left <= 0.0)
    }

    /// What is on, and whose it is.
    pub fn part(&self) -> Option<(Part, K)> {
        self.parts.get(self.at?).map(|(part, _, star)| (*part, *star))
    }

    /// The kills that are shown in it.
    pub fn clip(&self) -> Option<&Clip<K>> {
        self.parts.get(self.at?).map(|(_, clip, _)| clip)
    }

    pub fn film(&self) -> Option<&Film<K>> {
        self.film.as_ref()
    }

    /// What there is to be seen of the match: the film, or the last picture of the one before while a
    /// portrait comes down over it.
    pub fn picture(&self) -> Option<&Film<K>> {
        self.film.as_ref().or(self.under.as_ref())
    }

    /// The portrait that was there right before this part: it goes, or the next one covers it.
    pub fn before(&self) -> Option<(Part, K)> {
        self.before
    }

    /// Seconds left of this part, and all of it.
    pub fn clock(&self) -> (f64, f64) {
        let left = self.film.as_ref().map_or(self.total - self.t, |f| f.remaining());
        (left.max(0.0), self.total)
    }

    pub fn beat(&self) -> Beat {
        let (left, _) = self.clock();
        match &self.film {
            Some(film) if film.frozen() && self.part().is_some_and(|p| p.0 == Part::Final) => Beat::Leave,
            None if self.t < ENTER => Beat::Enter,
            None if left <= LEAVE => Beat::Leave,
            _ => Beat::Hold,
        }
    }

    /// One frame on. `left`: seconds of the break between two matches, if there is one.
    pub fn step(
        &mut self,
        dt: f64,
        left: Option<f64>,
        recorder: &Recorder<K>,
        set: Set,
        happened: &mut Vec<Happened<K>>,
    ) -> Vec<Cue<K>> {
        let mut cues = Vec::new();
        if let Some(held) = &mut self.held {
            *held -= dt;
        } else if self.in_tail() {
            self.start.tail -= dt;
            if self.start.tail <= 0.0 {
                self.plan(left, recorder);
                self.go(0, recorder, set, &mut cues);
            }
        } else {
            self.t += dt;
            if self.t >= COVERED {
                self.under = None;
            }
            let done = match &mut self.film {
                Some(film) => {
                    film.step(dt, &recorder.tape, set, happened);
                    film.done()
                }
                None => self.t >= self.total,
            };
            if done {
                self.go(self.at.map_or(0, |i| i + 1), recorder, set, &mut cues);
            }
        }
        cues
    }

    /// One press skips what is on: the final kill and its winner, or the whole play of the game.
    pub fn skip(&mut self, recorder: &Recorder<K>, set: Set) -> Vec<Cue<K>> {
        let mut cues = Vec::new();
        let Some(at) = self.at.filter(|_| self.held.is_none() && self.t >= GRACE) else { return cues };
        self.tell(&mut cues);
        let play = (at + 1..self.parts.len()).find(|i| self.parts[*i].0 == Part::Intro);
        self.go(play.unwrap_or(self.parts.len()), recorder, set, &mut cues);
        cues
    }

    /// Who is about to be seen in it or spoken of, so that their pictures can be ready.
    pub fn wanted(&self, recorder: &Recorder<K>) -> Vec<K> {
        let clips = [recorder.finale(), self.play(recorder)];
        let mut all: Vec<K> = clips.iter().flatten().flat_map(|c| c.kills.iter().map(|k| k.victim)).collect();
        all.extend(self.start.winner);
        all.extend(clips.iter().flatten().map(|c| c.star));
        all.sort();
        all.dedup();
        all
    }

    /// Whoever won, if anybody is known to have.
    pub fn winner(&self) -> Option<K> {
        self.start.winner
    }

    /// Whose play it will be, as far as one can know.
    pub fn star(&self, recorder: &Recorder<K>) -> Option<K> {
        if self.in_tail() {
            return self.play(recorder).map(|c| c.star);
        }
        self.parts.iter().find(|p| p.0 == Part::Intro).map(|p| p.2)
    }

    fn play(&self, recorder: &Recorder<K>) -> Option<Clip<K>> {
        let won = |who: K| self.start.hill.as_ref().is_some_and(|w| w.contains(&who));
        let ending = match (&self.start.hill, self.start.by_kill) {
            (Some(_), _) => Ending::Hill(&won),
            (None, true) => Ending::Kill,
            (None, false) => Ending::Time,
        };
        // One that we never saw, because we joined after it, leaves us with the final kill only.
        recorder.play(self.start.named.as_ref(), ending)
    }

    fn plan(&mut self, left: Option<f64>, recorder: &Recorder<K>) {
        let left = left.map_or(REPLAYS, |left| left - RESULTS);
        let (finale, play) = (recorder.finale(), self.play(recorder));
        let winner = self.start.winner;
        let last = finale.as_ref().map_or(0.0, |_| FINAL - if winner.is_some() { 0.0 } else { WINNER });
        let budget = PLAY.min(left - last - INTRO - OUTRO);
        if let Some(clip) = finale.filter(|_| left > last) {
            self.parts.extend(winner.map(|w| (Part::Winner, clip.clone(), w)));
            self.parts.insert(0, (Part::Final, clip.clone(), clip.star));
        }
        if let Some(clip) = play.filter(|_| budget >= 2.0) {
            self.parts.push((Part::Intro, clip.clone(), clip.star));
            self.parts.push((Part::Play, clip.clone(), clip.star));
        }
        self.budget = budget;
    }

    fn tell(&mut self, cues: &mut Vec<Cue<K>>) {
        if !self.told && self.start.winner.is_some() {
            self.told = true;
            cues.push(Cue::Result);
        }
    }

    fn go(&mut self, to: usize, recorder: &Recorder<K>, set: Set, cues: &mut Vec<Cue<K>>) {
        let Some((part, clip, star)) = self.parts.get(to) else {
            self.tell(cues);
            self.at = Some(to.saturating_sub(1).min(self.parts.len()));
            self.held = Some(HOLD);
            cues.push(Cue::Done);
            return;
        };
        let (part, star) = (*part, *star);
        let film = match part {
            Part::Final | Part::Play => Some(self.film_of(part, clip, recorder, set)),
            Part::Winner | Part::Intro => None,
        };
        self.before = self.part().filter(|p| matches!(p.0, Part::Winner | Part::Intro));
        let was = std::mem::replace(&mut self.film, film);
        self.under = was.filter(|_| self.film.is_none());
        (self.at, self.t) = (Some(to), 0.0);
        self.total = match part {
            Part::Winner => WINNER,
            Part::Intro => INTRO,
            Part::Final | Part::Play => self.film.as_ref().map_or(0.0, Film::total),
        };
        if part != Part::Final {
            self.tell(cues);
        }
        cues.push(Cue::Cut(part, star));
    }

    fn film_of(&self, part: Part, clip: &Clip<K>, recorder: &Recorder<K>, set: Set) -> Film<K> {
        let finale = part == Part::Final;
        let times: Vec<f64> = clip.kills.iter().map(|k| k.t).collect();
        let first = times[0];
        let good = times.len() > 1 || play_score(&clip.kills) >= GOOD;
        let (most, least) = match finale {
            true => (FINAL_RUN_IN, LEAST_FINAL_LEAD),
            false => (if good { LEAD } else { ORDINARY_LEAD }, LEAST_LEAD),
        };
        let track = |who: K| recorder.track(who, first, most + 0.1);
        let tracks = [track(clip.star), track(clip.kills[0].victim)];
        let lead = lead_in(set.boxes, [&tracks[0], &tracks[1]], first, (least, most));
        let from = recorder.from(first, clip.star).max(lead);
        let side = if finale { Side::Victim } else { Side::Shoulder };
        Film::new(clip, &recorder.tape, set, Some(side), |outside| match finale {
            true => final_program(first, from, outside),
            false => play_program(&times, from, good, outside, self.budget),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recorder::{Kill, Pose};

    /// Two who stand there; the first hits the second at these seconds.
    fn match_with(kills: &[f64]) -> Recorder<u8> {
        let mut r = Recorder::new(0);
        let pose = |x| Pose { at: [x, 0.0, 0.0], visible: true, ..Pose::default() };
        let mut due = kills.iter().peekable();
        for i in 1..1200 {
            r.tick(1.0 / 60.0, |poses| poses.extend([(0, pose(0.0)), (1, pose(20.0))]));
            if due.next_if(|t| **t <= f64::from(i) / 60.0).is_some() {
                r.shot(0, [0.0; 3], [20.0, 1.0, 0.0], 0.0);
                let kill = Kill {
                    t: 0.0,
                    killer: 0,
                    victim: 1,
                    headshot: false,
                    server: None,
                    hit: None,
                    shot: None,
                    streak_ended: 0,
                    last: false,
                    hill: None,
                };
                r.kill(kill, 0.0);
            }
        }
        r
    }

    const SET: Set = Set { boxes: &[], doors: &[], calm: false };

    fn start(winner: Option<u8>) -> Start<u8> {
        Start { winner, named: None, by_kill: true, hill: None, tail: 0.5 }
    }

    /// What comes, and at which second. `press`: then somebody has seen enough.
    fn shown(r: &Recorder<u8>, winner: Option<u8>, mut left: Option<f64>, press: f64) -> (Vec<Cue<u8>>, f64) {
        let mut finish = Finish::new(start(winner), r).expect("somebody was hit");
        let (mut all, mut t, dt) = (Vec::new(), 0.0, 1.0 / 60.0);
        while !finish.over() && t < 60.0 {
            all.extend(finish.step(dt, left, r, SET, &mut Vec::new()));
            if t < press && t + dt >= press {
                all.extend(finish.skip(r, SET));
            }
            t += dt;
            left = left.map(|l| l - dt);
        }
        (all, t)
    }

    #[test]
    fn the_last_kill_the_winner_and_the_play() {
        let r = match_with(&[14.0, 16.0, 19.0]);
        let (cues, took) = shown(&r, Some(0), None, 99.0);
        let cut = |part| Cue::Cut(part, 0);
        let rest = [cut(Part::Winner), cut(Part::Intro), cut(Part::Play), Cue::Done];
        assert_eq!(cues, [&[cut(Part::Final), Cue::Result][..], &rest].concat());
        assert!(took < 0.5 + REPLAYS + HOLD, "the break is made for it: {took}");
        // Nobody is known to have won.
        let (cues, _) = shown(&r, None, None, 99.0);
        assert_eq!(cues, [cut(Part::Final), cut(Part::Intro), cut(Part::Play), Cue::Done]);
    }

    #[test]
    fn a_portrait_comes_down_over_the_picture_before_it() {
        let r = match_with(&[14.0, 19.0]);
        let mut finish = Finish::new(start(Some(0)), &r).expect("somebody was hit");
        let (mut seen, dt) = (Vec::new(), 1.0 / 60.0);
        while !finish.over() {
            finish.step(dt, None, &r, SET, &mut Vec::new());
            let Some((part, _)) = finish.part() else { continue };
            let now = (part, finish.picture().is_some(), finish.before().map(|b| b.0));
            if seen.last() != Some(&now) {
                seen.push(now);
            }
        }
        let (won, title) = (Some(Part::Winner), Some(Part::Intro));
        let all = [
            (Part::Final, true, None),
            (Part::Winner, true, None),
            (Part::Winner, false, None),
            (Part::Intro, false, won),
            (Part::Play, true, title),
        ];
        assert_eq!(seen, all);
    }

    #[test]
    fn a_press_goes_on_to_the_play_and_the_next_one_to_the_end() {
        let r = match_with(&[14.0, 19.0]);
        let (cues, _) = shown(&r, Some(0), None, 1.0);
        assert_eq!(cues[..1], [Cue::Cut(Part::Final, 0)], "so soon it is left over from playing");
        assert!(cues.contains(&Cue::Cut(Part::Winner, 0)));
        let (cues, _) = shown(&r, Some(0), None, 1.6);
        assert_eq!(cues[..3], [Cue::Cut(Part::Final, 0), Cue::Result, Cue::Cut(Part::Intro, 0)]);
        let (cues, _) = shown(&r, Some(0), None, 8.0);
        assert_eq!(cues.last(), Some(&Cue::Done));
        assert!(!cues.contains(&Cue::Cut(Part::Play, 0)) || cues.len() == 6);
    }

    #[test]
    fn a_short_break_shows_less_and_the_results_have_their_time() {
        let r = match_with(&[14.0, 19.0]);
        let (cues, took) = shown(&r, Some(0), Some(14.0), 99.0);
        assert_eq!(cues, [Cue::Cut(Part::Final, 0), Cue::Result, Cue::Cut(Part::Winner, 0), Cue::Done]);
        assert!(took <= 14.0 - RESULTS + HOLD + 0.1, "{took}");
        let (cues, _) = shown(&r, Some(0), Some(9.0), 99.0);
        assert_eq!(cues, [Cue::Result, Cue::Done]);
        assert!(Finish::new(start(Some(0)), &Recorder::new(0)).is_none());
    }
}
