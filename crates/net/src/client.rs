//! What the game thread holds of the line.

use std::collections::HashMap;
use std::io;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use aim_rt::clock::now_ns;
use polling::Poller;
use serde_json::json;

use crate::clock::{Clock, Delay};
use crate::codec::{Row, encode_upload};
use crate::id::Id;
use crate::line::{self, Heard, Say};
use crate::message::{FromServer, Joined, Kill, Mode, Room, Rules};
use crate::past::Past;

pub use crate::message::Profile;

const PING_EVERY: f64 = 1000.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Connecting,
    Online,
    /// Trying again. Why it was lost.
    Lost(String),
}

/// What the game has to act on. Times are the server's; [`Client::until`] turns them round.
#[derive(Clone, Debug)]
pub enum Event {
    Rooms(Vec<Room>),
    /// A room is ready for us: join it.
    Room(String),
    Joined(Joined),
    /// The server's word for why not, and its reason in a sentence when there is one.
    Refused(String, Option<String>),
    Kill(Kill),
    /// The server puts us here.
    Moved([f64; 3]),
    Beam {
        by: Id,
        from: [f64; 3],
        to: [f64; 3],
    },
    Chat {
        name: String,
        text: String,
    },
    Vote {
        maps: Vec<(String, Mode)>,
        ends_at: f64,
        winner: Option<Id>,
        winner_team: Option<u8>,
    },
    /// Who wants which map.
    Votes(Vec<(Id, String)>),
    NextMap {
        map: String,
        resume_at: f64,
        spawn: Option<[f64; 3]>,
    },
    /// Nothing of a match: for the pages. `type` says what it is.
    Page(serde_json::Value),
}

/// Somebody else, as they are to be drawn now.
#[derive(Clone, Copy, Debug)]
pub struct Other {
    pub row: Row,
    pub team: Option<u8>,
}

pub struct Client {
    /// The first words on every connection.
    hello: String,
    say: Sender<Say>,
    heard: Receiver<Heard>,
    poller: Arc<Poller>,
    pub status: Status,
    pub clock: Clock,
    pub delay: Delay,
    past: Past,
    pub me: Option<Id>,
    pub mode: Mode,
    pub team: Option<u8>,
    pub rules: Rules,
    /// Our own row of the last snapshot.
    pub mine: Option<Row>,
    pub profiles: HashMap<Id, Profile>,
    /// The last score of everybody in the room. Whoever is dead is in no snapshot.
    pub scores: HashMap<Id, (u16, u16, u16)>,
    pub resume_at: f64,
    token: Option<String>,
    room: Option<String>,
    ping_due: f64,
    last: f64,
    /// The moment of the past that `others` shows.
    shown: f64,
    rows: Vec<Row>,
    others: Vec<Other>,
}

fn now_ms() -> f64 {
    now_ns() as f64 / 1e6
}

impl Client {
    /// `url` is the server's socket, as `wss://instagib.win/ws/instagib`. `maps` are those we have:
    /// the server puts us on no other. `cookie` says who we are, for as long as this line lives.
    pub fn connect(url: &str, maps: &[&str], cookie: Option<String>) -> io::Result<Client> {
        let (say, inbox) = channel();
        let (tell, heard) = channel();
        let poller = Arc::new(Poller::new()?);
        let (url, theirs) = (url.to_owned(), poller.clone());
        std::thread::Builder::new().name("net".into()).spawn(move || line::run(url, cookie, inbox, tell, theirs))?;
        let hello = json!({
            "type": "hello", "maps": maps, "modes": Mode::PLAYED.map(Mode::name), "seats": true, "aim": "mouse",
        });
        Ok(Client {
            hello: hello.to_string(),
            say,
            heard,
            poller,
            status: Status::Connecting,
            clock: Clock::default(),
            delay: Delay::default(),
            past: Past::default(),
            me: None,
            mode: Mode::default(),
            team: None,
            rules: Rules::default(),
            mine: None,
            profiles: HashMap::new(),
            scores: HashMap::new(),
            resume_at: 0.0,
            token: None,
            room: None,
            ping_due: 0.0,
            last: now_ms(),
            shown: 0.0,
            rows: Vec::new(),
            others: Vec::new(),
        })
    }

    fn tell(&self, say: Say) {
        // Fails only when the thread is gone, and then the status says so.
        let _ = self.say.send(say);
        let _ = self.poller.notify();
    }

