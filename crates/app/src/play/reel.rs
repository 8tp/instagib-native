//! The match once more: what is written down of it, the flight to whoever got us, and the replays at
//! its end. `crates/replay` knows how all that goes; here it gets a match, and the match shows it.
//!
//! Through somebody's eyes they are [`Who::Me`], for the gun on the screen is theirs then, and we are
//! whoever they were. [`Game::real`] turns both round.

use ig_net::message::{OnHill, Place, PlayPick, ShotFacts};
use ig_replay::chase::{Fall, HIT, KillerCam, Quarry, aside};
use ig_replay::film::Set;
use ig_replay::finish::{Beat, Cue, Finish, Part, Start};
use ig_replay::pick::{Facts, facts};
use ig_replay::program::INTRO;
use ig_replay::recorder::{Kill, Named, Pose};
use ig_replay::{Film, Happened};
use ig_sim::constants::{EYE_HEIGHT, RAIL_COOLDOWN};
use ig_sim::hill::HillKill;
use ig_sim::{Vec3, floor_under, nearest_wall};

use super::{Game, Hill, News, Person, Who, along, sub};
use crate::show::Flight;
use crate::show::opening::Own;

/// Seconds of the live picture after the end, while the last moments arrive.
const TAIL: f64 = 0.3;
const MOST_TAIL: f64 = 0.6;
/// So long after the last shot is still written down.
const TAIL_WRITTEN: f64 = 0.04;
/// The announcer is done so long before the cut.
const CLEAR: f64 = 0.15;
/// For judging a shot.
const TRACK: f64 = 0.4;

/// The player's own choices that a camera has to know.
#[derive(Clone, Copy, Debug)]
pub struct Sight {
    /// Degrees, up and down.
    pub fov: f64,
    pub calm: bool,
    /// How many times wider than high the picture is.
    pub aspect: f64,
}

impl Default for Sight {
    fn default() -> Sight {
        Sight { fov: 75.0, calm: false, aspect: 16.0 / 9.0 }
    }
}

/// A camera that is in nobody's head. Angles in radians, the field of view in degrees.
#[derive(Clone, Copy, Debug)]
pub struct Lens {
    pub eye: Vec3,
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
    pub fov: f64,
}

/// What is heard of a flight or a film, by the names `Ears` has for it.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    /// The camera leaves for whoever got us, and is there after so many seconds.
    Zoom(f32),
    /// A film at this speed, which comes in within so many seconds.
    Begin(f32, f32),
    /// Whose play it is comes up, and the announcer has so many seconds.
    Title(f32),
    Shot {
        from: Vec3,
        star: bool,
        struck: Option<Vec3>,
    },
    Kill {
        by: Who,
        at: Vec3,
        headshot: bool,
        star: bool,
        chain: u32,
        says: bool,
    },
    End(f32),
}

/// What the page says about the replay that is on.
#[derive(Clone, Debug)]
pub struct Showing {
    pub part: Part,
    pub beat: Beat,
    pub star: Who,
    /// Seconds left of it, and all of it.
    pub left: f64,
    pub total: f64,
    /// The picture has left their eyes.
    pub outside: bool,
    /// Who falls in it, in order, and how many have.
    pub targets: Vec<Who>,
    pub hit: usize,
    /// Seconds since the last of them, how many in a row that was, and whether it was the head.
    pub since: f64,
    pub chain: u32,
    pub headshot: bool,
    /// The play of the game has the opening of whoever it belongs to, or had it.
    pub own: Option<Own>,
    /// The portrait that goes, or that this one covers.
    pub before: Option<(Part, Who)>,
}

/// Somebody stands alone over the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stands {
    /// They have won, or else it is their play that comes.
    pub won: bool,
    /// Seconds into it, and all of it.
    pub since: f64,
    pub lasts: f64,
}

pub(super) struct Reel {
    finish: Finish<Who>,
    happened: Vec<Happened<Who>>,
    /// It has been said who won.
    won: bool,
    hit: usize,
    since: f64,
    chain: u32,
    headshot: bool,
    /// Whose eyes we look through, if they are somebody else's.
    eyes: Option<Who>,
    slow: bool,
    /// Whose play it will be, their own opening once that can be shown, and whether it was.
    star: Option<Who>,
    own: Option<Own>,
    opened: bool,
    /// What is in the air goes as soon as the picture before this part is covered.
    clears: bool,
}

