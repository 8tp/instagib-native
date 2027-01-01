//! What Discord shows follows the match and the pages, and friends come in through it. Discord itself
//! is on a thread of its own in `ig_presence`: here is what there is to tell, the question whether it
//! has changed, and the panel for whoever asks to come in. docs/PRESENCE.md.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use aim_ui::prelude::*;
use ig_net::message::Mode;
use ig_presence::{Activity, Clock, Doing, Kind, Map, Match, News, Pace, Place, Presence, Room, Route, Score};
use ig_presence::{Shows, Status, Who};

use crate::kit::{self, CREAM, GOLD, LABEL, NIGHT, SHADE, TEXT, Tone, YELLOW, slab, symbols, words};
use crate::menu::Page;
use crate::play::{Game, Who as Body};
use crate::world::map_name;

/// The game's number on Discord, which has its name and its picture from there. No secret: every
/// player's Discord sees it. Until there is one, nothing is shown.
const APPLICATION: &str = match option_env!("INSTAGIB_DISCORD_ID") {
    Some(id) => id,
    None => "",
};

pub fn application() -> String {
    std::env::var("INSTAGIB_DISCORD_ID").unwrap_or_else(|_| APPLICATION.into())
}

/// Somebody who asks has to be answered within so many seconds: then Discord forgets it.
const WAITS: f64 = 30.0;
/// More at once are turned away unseen.
const MOST: usize = 4;
/// The clocks of two computers never agree: less than this is the same moment still.
const ABOUT: f64 = 1.5;
const WIDE: f32 = 320.0;

/// What the clock beside it counts, in the stage's seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Runs {
    Not,
    Since(f64),
    Until(f64),
}

impl Runs {
    /// The same still, as far as anybody can see.
    fn is(self, other: Runs) -> bool {
        match (self, other) {
            (Runs::Since(a), Runs::Since(b)) | (Runs::Until(a), Runs::Until(b)) => (a - b).abs() < ABOUT,
            (a, b) => a == b,
        }
    }

    fn clock(self, now: f64, entered: f64) -> Option<Clock> {
        let seconds = |s: f64| Duration::try_from_secs_f64(s).unwrap_or_default();
        let (from, left) = match self {
            Runs::Not => return None,
            Runs::Since(from) => (from, None),
            Runs::Until(end) => (entered, Some(seconds(end - now))),
        };
        Some(Clock { starts_in: Duration::ZERO, played: seconds(now - from), left })
    }
}

/// How we came into the match we are in: whoever else may come, the server does not say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Entered {
    /// It is on the list of open matches.
    pub open: bool,
    /// None: as many as such a match has.
    pub seats: Option<u32>,
}

struct Guest {
    id: String,
    name: String,
    until: f64,
}

/// Something came over the pipe that is for the stage.
#[derive(Debug, PartialEq, Eq)]
pub enum Came {
    /// Into the match of a friend.
    Join(String),
    /// Somebody asks.
    Guest,
}

pub struct Discord {
    presence: Presence,
    news: Receiver<News>,
    /// What was told last, in short.
    told: Option<u64>,
    runs: Runs,
    /// The match others can come into, as it was told last.
    way_in: Option<String>,
    /// Those who asked to come into it.
    guests: Vec<Guest>,
    /// It is a stand-in, for which any server will do.
    pub stand_in: bool,
}

impl Discord {
    /// Starts the thread. None when the system has none to give: then nothing is shown.
    pub fn start(stand_in: Option<PathBuf>) -> Option<Discord> {
        Discord::paced(stand_in, Pace::default())
    }

    /// The same, as fast as a test wants it.
    pub fn paced(stand_in: Option<PathBuf>, pace: Pace) -> Option<Discord> {
        let (tell, news) = channel();
        let (is, route) = (stand_in.is_some(), stand_in.map_or(Route::Discord, Route::At));
        let presence = Presence::start(&application(), route, pace, move |n| drop(tell.send(n)));
        let presence = presence.inspect_err(|e| eprintln!("instagib: nothing for Discord: {e}")).ok()?;
        Some(Discord { presence, news, told: None, runs: Runs::Not, way_in: None, guests: Vec::new(), stand_in: is })
    }