    fn json(&self, message: serde_json::Value) {
        self.tell(Say::Text(message.to_string()));
    }

    /// Something a page has to say to the server.
    pub fn say(&self, message: serde_json::Value) {
        self.json(message);
    }

    pub fn list_rooms(&self) {
        self.json(json!({ "type": "list" }));
    }

    /// Nobody looks at the page the list is for, or somebody does again.
    pub fn visible(&self, yes: bool) {
        self.json(json!({ "type": "visible", "on": yes }));
    }

    /// The fullest room of this mode, or of any, and a new one on `map` when there is none.
    /// `Event::Room` answers.
    pub fn quick_match(&self, mode: Option<Mode>, map: &str) {
        let mode = mode.map_or("any", |m| m.name());
        self.json(json!({ "type": "quickmatch", "mode": mode, "map": map }));
    }

    /// A room of our own. `Event::Room` answers.
    pub fn create(&self, map: &str, mode: Mode, public: bool, capacity: u32, bots: bool) {
        self.json(json!({
            "type": "create", "mapId": map, "mode": mode.name(), "isPublic": public, "capacity": capacity, "bots": bots,
        }));
    }

    pub fn join(&mut self, room: &str) {
        self.json(json!({ "type": "join", "roomId": room }));
        self.room = Some(room.to_owned());
    }

    /// The room we are in, or asked for.
    pub fn room(&self) -> Option<&str> {
        self.room.as_deref()
    }

    pub fn leave(&mut self) {
        self.json(json!({ "type": "leave" }));
        self.room = None;
        self.past.clear();
        self.others.clear();
    }

    pub fn vote(&self, map: &str) {
        self.json(json!({ "type": "vote", "mapId": map }));
    }

    pub fn chat(&self, text: &str) {
        self.json(json!({ "type": "chat", "text": text }));
    }

    /// Our own pose at one of our ticks.
    pub fn upload(&self, pos: [f64; 3], yaw: f64, pitch: f64, tick: u32, flags: u8) {
        self.tell(Say::Upload(encode_upload(pos, yaw, pitch, tick, flags)));
    }

    /// A shot, and the moment of the past it was aimed in. The server turns everybody back to it.
    pub fn shoot(&self, from: [f64; 3], dir: [f64; 3], reach: f64) {
        self.json(json!({
            "type": "shoot",
            "ox": from[0], "oy": from[1], "oz": from[2],
            "dx": dir[0], "dy": dir[1], "dz": dir[2],
            "maxDist": reach,
            "renderTime": self.shown,
        }));
    }

    fn drawn_at(&self, now: f64) -> f64 {
        self.clock.server(now) - self.delay.ms()
    }

    /// What the server's clock shows, in its milliseconds.
    pub fn server_now(&self) -> f64 {
        self.clock.server(now_ms())
    }

    /// Seconds from now until a time of the server, 0 once it is over.
    pub fn until(&self, server: f64) -> f64 {
        ((server - self.clock.server(now_ms())) / 1000.0).max(0.0)
    }

    /// Everybody else, as of the last [`Client::poll`].
    pub fn others(&self) -> &[Other] {
        &self.others
    }

    pub fn name(&self, id: &Id) -> &str {
        self.profiles.get(id).map_or("?", |p| p.name.as_str())
    }

    /// Once a frame.
    pub fn poll(&mut self, events: &mut Vec<Event>) {
        while let Ok(heard) = self.heard.try_recv() {
            self.hear(heard, events);
        }
        let now = now_ms();
        let dt = now - std::mem::replace(&mut self.last, now);
        self.clock.step(dt);
        self.delay.step(dt);
        if self.status == Status::Online && now >= self.ping_due {
            self.ping_due = now + PING_EVERY;
            self.json(json!({ "type": "ping", "ts": now, "rtt": self.clock.rtt().round() }));
        }
        let mut rows = std::mem::take(&mut self.rows);
        self.shown = self.drawn_at(now);
        self.past.at(self.shown, &mut rows);
        self.others.clear();
        let team = |id: &Id| self.profiles.get(id).and_then(|p| p.team);
        self.others.extend(rows.iter().filter(|r| Some(r.id) != self.me).map(|r| Other { row: *r, team: team(&r.id) }));
        self.rows = rows;
    }

