//! The words of every state, and what Discord is sent of them.

use std::hash::{BuildHasher, RandomState};
use std::sync::OnceLock;

use serde_json::{Map as Object, Value, json};

use crate::join;
use crate::pictures::{self, SITE};
use crate::status::{Doing, Kind, Match, Place, Room, Score, Shows, Status, Who};
use crate::text::{line, piece};

const APP: &str = "Instagib Arena";

/// The clock Discord draws by itself, in Unix seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Time {
    Since(i64),
    Until(i64),
}

/// How much Discord is asked for. It refuses a status as a whole when it does not know a part of it, and
/// then the next plainer one goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Plain {
    #[default]
    Full,
    /// Nothing to press in it but Join.
    NoLinks,
    NoJoin,
}

impl Plain {
    pub fn next(self) -> Option<Plain> {
        match self {
            Plain::Full => Some(Plain::NoLinks),
            Plain::NoLinks => Some(Plain::NoJoin),
            Plain::NoJoin => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Picture {
    address: String,
    words: String,
    /// Where it leads.
    page: Option<String>,
}

/// A match others can come into.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Party {
    id: String,
    secret: String,
    size: [u32; 2],
    /// Into it with a browser, when everybody may know.
    link: Option<String>,
}

/// A state in its final words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Activity {
    details: String,
    state: Option<String>,
    /// Of the map. Otherwise the logo is large.
    picture: Option<Picture>,
    /// What the logo says when it is pointed at.
    hover: String,
    party: Option<Party>,
}

/// The first line, and the second when there is one.
type Lines = (String, Option<String>);

impl Activity {
    /// None when the player shows nothing.
    pub fn of(status: &Status, shows: Shows) -> Option<Activity> {
        if !shows.on {
            return None;
        }
        let who = who_line(if shows.name { status.who } else { Who::default() });
        let (details, state) = Words { shows, who: who.clone() }.of(&status.doing);
        let shown = |text: &String| *text == details || Some(text) == state.as_ref();
        Some(Activity {
            picture: picture(&status.doing, shows),
            hover: who.filter(|w| !shown(w)).map_or(APP.into(), |w| line(&w)),
            party: status.room.as_ref().and_then(|room| party(room, shows)),
            details: line(&details),
            state: state.map(|s| line(&s)),
        })
    }

    pub fn details(&self) -> &str {
        &self.details
    }

    pub fn state(&self) -> Option<&str> {
        self.state.as_deref()
    }

    /// How many are in the match and how many it holds, when friends can come in.
    pub fn party(&self) -> Option<[u32; 2]> {
        self.party.as_ref().map(|p| p.size)
    }

    /// Which match others can come into, in words that say nothing else about it.
    pub fn way_in(&self) -> Option<&str> {
        self.party.as_ref().map(|p| p.id.as_str())
    }