/// The flight to whoever got us.
pub(super) struct Chase {
    cam: KillerCam,
    /// Seconds. None before the first picture.
    since: Option<f64>,
    /// Where they stood when they fired, if we may not see where they are now, or they are gone.
    stands: Option<Person>,
}

/// How the hill stood from some moment of the tape on, in its seconds.
pub(super) struct HillThen {
    from: f64,
    now: Place,
    next: Option<Place>,
    moves: f64,
    by: Option<Who>,
    vs: Option<Who>,
    team: Option<u8>,
    contested: bool,
}

impl HillThen {
    fn of(hill: &Hill, from: f64) -> HillThen {
        let &Hill { now, next, moves_in, by, vs, team, contested } = hill;
        HillThen { from, now: now.clone(), next: next.cloned(), moves: from + moves_in, by, vs, team, contested }
    }

    fn still(&self, hill: &Hill, at: f64) -> bool {
        let places = self.now == *hill.now && self.next.as_ref() == hill.next;
        let whose = (self.by, self.vs, self.team, self.contested) == (hill.by, hill.vs, hill.team, hill.contested);
        places && whose && (self.moves - at - hill.moves_in).abs() < 0.5
    }
}

fn eye_of(feet: Vec3) -> Vec3 {
    [feet[0], feet[1] + EYE_HEIGHT, feet[2]]
}

pub(super) fn told_facts(s: ShotFacts) -> Facts {
    let ShotFacts { dist, speed, air, victim_speed, victim_air, flick } = s;
    Facts { dist, speed, air, victim_speed, victim_air, flick }
}

pub(super) fn told_hill(h: OnHill) -> Option<HillKill> {
    match h {
        OnHill::Clear => Some(HillKill::Clear),
        OnHill::Hold => Some(HillKill::Hold),
        OnHill::Other => None,
    }
}

impl Game {
    /// Whoever is called `who` while we look through somebody's eyes, and the other way round.
    pub(crate) fn real(&self, who: Who) -> Who {
        match self.reel.as_ref().and_then(|r| r.eyes) {
            Some(star) if who == Who::Me => star,
            Some(star) if who == star => Who::Me,
            _ => who,
        }
    }

    /// The replays have the picture, or will in a moment.
    pub fn filming(&self) -> bool {
        self.reel.is_some()
    }

    /// A film is on: how far it is, in seconds, and who it is about, as [`Game::people`] has them. Through
    /// their eyes that is [`Who::Me`], who is not among those.
    pub fn film(&self) -> Option<(f64, Who)> {
        let finish = self.reel.as_ref().map(|r| &r.finish).filter(|f| !f.in_tail())?;
        finish.film().map(|f| (f.now(), self.real(f.star)))
    }

    /// Whose play will be shown, until it is.
    pub fn opener(&self) -> Option<Who> {
        let reel = self.reel.as_ref().filter(|r| !r.finish.held())?;
        let before = matches!(reel.finish.part(), None | Some((Part::Final | Part::Winner, _)));
        reel.star.filter(|_| before).map(|star| self.real(star))
    }

    /// Their own opening can be shown from now on, or cannot.
    pub fn open_with(&mut self, own: Option<Own>) {
        if let Some(reel) = &mut self.reel {
            reel.own = own;
        }
    }

    /// Somebody's own opening is on, and for how long. Nothing else is to be seen.
    pub fn opening(&self) -> Option<(Own, f64)> {
        let reel = self.reel.as_ref().filter(|r| r.opened && !r.finish.held())?;
        let (left, total) = reel.finish.clock();
        let on = reel.finish.part().is_some_and(|p| p.0 == Part::Intro);
        reel.own.filter(|_| on).map(|own| (own, total - left))
    }