    fn hear(&mut self, heard: Heard, events: &mut Vec<Event>) {
        match heard {
            Heard::Up => {
                (self.status, self.ping_due) = (Status::Online, 0.0);
                (self.clock, self.delay) = (Clock::default(), Delay::default());
                self.past.clear();
                self.tell(Say::Text(self.hello.clone()));
                // Our place is kept for a while.
                if let Some(room) = &self.room {
                    self.json(json!({ "type": "resume", "token": self.token, "roomId": room }));
                }
            }
            Heard::Down(why) => {
                self.status = Status::Lost(why);
                self.past.clear();
            }
            Heard::State(state, at) => {
                let at = at as f64 / 1e6;
                self.resume_at = state.resume_at;
                for row in &state.players {
                    self.scores.insert(row.id, (row.frags, row.deaths, row.ping));
                    if Some(row.id) == self.me {
                        self.mine = Some(*row);
                    }
                }
                let t = state.t;
                if self.past.push(state) && self.clock.seeded() {
                    self.delay.arrived(self.clock.server(at) - t, at);
                }
            }
            Heard::Page(message) => events.push(Event::Page(message)),
            Heard::Message(message, at) => self.read(*message, at as f64 / 1e6, events),
        }
    }

    fn read(&mut self, message: FromServer, at: f64, events: &mut Vec<Event>) {
        events.push(match message {
            FromServer::Welcome { client_id, server_time, resume_token } => {
                self.me = Some(client_id);
                self.token = resume_token;
                return self.clock.seed(server_time, at);
            }
            FromServer::Pong { ts, server_time } => return self.clock.pong(ts, server_time, at),
            FromServer::Meta { players } => {
                self.profiles = players.into_iter().map(|p| (p.id, p)).collect();
                self.scores.retain(|id, _| self.profiles.contains_key(id));
                self.team = self.me.and_then(|me| self.profiles.get(&me)).and_then(|p| p.team);
                return;
            }
            FromServer::PeerLeft { client_id } => {
                self.profiles.remove(&client_id);
                self.scores.remove(&client_id);
                return;
            }
            FromServer::Joined(joined) => {
                self.room = Some(joined.room_id.clone());
                (self.mode, self.team, self.rules) = (joined.mode, joined.team, joined.rules.clone());
                self.resume_at = joined.resume_at.unwrap_or(0.0);
                Event::Joined(joined)
            }
            FromServer::Rooms { rooms } => Event::Rooms(rooms),
            FromServer::Created { room_id } | FromServer::Matched { room_id } => Event::Room(room_id),
            FromServer::JoinFailed { reason, why } => {
                self.room = None;
                Event::Refused(reason, why)
            }
            FromServer::Error { message } => Event::Refused(String::new(), Some(message)),
            FromServer::Match(rules) => {
                self.rules = rules;
                return;
            }
            FromServer::Kill(kill) => Event::Kill(kill),
            FromServer::Respawn { x, y, z } => Event::Moved([x, y, z]),
            FromServer::Beam { id, ox, oy, oz, ex, ey, ez } => {
                Event::Beam { by: id, from: [ox, oy, oz], to: [ex, ey, ez] }
            }
            FromServer::Chat { name, text } => Event::Chat { name, text },
            FromServer::VoteStart { options, modes, ends_at, winner_id, winner_team, .. } => {
                let mode = |i: usize| modes.as_ref().and_then(|m| m.get(i)).copied().unwrap_or(self.mode);
                let maps = options.into_iter().enumerate().map(|(i, map)| (map, mode(i))).collect();
                Event::Vote { maps, ends_at, winner: winner_id, winner_team }
            }
            FromServer::VoteUpdate { by, .. } => {
                Event::Votes(by.into_iter().filter_map(|(who, map)| Some((Id::new(who.as_bytes())?, map))).collect())
            }
            FromServer::VoteResult { map_id, mode, team, resume_at, spawn } => {
                self.resume_at = resume_at;
                if let Some(mode) = mode {
                    (self.mode, self.team) = (mode, team);
                }
                self.scores.clear();
                Event::NextMap { map: map_id, resume_at, spawn: spawn.map(Into::into) }
            }
            FromServer::Unknown => return,
        });
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        // The thread sees the closed channel when it wakes.
        let (dead, _) = channel();
        drop(std::mem::replace(&mut self.say, dead));
        let _ = self.poller.notify();
    }
}