    /// Discord is about to say where to go.
    pub fn listen(&self) {
        self.presence.listen();
    }

    /// Once in every frame. Costs a hash of the state, and a message when it is a new one.
    pub fn follow(&mut self, status: &Status, shows: Shows, runs: Runs, (now, entered): (f64, f64)) {
        if !self.runs.is(runs) {
            self.runs = runs;
        }
        let digest = digest(status, shows, self.runs);
        if self.told.replace(digest) != Some(digest) {
            let way_in = self.presence.show(status, shows, self.runs.clock(now, entered));
            // Nobody was let into this one.
            if way_in != self.way_in {
                self.guests.clear();
            }
            self.way_in = way_in;
        }
        self.guests.retain(|g| g.until > now);
    }

    /// The next thing that came, if it is for us.
    pub fn hear(&mut self, now: f64) -> Option<Came> {
        loop {
            match self.news.try_recv().ok()? {
                News::Join(room) => return Some(Came::Join(room)),
                News::Asks { id, name } => {
                    let new = !self.guests.iter().any(|g| g.id == id);
                    self.guests.retain(|g| g.id != id);
                    if self.guests.len() >= MOST || self.way_in.is_none() {
                        self.presence.answer(&id, false);
                        continue;
                    }
                    self.guests.push(Guest { id, name, until: now + WAITS });
                    if new {
                        return Some(Came::Guest);
                    }
                }
                // They asked on that line.
                News::Lost(_) => self.guests.clear(),
                _ => {}
            }
        }
    }

    /// At the right edge over whatever page is up, as a friend who asks for a duel. While the mouse is
    /// caught it cannot be pressed, and says so.
    pub fn view(&mut self, ui: &mut Ui, page: Page, now: f64, calm: bool) {
        let Some(guest) = self.guests.first() else { return };
        let at = kit::room(ui);
        let caught = matches!(page, Page::Match | Page::Plaza);
        let over = caught || page == Page::Pause;
        let (gold, fill) = if over { (GOLD, NIGHT.alpha(0.86)) } else { (YELLOW, SHADE.alpha(0.95)) };
        let mut said = None;
        // Beside the place where a duel is asked for. In the pause that is one line under the scores.
        let foot = page == Page::Pause;
        let el = if foot {
            row().inset(Len::Auto, Len::Auto, 36.0, 104.0).gap(18.0).pads(14.0, 9.0, 14.0, 12.0)
        } else {
            col().inset(Len::Auto, at.h * 0.36, 36.0, Len::Auto).width(WIDE).pads(14.0, 14.0, 14.0, 20.0)
        };
        let el = el.key(&guest.id).corners(kit::ROUND).fill(fill).clip().enter(Transition::fade(160.0));
        el.show(ui, |ui| {
            row().gap(9.5).align(Align::Center).show(ui, |ui| {
                icon(symbols::PEOPLE.0[1], LABEL.size * 1.3).color(gold).show(ui);
                let name = row().max_width(WIDE - 180.0).clip();
                name.show(ui, |ui| _ = line(&guest.name, LABEL).color(CREAM).show(ui));
                line("wants in", TextStyle { weight: 500.0, ..LABEL }).color(CREAM.alpha(0.7)).show(ui);
                spring(ui);
                let left = (guest.until - now).ceil().max(0.0);
                line(&format!("{left:.0}"), kit::big(34.0)).color(CREAM).show(ui);
            });
            if caught {
                row().margin_top(10.0).gap(8.0).align(Align::Center).show(ui, |ui| {
                    kit::cap(ui, "Esc", 27.0);
                    line("to answer", TextStyle { weight: 500.0, ..words(16.0) }).color(CREAM).show(ui);
                });
            } else {
                row().margin_top(if foot { 0.0 } else { 12.0 }).margin_bottom(7.0).gap(8.0).show(ui, |ui| {
                    let one = |word: &'static str| {
                        let one = slab(word).key(word).center();
                        if foot { one } else { one.expand(1.0) }
                    };
                    if one("Let in").tone(Tone::Yellow).show(ui).clicked {
                        said = Some(true);
                    }
                    if one("Not now").show(ui).clicked {
                        said = Some(false);
                    }
                });
            }
            let share = ((guest.until - now) / WAITS).clamp(0.0, 1.0) as f32;
            let bar = block().inset(0.0, Len::Auto, 0.0, 0.0).height(5.0);
            ui.canvas(bar, |p, size| p.fill(rect(0.0, 0.0, size.x * share, size.y), gold));
        });
        if calm {
            ui.wake_at(ui.now() + 0.2);
        } else {
            ui.keep_animating();
        }
        if let Some(yes) = said {
            self.presence.answer(&guest.id, yes);
            self.guests.remove(0);
            ui.cue(if yes { Cue::Select } else { Cue::Back });
            ui.again();
        }
    }
}