    /// Everybody the replays are about, as they really are. Empty without any.
    pub fn cast(&self) -> Vec<Who> {
        self.reel.as_ref().map_or_else(Vec::new, |r| r.finish.wanted(&self.tape))
    }

    /// Who will stand alone over the window in the course of the replays: whoever won, and whose play it is.
    pub fn portrayed(&self) -> [Option<Who>; 2] {
        let Some(reel) = &self.reel else { return [None; 2] };
        [reel.finish.winner(), reel.star].map(|who| who.map(|who| self.real(who)))
    }

    /// And who does now.
    pub fn stands(&self) -> Option<Stands> {
        let reel = self.reel.as_ref()?;
        let won = match reel.finish.part()?.0 {
            Part::Winner => true,
            Part::Intro if !reel.opened => false,
            _ => return None,
        };
        let (left, lasts) = reel.finish.clock();
        Some(Stands { won, since: lasts - left, lasts })
    }

    /// Their picture covers all there would be to see of the match.
    pub fn covered(&self) -> bool {
        self.stands().is_some() && self.reel.as_ref().is_some_and(|r| r.finish.picture().is_none())
    }

    /// There was one, and what it opened is on.
    pub fn opened(&self) -> bool {
        let reel = self.reel.as_ref().filter(|r| r.opened && !r.finish.held());
        reel.and_then(|r| r.finish.part()).is_some_and(|p| p.0 == Part::Play)
    }

    /// Of the replays: there is a film on, and we are in its star's head.
    pub(super) fn in_eyes(&self) -> Option<bool> {
        let finish = &self.reel.as_ref()?.finish;
        (!finish.in_tail()).then(|| finish.picture().is_some_and(|f| !f.outside()))
    }

    /// Milliseconds since the match went live, of the moment that is on the screen: a film has its own.
    pub fn seen_ms(&self) -> f64 {
        let film = self.reel.as_ref().filter(|r| !r.finish.in_tail()).and_then(|r| r.finish.picture());
        film.map_or_else(|| self.match_ms(), |f| self.tape_from + f.now() * 1000.0)
    }