    /// As `SET_ACTIVITY` takes it.
    pub fn json(&self, time: Option<Time>, plain: Plain) -> Value {
        let party = self.party.as_ref().filter(|_| plain < Plain::NoJoin);
        let into = party.and_then(|p| p.link.as_ref());
        let links = plain < Plain::NoLinks;
        let logo = pictures::logo();
        let mut assets = match &self.picture {
            Some(p) => json!({
                "large_image": p.address, "large_text": p.words, "small_image": logo, "small_text": self.hover,
            }),
            None => json!({"large_image": logo, "large_text": self.hover}),
        };
        let mut out = Object::new();
        out.insert("type".into(), json!(0));
        out.insert("instance".into(), json!(false));
        out.insert("details".into(), json!(self.details));
        if let Some(state) = &self.state {
            out.insert("state".into(), json!(state));
        }
        if links {
            let site = SITE.to_owned();
            if let Some(into) = into {
                out.insert("details_url".into(), json!(into));
            }
            let page = self.picture.as_ref().map_or(Some(&site), |p| p.page.as_ref());
            if let Some(page) = into.or(page) {
                assets["large_url"] = json!(page);
            }
            if self.picture.is_some() {
                assets["small_url"] = json!(site);
            }
        }
        out.insert("assets".into(), assets);
        // Discord takes either buttons or something to join with.
        match party {
            Some(party) => {
                out.insert("party".into(), json!({"id": party.id, "size": party.size}));
                out.insert("secrets".into(), json!({"join": party.secret}));
            }
            None => _ = out.insert("buttons".into(), json!([{"label": "Play Instagib", "url": SITE}])),
        }
        match time {
            Some(Time::Since(at)) => _ = out.insert("timestamps".into(), json!({"start": at})),
            Some(Time::Until(at)) => _ = out.insert("timestamps".into(), json!({"end": at})),
            None => {}
        }
        Value::Object(out)
    }
}

fn party(room: &Room, shows: Shows) -> Option<Party> {
    let code = join::code(room.code)?;
    if !shows.join || !(room.open || shows.private) || room.people >= room.seats {
        return None;
    }
    // Everybody who sees the profile may see this one. A private code is short enough to be found out
    // from what it is turned into, unless that is different with every start.
    static OURS: OnceLock<RandomState> = OnceLock::new();
    let hidden = || format!("instagib-{:016x}", OURS.get_or_init(RandomState::new).hash_one(&code));
    Some(Party {
        id: if room.open { format!("instagib-{code}") } else { hidden() },
        secret: join::secret(&code),
        size: [room.people.max(1), room.seats],
        link: room.open.then(|| format!("{SITE}/?join={code}")),
    })
}

fn picture(doing: &Doing, shows: Shows) -> Option<Picture> {
    let own = |address: String, words: &str| Some(Picture { address, words: words.into(), page: None });
    match doing {
        Doing::Playing(of) | Doing::Over { of, .. } | Doing::Watching(of) if shows.game => Some(Picture {
            address: pictures::of(of.map.id)?,
            words: line(&piece(of.map.name)?),
            page: pictures::page(of.map.id),
        }),
        Doing::Seeking { ranked: true } if shows.game => own(pictures::ranked(), "Ranked"),
        Doing::Pages(Place::Training) => own(pictures::of("training")?, "Training"),
        Doing::Pages(Place::DriveIn | Place::Casino) => own(pictures::drive_in(), "The Drive-in"),
        _ => None,
    }
}

/// `Quill · Level 47`, or as much of it as there is.
fn who_line(who: Who) -> Option<String> {
    let name = who.name.and_then(piece);
    let level = who.level.map(|n| format!("Level {n}"));
    match (name, level) {
        (Some(name), Some(level)) => Some(format!("{name} · {level}")),
        (name, level) => name.or(level),
    }
}

/// Writes a state with what the player lets it say.
struct Words {
    shows: Shows,
    who: Option<String>,
}

impl Words {
    fn of(&self, doing: &Doing) -> Lines {
        let who = self.who.clone();
        match doing {
            Doing::Pages(place) => (place_words(*place).into(), who),
            Doing::Seeking { ranked: true } if self.shows.game => ("Looking for a ranked duel".into(), who),
            Doing::Seeking { .. } => ("Looking for a match".into(), who),
            Doing::Watching(of) if self.shows.game => (format!("Watching {}", on(small(of.kind), of)), who),
            Doing::Watching(_) => ("Watching a match".into(), who),
            Doing::Playing(of) if self.shows.game => {
                let score = self.score(of).or(who).unwrap_or_else(|| "Playing".into());
                (on(kind_words(of.kind), of), Some(score))
            }
            Doing::Over { of, won } if self.shows.game => {
                let went = match (won, of.score) {
                    (true, _) => "Won",
                    (_, Score::Teams { .. } | Score::Duel { .. }) => "Lost",
                    _ => "Done",
                };
                let kind = kind_words(of.kind);
                let score = self.score(of).map_or(kind.into(), |score| format!("{kind} · {score}"));
                (on(went, of), Some(score))
            }
            Doing::Playing(_) | Doing::Over { .. } => ("In a match".into(), who.or(Some("Playing".into()))),
        }
    }

    fn score(&self, of: &Match) -> Option<String> {
        let placed = |n: u32, one: &str, many: &str, place: u32| {
            (n > 0).then(|| format!("{n} {}, {} place", if n == 1 { one } else { many }, ordinal(place)))
        };
        match of.score {
            Score::None => None,
            Score::Alone { kills, place } => placed(kills, "kill", "kills", place),
            Score::Points { points, place } => placed(points, "point", "points", place),
            Score::Teams { ours, theirs } => Some(format!("{ours} to {theirs}")),
            Score::Duel { ours, theirs, against } => {
                let name = against.and_then(piece).filter(|_| self.shows.name);
                Some(name.map_or(format!("{ours} to {theirs}"), |name| format!("{ours} to {theirs} against {name}")))
            }
        }
    }
}

fn place_words(place: Place) -> &'static str {
    match place {
        Place::Menu => "In the menu",
        Place::Locker => "In the locker",
        Place::Market => "At the market",
        Place::Cases => "Opening cases",
        Place::Ladder => "Looking at the leaderboards",
        Place::Training => "Training",
        Place::DriveIn => "At the Drive-in",
        Place::Casino => "In the casino",
    }
}

fn kind_words(kind: Kind) -> &'static str {
    match kind {
        Kind::Ffa => "Free for all",
        Kind::Teams => "Team match",
        Kind::Duel => "Duel",
        Kind::Ranked => "Ranked duel",
        Kind::Hill => "King of the Hill",
        Kind::Bots => "Against bots",
        Kind::Other => "Match",
    }
}

/// In the middle of a sentence.
fn small(kind: Kind) -> &'static str {
    match kind {
        Kind::Ffa => "free for all",
        Kind::Teams => "a team match",
        Kind::Duel => "a duel",
        Kind::Ranked => "a ranked duel",
        Kind::Hill => "King of the Hill",
        Kind::Bots | Kind::Other => "a match",
    }
}

fn on(what: &str, of: &Match) -> String {
    piece(of.map.name).map_or(what.into(), |map| format!("{what} on {map}"))
}

fn ordinal(n: u32) -> String {
    let end = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{end}")
}