fn digest(status: &Status, shows: Shows, runs: Runs) -> u64 {
    let mut hasher = DefaultHasher::new();
    // Switched off, nothing else matters.
    if shows.on {
        let runs = match runs {
            Runs::Not => (0, 0),
            Runs::Since(t) => (1, t.to_bits()),
            Runs::Until(t) => (2, t.to_bits()),
        };
        (status, shows, runs).hash(&mut hasher);
    }
    hasher.finish()
}

/// Which page, as far as it is anybody's business.
fn place(page: Page) -> Place {
    match page {
        Page::Locker => Place::Locker,
        Page::Market | Page::Shelf | Page::Trades => Place::Market,
        Page::Cases => Place::Cases,
        Page::Ladder | Page::Ranked => Place::Ladder,
        Page::Training => Place::Training,
        Page::Plaza => Place::DriveIn,
        Page::Machine => Place::Casino,
        _ => Place::Menu,
    }
}

/// The menu, or the wait for a match.
pub fn in_menu(page: Page, waiting: bool) -> Doing<'static> {
    if waiting { Doing::Seeking { ranked: false } } else { Doing::Pages(place(page)) }
}

pub fn in_match(game: &Game) -> Doing<'_> {
    if game.range.is_some() {
        return Doing::Pages(Place::Training);
    }
    let id = game.world.map.head.id.as_str();
    let map = Map { id, name: map_name(id) };
    let kind = match game.mode() {
        _ if game.line.is_none() => Kind::Bots,
        _ if game.ranked => Kind::Ranked,
        Mode::Ffa => Kind::Ffa,
        Mode::Tdm => Kind::Teams,
        Mode::Duel => Kind::Duel,
        Mode::Hill => Kind::Hill,
        Mode::Hub | Mode::Other => Kind::Other,
    };
    if game.watch.is_some() {
        return Doing::Watching(Match { kind, map, score: Score::None });
    }
    let of = Match { kind, map, score: score(game) };
    match &game.vote {
        Some(vote) => Doing::Over { of, won: vote.won },
        None => Doing::Playing(of),
    }
}

fn score(game: &Game) -> Score<'_> {
    let (ours, theirs) = game.standing();
    if game.teams() {
        return Score::Teams { ours, theirs };
    }
    if game.mode() == Mode::Duel {
        let Some(other) = game.people().iter().find_map(|p| matches!(p.who, Body::Peer(_)).then_some(p.who)) else {
            return if ours + theirs > 0 { Score::Duel { ours, theirs, against: None } } else { Score::None };
        };
        return Score::Duel { ours, theirs, against: Some(game.name_of(other)) };
    }
    let place = game.rank();
    if game.mode() == Mode::Hill { Score::Points { points: ours, place } } else { Score::Alone { kills: ours, place } }
}

/// The match we are in, for friends. None when it is nobody else's: with bots, ranked, or only watched.
pub fn room(game: &Game, entered: Entered) -> Option<Room<'_>> {
    let line = game.line.as_ref().filter(|_| !game.ranked && game.watch.is_none())?;
    let people = line.profiles.values().filter(|p| !p.bot).count().max(1) as u32;
    let seats = entered.seats.unwrap_or(if game.mode() == Mode::Duel { 2 } else { 8 });
    Some(Room { code: line.room()?, open: entered.open, people, seats })
}