    /// The hill as it is on the screen: in a film as it was then, and none once the match is over.
    pub fn hill_seen(&self) -> Option<Hill<'_>> {
        let Some(film) = self.reel.as_ref().filter(|r| !r.finish.in_tail()).and_then(|r| r.finish.picture()) else {
            return self.hill().filter(|_| self.vote.is_none());
        };
        let h = self.hills.iter().rev().find(|h| h.from <= film.now())?;
        let real = |who: Option<Who>| who.map(|who| self.real(who));
        let HillThen { now, next, moves, by, vs, team, contested, .. } = h;
        let (by, vs, next, moves_in) = (real(*by), real(*vs), next.as_ref(), moves - film.now());
        Some(Hill { now, next, moves_in, by, vs, team: *team, contested: *contested })
    }

    /// How fast what is in the air goes: slower where the film is.
    pub fn pace(&self) -> f64 {
        let Some(reel) = &self.reel else { return 1.0 };
        match (reel.finish.film(), reel.finish.picture()) {
            (Some(film), _) => film.effects(),
            (None, Some(_)) => 0.0,
            (None, None) => 1.0,
        }
    }

    /// Where the camera is, if it is in nobody's head.
    pub fn lens(&self) -> Option<Lens> {
        if let Some(reel) = &self.reel {
            let film = reel.finish.picture().filter(|f| f.outside())?;
            let (l, fov) = (film.lens, film.lens.fov.unwrap_or(self.sight.fov));
            return Some(Lens { eye: l.at, yaw: l.yaw, pitch: l.pitch, roll: 0.0, fov });
        }
        let Some(chase) = self.chase.as_ref().filter(|_| self.death.is_some()) else { return self.taunt_lens() };
        let cam = &chase.cam;
        // They stand a little right of the middle: what is said about them is on the left.
        let yaw = cam.yaw + aside(cam.fov, self.sight.aspect, cam.closeness());
        Some(Lens { eye: cam.at, yaw, pitch: cam.pitch, roll: cam.roll, fov: cam.fov })
    }

    /// How far the flight to whoever got us is, if there is one: the picture goes with it.
    pub fn flight(&self) -> Option<Flight> {
        let (death, chase) = (self.death?, self.chase.as_ref()?);
        let since = chase.since.unwrap_or(0.0) as f32;
        Some(Flight { since, there: chase.cam.there as f32, left: death.left as f32 })
    }

    /// What is on, for the page over it. None while there is nothing but the live picture.
    pub fn showing(&self) -> Option<Showing> {
        let reel = self.reel.as_ref()?;
        let (part, star) = reel.finish.part()?;
        let (left, total) = reel.finish.clock();
        let clip = reel.finish.clip().filter(|_| reel.finish.film().is_some());
        Some(Showing {
            part,
            beat: reel.finish.beat(),
            star: self.real(star),
            left,
            total,
            outside: reel.finish.film().is_some_and(Film::outside),
            targets: clip.into_iter().flat_map(|c| c.kills.iter().map(|k| self.real(k.victim))).collect(),
            hit: reel.hit,
            since: reel.since,
            chain: reel.chain,
            headshot: reel.headshot,
            own: reel.own.filter(|_| reel.opened),
            before: reel
                .finish
                .before()
                .filter(|b| b.0 == Part::Winner || !reel.opened)
                .map(|(part, who)| (part, self.real(who))),
        })
    }

    /// Everybody as they are drawn now, thirty times a second.
    pub(super) fn write_down(&mut self, dt: f64) {
        let tail = self.line.is_some()
            && self.reel.as_ref().is_some_and(|r| r.finish.in_tail())
            && self.tape.tape.kills.last().is_some_and(|k| self.tape.clock() < k.t + TAIL_WRITTEN);
        let live = self.vote.is_none() && self.countdown() <= 0.0;
        if !self.joined || self.watch.is_some() || self.range.is_some() || !(live || tail) {
            return;
        }
        self.tape.tape.lag = self.line.as_ref().filter(|_| !self.practising()).map_or(0.0, |l| l.ahead());
        let eye = self.eye();
        let us =
            Pose { at: [eye[0], eye[1] - EYE_HEIGHT, eye[2]], yaw: self.me.yaw, pitch: self.me.pitch, visible: true };
        let (there, people) = (self.death.is_none(), &self.people);
        self.tape.tick(dt, |poses| {
            poses.extend(there.then_some((Who::Me, us)));
            poses
                .extend(people.iter().map(|p| (p.who, Pose { at: p.feet, yaw: p.yaw, pitch: p.pitch, visible: true })));
        });
        let at = self.tape.clock();
        self.tape_from = self.match_ms() - at * 1000.0;
        let other = self.hill().filter(|h| !self.hills.last().is_some_and(|last| last.still(h, at)));
        if let Some(then) = other.map(|h| HillThen::of(&h, at)) {
            self.hills.push(then);
        }
    }

    /// A kill that nobody but us knows of: what its shot was is measured here.
    pub(super) fn write_kill(&mut self, killer: Who, victim: Who, headshot: bool, at: Vec3) {
        let feet = |who: Who| match who {
            Who::Bot(i) => self.bots().get(i).map(|b| b.brain.pos),
            _ => Some(self.me.pos),
        };
        let t = self.tape.clock();
        let tracks = [killer, victim].map(|who| self.tape.track(who, t, TRACK));
        let from = feet(killer).unwrap_or(at);
        let shot = Some(facts(&self.world.arena.boxes, t, [from, at], [&tracks[0], &tracks[1]]));
        let bot = |who: Who| if let Who::Bot(i) = who { Some(i) } else { None };
        let hill = self.solo.as_ref().and_then(|s| s.on_hill(bot(killer), bot(victim)));
        let kill = Kill { shot, hill, hit: Some(at), ..plain_kill(killer, victim, headshot) };
        self.tape.kill(kill, 0.0);
    }

    /// We fell. The camera sets out from our eyes as they are now. `hit`: our feet where they saw us.
    pub(super) fn set_out(&mut self, by: Who, hit: Option<Vec3>) {
        let eye = self.eye();
        let them = self.people.iter().find(|p| p.who == by).copied();
        let (stood, fired) = (them.map(|p| eye_of(p.feet)), self.tape.last_shot(by).map(|s| s.from));
        let from = if matches!(by, Who::Bot(_)) { stood.or(fired) } else { fired.or(stood) };
        let from = from.filter(|_| by != Who::Me);
        let fall = Fall {
            eye,
            yaw: self.me.yaw,
            pitch: self.me.pitch,
            fov: self.sight.fov,
            from,
            hit: Some(eye_of(hit.unwrap_or(self.me.pos))),
        };
        // In a ranked match it goes to where they fired from: it never tells where they are now.
        let stands = from.filter(|_| self.ranked || them.is_none()).map(|f| self.stand_in(by, f, eye));
        self.chase =
            Some(Chase { cam: KillerCam::new(&self.world.arena.boxes, fall, self.sight.calm), since: None, stands });
    }

    fn stand_in(&self, who: Who, fired: Vec3, at: Vec3) -> Person {
        let foot = [fired[0], fired[1] - EYE_HEIGHT + 0.1, fired[2]];
        let floor = floor_under(foot, [0.1, 1.0, 0.1], 20.0, &self.world.arena.boxes);
        let d = sub(at, fired);
        Person {
            who,
            feet: [fired[0], floor.unwrap_or(foot[1] - 0.1), fired[2]],
            vel: [0.0; 3],
            yaw: (-d[0]).atan2(-d[2]),
            pitch: d[1].atan2(d[0].hypot(d[2])),
            skin: self.skin(who),
            air: 0.0,
            safe: false,
            team: self.side(who).team,
            run: 0.0,
        }
    }

    /// Who is to be seen while we are dead, and the camera one frame on.
    pub(super) fn fly(&mut self, dt: f64) {
        let Some(death) = self.death.filter(|_| self.reel.is_none()) else {
            self.chase = None;
            return;
        };
        let taunting = self.gloats(death.by);
        let Some(chase) = &mut self.chase else { return };
        if let Some(them) = chase.stands {
            if self.ranked {
                self.people.clear();
            }
            self.people.retain(|p| p.who != them.who);
            self.people.push(them);
        }
        let them = self.people.iter().find(|p| p.who == death.by);
        let quarry = them.map(|p| Quarry { feet: p.feet, yaw: p.yaw, alive: true, taunting });
        // The first picture is the moment itself.
        let (was, step) = (chase.since.unwrap_or(-1.0), if chase.since.is_some() { dt } else { 0.0 });
        let now = chase.since.map_or(0.0, |t| t + dt);
        chase.since = Some(now);
        chase.cam.step(step, quarry);
        if was < HIT && now >= HIT {
            self.heard.push(Heard::Zoom((chase.cam.there - HIT) as f32));
        }
    }

    /// Their shots would say where they are, so they are not shown while we look at where they were.
    pub(super) fn keeps_secret(&self, by: Who) -> bool {
        self.ranked && self.watch.is_none() && self.death.is_some_and(|d| d.by == by)
    }

    /// Whose portrait says that a team has won: its best, on every machine the same one. `standings.ts`.
    fn best_of(&self, team: u8) -> Option<Who> {
        let all = crate::board::lines(self).into_iter().filter(|l| l.team == Some(team));
        let first = all.min_by(|a, b| (b.kills, a.deaths, &a.name).cmp(&(a.kills, b.deaths, &b.name)));
        first.map(|l| l.who)
    }

    /// The match is over. True: there is something to show, and who won is said in the course of it.
    pub(super) fn begin_reel(&mut self, winner: Option<Who>, play: Option<PlayPick>, by_kill: bool) -> bool {
        (self.chase, self.reel) = (None, None);
        let winner = self.vote.as_ref().and_then(|v| v.side).map_or(winner, |team| self.best_of(team));
        let (online, clock) = (self.line.is_some(), self.tape.clock());
        let late = self.tape.tape.kills.last().map_or(0.0, |k| k.t + TAIL_WRITTEN + 0.05 - clock);
        let named = play.map(|p| Named { star: self.who(p.star_id), times: p.times });
        let hill = self.solo.as_ref().filter(|s| s.hill.is_some()).and_then(|_| {
            let side = self.side(winner?).team;
            let all = (0..self.bots().len()).map(Who::Bot).chain([Who::Me]);
            Some(all.filter(|w| side.map_or(Some(*w) == winner, |s| self.side(*w).team == Some(s))).collect())
        });
        let start = Start {
            winner,
            by_kill: by_kill || (online && late > -0.5),
            hill,
            tail: if online { late.clamp(TAIL, MOST_TAIL) } else { TAIL },
            named,
        };
        let finish = Finish::new(start, &self.tape);
        self.reel = finish.map(|finish| Reel {
            finish,
            happened: Vec::new(),
            won: self.vote.as_ref().is_some_and(|v| v.won),
            hit: 0,
            since: 0.0,
            chain: 0,
            headshot: false,
            eyes: None,
            slow: false,
            star: None,
            own: None,
            opened: false,
            clears: false,
        });
        if let Some(reel) = &mut self.reel {
            reel.star = reel.finish.star(&self.tape);
        }
        self.reel.is_some()
    }

    /// One press: on to the play, or to the results.
    pub fn skip_reel(&mut self) {
        let Some(mut reel) = self.reel.take() else { return };
        let set = Set { boxes: &self.world.arena.boxes, doors: &self.world.arena.ways, calm: self.sight.calm };
        let cues = reel.finish.skip(&self.tape, set);
        self.reel = Some(reel);
        self.take_cues(cues);
    }

    /// The replays, one frame on. How much of the match that was, where nothing but them is to be seen.
    pub(super) fn run_reel(&mut self, dt: f64) -> Option<f64> {
        let mut reel = self.reel.take()?;
        // Alone the next match waits for us.
        let left = self.line.as_ref().and(self.vote.as_ref()).map(|v| v.left);
        let set = Set { boxes: &self.world.arena.boxes, doors: &self.world.arena.ways, calm: self.sight.calm };
        let tail = reel.finish.in_tail();
        let cues = reel.finish.step(dt, left, &self.tape, set, &mut reel.happened);
        if tail && !reel.finish.in_tail() {
            reel.star = reel.finish.star(&self.tape);
        }
        reel.since += dt;
        if reel.finish.picture().is_none() && std::mem::take(&mut reel.clears) {
            self.cut = true;
            self.tracks.clear();
        }
        let eyes = reel.finish.picture().filter(|f| !f.outside()).map(|f| f.star).filter(|s| *s != Who::Me);
        self.swapped |= std::mem::replace(&mut reel.eyes, eyes) != eyes;
        let (happened, over) = (std::mem::take(&mut reel.happened), reel.finish.over());
        let star = reel.finish.part().map(|p| p.1);
        let slow = reel.finish.film().is_some_and(Film::slow);
        if std::mem::replace(&mut reel.slow, slow) != slow {
            self.heard.push(Heard::Begin(if slow { 0.5 } else { 1.0 }, 0.08));
        }
        self.reel = (!over).then_some(reel);
        self.take_cues(cues);
        for event in happened {
            self.happens(event, star);
        }
        let finish = &self.reel.as_ref()?.finish;
        (!finish.in_tail()).then(|| finish.film().map_or(0.0, |f| f.rate() * dt))
    }

    fn take_cues(&mut self, cues: Vec<Cue<Who>>) {
        for cue in cues {
            let Some(reel) = &mut self.reel else { return };
            match cue {
                Cue::Cut(part, _) => {
                    let comes_in = if part == Part::Final { 0.3 } else { 0.15 };
                    self.heard.push(Heard::Begin(1.0, comes_in));
                    reel.opened |= part == Part::Intro && reel.own.is_some();
                    if part == Part::Intro && !reel.opened {
                        self.heard.push(Heard::Title((INTRO - CLEAR) as f32));
                    }
                    reel.slow = false;
                    (reel.hit, reel.chain, reel.headshot) = (0, 0, false);
                    // (The picture before a portrait stands still until that has come down.)
                    reel.clears = reel.finish.film().is_none() && reel.finish.picture().is_some();
                    if !reel.clears {
                        self.cut = true;
                        self.tracks.clear();
                    }
                }
                Cue::Result => self.news.push(News::Over { won: reel.won }),
                Cue::Done => self.heard.push(Heard::End(0.5)),
            }
        }
    }

    fn happens(&mut self, event: Happened<Who>, star: Option<Who>) {
        match event {
            Happened::Shot { by, from, to, lethal } => {
                self.heard.push(Heard::Shot { from, star: star == Some(by), struck: (!lethal).then_some(to) });
                let d = sub(to, from);
                let far = d.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-6);
                let wall = nearest_wall(from, d.map(|v| v / far), &self.world.walls);
                let normal = wall.filter(|w| (w.0 - far).abs() < 0.2).map(|w| w.1);
                self.news.push(News::Shot { by: self.real(by), from, to, normal });
            }
            Happened::Kill { kill, at, chain } => {
                if let Some(reel) = self.reel.as_mut().filter(|_| star == Some(kill.killer)) {
                    (reel.hit, reel.since, reel.chain) = (reel.hit + 1, 0.0, chain);
                    reel.headshot = kill.headshot;
                }
                let says = self.reel.as_ref().and_then(|r| r.finish.part()).is_some_and(|p| p.0 == Part::Play);
                let (headshot, star) = (kill.headshot, star == Some(kill.killer));
                let [killer, victim] = [kill.killer, kill.victim].map(|w| self.real(w));
                self.heard.push(Heard::Kill { by: killer, at, headshot, star, chain, says });
                let names = [self.name(killer), self.name(victim)];
                let (skins, sides) = ([killer, victim].map(|w| self.skin(w)), [killer, victim].map(|w| self.side(w)));
                self.news.push(News::Kill { killer, victim, names, sides, skins, headshot: kill.headshot, at });
            }
            Happened::Taunt(by) => self.news.push(News::Taunt { by: self.real(by), look: None }),
            Happened::Back(who) => self.news.push(News::Back(self.real(who))),
        }
    }

    /// Everybody in the film, in place of those who are there now.
    pub(super) fn gather_cast(&mut self) {
        self.people.clear();
        let Some(film) = self.reel.as_ref().and_then(|r| r.finish.picture()) else { return };
        let (star, outside) = (film.star, film.outside());
        let shown = film.cast.iter().filter(|m| m.pose.visible && (!m.hidden || m.who == star && !outside));
        let cast: Vec<(Who, Pose)> = shown.map(|m| (m.who, m.pose)).collect();
        for (who, pose) in cast {
            let who = self.real(who);
            let (skin, team) = (self.skin(who), self.side(who).team);
            self.people.push(Person {
                who,
                feet: pose.at,
                vel: [0.0; 3],
                yaw: pose.yaw,
                pitch: pose.pitch,
                skin,
                air: 0.0,
                safe: false,
                team,
                run: 0.0,
            });
        }
    }

    /// We are in the star's head.
    pub(super) fn be_star(&mut self) {
        let Some(film) = self.reel.as_ref().and_then(|r| r.finish.picture()).filter(|f| !f.outside()) else { return };
        let (lens, since) = (film.lens, film.since_shot());
        if let Some(i) = self.people.iter().position(|p| p.who == Who::Me) {
            let p = self.people.remove(i);
            (self.me.vel, self.me.on_ground) = (p.vel, p.air < 0.5);
        }
        let feet = along(lens.at, [0.0, -1.0, 0.0], EYE_HEIGHT);
        (self.me.pos, self.before, self.lag) = (feet, feet, 0.0);
        (self.me.yaw, self.me.pitch) = (lens.yaw, lens.pitch);
        self.reload = (RAIL_COOLDOWN - since).clamp(0.0, RAIL_COOLDOWN);
    }
}

pub(super) fn plain_kill(killer: Who, victim: Who, headshot: bool) -> Kill<Who> {
    Kill {
        t: 0.0,
        killer,
        victim,
        headshot,
        server: None,
        hit: None,
        shot: None,
        streak_ended: 0,
        last: false,
        hill: None,
    }
}