// --- on the page of the settings

/// What others would see of a match that is as good as any.
pub fn sample(ui: &mut Ui, shows: Shows, name: Option<&str>) {
    let map = Map { id: "causeway", name: "Causeway" };
    let of = Match { kind: Kind::Ffa, map, score: Score::Alone { kills: 12, place: 2 } };
    let room = Some(Room { code: "QUILL", open: true, people: 3, seats: 8 });
    let status = Status { who: Who { name, level: None }, doing: Doing::Playing(of), room };
    let card = Activity::of(&status, shows);
    // As dark as Discord is, whatever lies behind it.
    let (ground, lit, ink) = (Color::hex(0x232428), Color::hex(0x3A3C43), Color::hex(0xDBDEE1));
    let el = col().round(8.0).fill(ground).pads(18.0, 16.0, 18.0, 18.0).gap(12.0);
    el.show(ui, |ui| {
        let Some(card) = card else {
            line("Nothing", TEXT).color(ink.alpha(0.7)).show(ui);
            return;
        };
        line("Playing", TextStyle { weight: 600.0, ..words(15.0) }).color(ink).show(ui);
        row().gap(16.0).align(Align::Center).show(ui, |ui| {
            block().size(104.0, 104.0).rigid().show(ui, |ui| {
                let whole = block().at(0.0, 0.0).size(96.0, 96.0).round(8.0).fill(lit);
                if shows.game {
                    kit::image(ui, whole, map.id);
                    let small = block().at(72.0, 72.0).size(32.0, 32.0).round(16.0).fill(ground);
                    kit::image(ui, small, "head-99df2c");
                } else {
                    kit::image(ui, whole, "head-99df2c");
                }
            });
            col().gap(3.0).expand(1.0).clip().show(ui, |ui| {
                line("Instagib Arena", TextStyle { weight: 700.0, ..words(19.0) }).color(kit::BRIGHT).show(ui);
                line(card.details(), words(16.5)).color(ink).show(ui);
                let state = card.state().map(|state| match card.party() {
                    Some([people, seats]) => format!("{state} ({people} of {seats})"),
                    None => state.into(),
                });
                if let Some(state) = state {
                    line(&state, words(16.5)).color(ink).show(ui);
                }
                line("04:12 left", words(16.5)).color(ink.alpha(0.8)).show(ui);
            });
        });
        let word = if card.party().is_some() { "Join" } else { "Play Instagib" };
        row().height(36.0).round(6.0).fill(lit).center().inert().show(ui, |ui| {
            line(word, TextStyle { weight: 600.0, ..words(16.0) }).color(kit::BRIGHT).show(ui);
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots::Against;

    #[test]
    fn a_clock_that_only_trembles_is_the_same() {
        assert!(Runs::Until(100.0).is(Runs::Until(100.9)) && !Runs::Until(100.0).is(Runs::Until(102.0)));
        assert!(!Runs::Until(100.0).is(Runs::Since(100.0)) && Runs::Not.is(Runs::Not));
        let clock = Runs::Until(100.0).clock(40.0, 10.0).unwrap();
        assert_eq!((clock.played.as_secs(), clock.left.unwrap().as_secs()), (30, 60));
        assert_eq!(Runs::Until(100.0).clock(140.0, 10.0).unwrap().left, Some(Duration::ZERO));
        assert_eq!(Runs::Since(10.0).clock(40.0, 0.0).unwrap().left, None);
    }

    #[test]
    fn a_match_with_bots_is_told_and_nobody_can_come_in() {
        let mut game = Game::offline("library", Against { mode: Mode::Ffa, bots: 3, skill: 1 }, 7).unwrap();
        game.frags = 4;
        let bots = &mut game.solo.as_mut().unwrap().squad.bots;
        (bots[0].frags, bots[1].frags) = (9, 4);
        let map = Map { id: "library", name: "Overdue" };
        let wanted = Match { kind: Kind::Bots, map, score: Score::Alone { kills: 4, place: 2 } };
        assert_eq!(in_match(&game), Doing::Playing(wanted));
        assert_eq!(room(&game, Entered { open: true, seats: None }), None);
    }
}
