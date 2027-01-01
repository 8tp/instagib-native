//! What the game thread holds of the line.

use std::collections::HashMap;
use std::f64::consts::{PI, TAU};
use std::io;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use aim_rt::clock::now_ns;
use ig_items::Look;
use ig_sim::doors::DoorWay;
use polling::Poller;
use serde::Deserialize;
use serde_json::json;

use crate::clock::{Clock, Delay};
use crate::codec::{Row, encode_upload};
use crate::id::Id;
use crate::line::{self, Heard, Say, Shot};
use crate::message::{FromServer, Hill, Joined, Kill, Mode, PlayPick, Point, Room, Rules, Said, Standing, Watched};
use crate::past::Past;

pub use crate::message::Profile;

const PING_EVERY: f64 = 1000.0;
/// The server takes what we wear every 400 ms at most.
const CARD_AFTER: f64 = 900.0;
/// Who leaves waits this long for the last word to be out.
const FAREWELL: Duration = Duration::from_millis(400);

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
    Watching(Watched),
    /// We are in no match, or no longer: the server's word for why, and its reason in a sentence
    /// when there is one.
    Refused(String, Option<String>),
    /// Something else did not work.
    Trouble(String),
    Kill(Box<Kill>),
    /// The server puts us here.
    Moved(Point),
    Beam {
        by: Id,
        from: [f64; 3],
        to: [f64; 3],
        /// When, by the server's clock.
        t: Option<f64>,
    },
    Taunt {
        by: Id,
        look: Option<Look>,
    },
    Chat(Said),
    Vote {
        maps: Vec<(String, Mode)>,
        ends_at: f64,
        winner: Option<Id>,
        winner_team: Option<u8>,
        /// Everybody on the last board, the best first.
        order: Vec<Id>,
        by: Vec<(Id, String)>,
        /// What the whole room watches meanwhile.
        play: Option<PlayPick>,
        cards: Vec<(Id, serde_json::Value)>,
    },
    /// Who wants which map.
    Votes(Vec<(Id, String)>),
    NextMap {
        map: String,
        resume_at: f64,
        spawn: Option<Point>,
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
    /// What we aim with, as the server has heard it, and how the stick is set.
    aim: &'static str,
    stick: Option<serde_json::Value>,
    /// How much help a stick gets, as the server says.
    pub assist: Option<serde_json::Value>,
    say: Sender<Say>,
    heard: Receiver<Heard>,
    poller: Arc<Poller>,
    thread: Option<JoinHandle<()>>,
    pub status: Status,
    pub clock: Clock,
    pub delay: Delay,
    past: Past,
    pub me: Option<Id>,
    pub mode: Mode,
    pub team: Option<u8>,
    pub rules: Rules,
    /// Only in a match for it.
    pub hill: Option<Hill>,
    /// Our own row of the last snapshot.
    pub mine: Option<Row>,
    pub profiles: HashMap<Id, Profile>,
    /// The last score of everybody in the room. Whoever is dead is in no snapshot.
    pub scores: HashMap<Id, (u16, u16, u16)>,
    /// Shots at somebody and those that hit, of everybody in the room, as the server counts.
    pub tallies: HashMap<Id, (u32, u32)>,
    pub resume_at: f64,
    /// When the match went live, on the server's clock. 0 when it has not said.
    live_at: f64,
    token: Option<String>,
    room: Option<String>,
    /// We only look on there.
    watching: bool,
    /// At the Drive-in, or on our way, and beside whom we want to come in.
    hub: Option<Option<String>>,
    chat: Chat,
    crosshair: String,
    /// The room we asked for and have not been told of.
    asking: Option<Asked>,
    /// So many answers the server still owes us, even if we want none of them any more.
    owes: u32,
    ping_due: f64,
    /// When the card is to be told anew.
    card_due: Option<f64>,
    last: f64,
    /// The moment of the past that `others` shows.
    shown: f64,
    rows: Vec<Row>,
    others: Vec<Other>,
}

/// Whose chat we hear. Its lines do not say, and the server sends either that of our match or that of
/// the menu: whichever it believes us to be in when somebody speaks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Chat {
    #[default]
    Menu,
    Match,
    /// We have left, and some of the match's may still come until the server answers the menu.
    Neither,
}

/// Two kinds, for the server answers each in its own words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    /// Any open match.
    Match,
    /// One of our own.
    Ours,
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
        let run = move || line::run(url, cookie, inbox, tell, theirs);
        let thread = std::thread::Builder::new().name("net".into()).spawn(run)?;
        let hello = json!({
            "type": "hello", "maps": maps, "modes": Mode::KNOWN.map(Mode::name), "seats": true, "aim": "keys",
        });
        Ok(Client {
            hello: hello.to_string(),
            aim: "keys",
            stick: None,
            assist: None,
            say,
            heard,
            poller,
            thread: Some(thread),
            status: Status::Connecting,
            clock: Clock::default(),
            delay: Delay::default(),
            past: Past::default(),
            me: None,
            mode: Mode::default(),
            team: None,
            rules: Rules::default(),
            hill: None,
            mine: None,
            profiles: HashMap::new(),
            scores: HashMap::new(),
            tallies: HashMap::new(),
            resume_at: 0.0,
            live_at: 0.0,
            token: None,
            room: None,
            watching: false,
            hub: None,
            chat: Chat::Menu,
            crosshair: String::new(),
            asking: None,
            owes: 0,
            ping_due: 0.0,
            card_due: None,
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

    /// Nothing that was asked before counts any more.
    fn ask(&mut self, what: Asked) {
        self.out();
        self.asking = Some(what);
        self.owes += 1;
    }

    /// An answer is on its way for a question that came before. It names a room at best, and a refusal not
    /// even that, so whoever wants to ask anew takes a new line.
    pub fn owes(&self) -> bool {
        self.owes > 0
    }

    /// The fullest room of this mode, or of any, and a new one on `map` when there is none.
    /// `Event::Room` answers.
    pub fn quick_match(&mut self, mode: Option<Mode>, map: &str) {
        self.ask(Asked::Match);
        let mode = mode.map_or("any", |m| m.name());
        self.json(json!({ "type": "quickmatch", "mode": mode, "map": map }));
    }

    /// A room of our own. `Event::Room` answers.
    pub fn create(&mut self, map: &str, mode: Mode, public: bool, capacity: u32, bots: bool) {
        self.ask(Asked::Ours);
        self.json(json!({
            "type": "create", "mapId": map, "mode": mode.name(), "isPublic": public, "capacity": capacity, "bots": bots,
        }));
    }

    pub fn join(&mut self, room: &str) {
        self.json(json!({ "type": "join", "roomId": room }));
        self.owes += 1;
        (self.room, self.watching) = (Some(room.to_owned()), false);
    }

    /// Looks on, full or not. `Event::Watching` answers.
    pub fn watch(&mut self, room: &str) {
        self.json(json!({ "type": "spectate", "roomId": room }));
        self.owes += 1;
        (self.room, self.watching) = (Some(room.to_owned()), true);
    }

    /// To the Drive-in, beside a friend if one is named. `Event::Joined` answers.
    pub fn drive_in(&mut self, with: Option<String>) {
        self.out();
        self.owes += 1;
        self.hub = Some(with);
        self.enter_hub();
    }

    fn enter_hub(&self) {
        let with = self.hub.as_ref().and_then(Option::as_ref);
        let mut message = json!({ "type": "hub-enter" });
        if let Some(name) = with {
            message["with"] = json!(name);
        }
        self.json(message);
    }

    /// The server lets us into the Drive-in. The rest of what it says with it is for the page.
    fn came_in(&mut self, message: &serde_json::Value) -> Option<Event> {
        self.paid();
        self.hub.as_ref()?;
        let joined = Joined::deserialize(message).inspect_err(|e| eprintln!("the drive-in: {e}")).ok()?;
        (self.room, self.chat) = (Some(joined.room_id.clone()), Chat::Match);
        (self.assist, self.stick) = (None, None);
        self.fresh();
        (self.mode, self.team, self.rules, self.resume_at) = (Mode::Hub, None, Rules::default(), 0.0);
        self.delay = Delay::slower(message["hub"]["down"].as_f64().unwrap_or(16.0));
        Some(Event::Joined(joined))
    }

    /// Ours, as a code of the web game's. Whoever watches us sees it.
    pub fn crosshair(&mut self, code: String) {
        if code != self.crosshair {
            self.crosshair = code;
            if self.status == Status::Online {
                self.tell_crosshair();
            }
        }
    }

    fn tell_crosshair(&self) {
        self.json(json!({ "type": "crosshair", "code": self.crosshair }));
    }

    /// The server puts our card together from what the account has, but only once it hears that there is
    /// one. Those we shoot see it, and everybody when we win.
    fn show_card(&self) {
        self.json(json!({ "type": "card", "card": {} }));
    }

    /// The account has something else on, or another number or badge on its card: it is saved already.
    pub fn dressed(&mut self) {
        // With any of its old messages for one slot the server looks up all that the account wears. The new one,
        // `loadout`, takes off what it does not name.
        self.json(json!({ "type": "hat" }));
        // What came right before makes it wait, and the card is made of what it knows by then.
        self.card_due = Some(now_ms() + CARD_AFTER);
    }

    /// The room we are in, or asked for.
    pub fn room(&self) -> Option<&str> {
        self.room.as_deref()
    }

    pub fn leave(&mut self) {
        self.json(json!({ "type": "leave" }));
        self.out();
    }

    /// In no room, whoever decided it. An answer that is still on its way is for nobody.
    fn out(&mut self) {
        (self.room, self.watching, self.asking) = (None, false, None);
        if self.hub.take().is_some() {
            self.delay = Delay::default();
        }
        self.chat = if self.chat == Chat::Menu { Chat::Menu } else { Chat::Neither };
        self.past.clear();
        self.others.clear();
    }

    /// Leaves the match, and comes back once the server has been told.
    pub fn close(mut self) {
        if self.room.is_some() {
            self.leave();
        }
        self.hang_up();
        let until = Instant::now() + FAREWELL;
        while let Some(thread) = &self.thread
            && !thread.is_finished()
            && Instant::now() < until
        {
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn hang_up(&mut self) {
        // The thread says what was still to be said and sees the closed channel then.
        let (dead, _) = channel();
        drop(std::mem::replace(&mut self.say, dead));
        let _ = self.poller.notify();
    }

    pub fn vote(&self, map: &str) {
        self.json(json!({ "type": "vote", "mapId": map }));
    }

    /// Everybody else sees it, if we stand there alive and it is not too soon.
    pub fn taunt(&self) {
        self.json(json!({ "type": "taunt" }));
    }

    pub fn chat(&self, text: &str) {
        self.json(json!({ "type": "chat", "text": text }));
    }

    /// Our own pose at one of our ticks.
    /// `stick`: where it was since the last one, if it was all that turned the view.
    pub fn upload(&self, pos: [f64; 3], yaw: f64, pitch: f64, tick: u32, flags: u8, stick: Option<[u8; 8]>) {
        self.tell(Say::Upload(encode_upload(pos, once_round(yaw), pitch, tick, flags), stick));
    }

    /// What we aim with: "keys" or "pad". The others see it beside our name.
    pub fn aims(&mut self, kind: &'static str) {
        if kind != self.aim && self.status == Status::Online {
            self.aim = kind;
            self.json(json!({ "type": "aim", "kind": kind }));
        }
    }

    /// How our stick is set, before the first upload that has one. Said again in every new match.
    pub fn stick(&mut self, set: &serde_json::Value) {
        if self.stick.as_ref() != Some(set) {
            self.stick = Some(set.clone());
            self.json(json!({ "type": "stick", "settings": set }));
        }
    }

    /// A shot, and the moment of the past it was aimed in. The server turns everybody back to it.
    pub fn shoot(&self, from: [f64; 3], dir: [f64; 3], reach: f64) {
        self.tell(Say::Shot(Shot { from, dir, reach, seen: self.shown }));
    }

    /// The others are drawn where they might be, for no newer snapshot came. What a shot seems to hit
    /// then, the server may see elsewhere.
    pub fn guessing(&self) -> bool {
        self.past.guesses(self.shown)
    }

    /// Shots and hits of somebody, 0 and 0 before the first one.
    pub fn tally(&self, id: &Id) -> (u32, u32) {
        self.tallies.get(id).copied().unwrap_or_default()
    }

    fn drawn_at(&self, now: f64) -> f64 {
        self.clock.server(now) - self.delay.ms()
    }

    /// What the server's clock shows, in its milliseconds.
    pub fn server_now(&self) -> f64 {
        self.clock.server(now_ms())
    }

    /// Seconds until the others are drawn where they were when this happened: we are told of a shot
    /// before the bodies get there. Without a time it has only just happened.
    pub fn until_shown(&self, t: Option<f64>) -> f64 {
        let t = t.unwrap_or_else(|| self.server_now() - self.clock.rtt() / 2.0);
        ((t - self.shown) / 1000.0).clamp(0.0, 1.0)
    }

    /// Seconds that we are ahead of the others on our own screen.
    pub fn ahead(&self) -> f64 {
        (self.delay.ms() + self.clock.rtt() / 2.0) / 1000.0
    }

    /// Seconds from now until a time of the server, 0 once it is over.
    pub fn until(&self, server: f64) -> f64 {
        ((server - self.clock.server(now_ms())) / 1000.0).max(0.0)
    }

    /// The server says when a match begins, and no more once it has.
    fn resumes(&mut self, at: f64) {
        self.resume_at = at;
        if at > 0.0 {
            self.live_at = at;
        }
    }

    /// Milliseconds since the match went live, the same for everybody in it.
    pub fn live_ms(&self) -> f64 {
        if self.live_at > 0.0 { (self.server_now() - self.live_at).max(0.0) } else { 0.0 }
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
        self.poll_through(events, &[]);
    }

    /// The same on a map with these doors, which the others go through as well.
    pub fn poll_through(&mut self, events: &mut Vec<Event>, ways: &[DoorWay]) {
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
        if self.status == Status::Online && self.card_due.take_if(|due| now >= *due).is_some() {
            self.show_card();
        }
        let mut rows = std::mem::take(&mut self.rows);
        self.shown = self.drawn_at(now);
        self.past.at(self.shown, ways, &mut rows);
        self.others.clear();
        let team = |id: &Id| self.profiles.get(id).and_then(|p| p.team);
        self.others.extend(rows.iter().filter(|r| Some(r.id) != self.me).map(|r| Other { row: *r, team: team(&r.id) }));
        self.rows = rows;
    }

    fn answered(&mut self, what: Asked, room: String, events: &mut Vec<Event>) {
        self.paid();
        if self.asking.take_if(|a| *a == what).is_some() {
            events.push(Event::Room(room));
        }
    }

    /// One answer less is owed.
    fn paid(&mut self) {
        self.owes = self.owes.saturating_sub(1);
    }

    fn hear(&mut self, heard: Heard, events: &mut Vec<Event>) {
        match heard {
            Heard::Up => {
                // Asked before, it is never answered now; but for our place we are about to ask.
                let owes = u32::from(self.room.is_some() || self.hub.is_some());
                (self.status, self.ping_due, self.owes) = (Status::Online, 0.0, owes);
                (self.clock, self.delay) = (Clock::default(), Delay::default());
                self.past.clear();
                self.tell(Say::Text(self.hello.clone()));
                if !self.crosshair.is_empty() {
                    self.tell_crosshair();
                }
                self.show_card();
                match &self.room {
                    // Nobody's place is kept there.
                    _ if self.hub.is_some() => self.enter_hub(),
                    Some(room) if self.watching => self.json(json!({ "type": "spectate", "roomId": room })),
                    // Our place is kept for a while.
                    Some(room) => self.json(json!({ "type": "resume", "token": self.token, "roomId": room })),
                    None => {}
                }
            }
            Heard::Down(why) => {
                self.status = Status::Lost(why);
                self.past.clear();
            }
            Heard::State(state, at) => {
                let (at, t) = (at as f64 / 1e6, state.t);
                let rested = self.past.newest().is_some_and(|last| self.delay.rested(t - last.t));
                // One that comes too late says nothing about the score or the start of the match either.
                if !self.past.push(state) {
                    return;
                }
                let Some(state) = self.past.newest() else { return };
                let resume_at = state.resume_at;
                for row in &state.players {
                    self.scores.insert(row.id, (row.frags, row.deaths, row.ping));
                    if Some(row.id) == self.me {
                        self.mine = Some(*row);
                    }
                }
                self.resumes(resume_at);
                if self.clock.seeded() && !rested {
                    self.delay.arrived(self.clock.server(at) - t, at);
                }
            }
            // What is said in a match is no page's business.
            Heard::Page(message) if self.chat != Chat::Menu && message["type"] == "chat" => {}
            Heard::Page(message) => {
                let mut came = None;
                match message["type"].as_str() {
                    Some("chat-history") => self.chat = Chat::Menu,
                    Some("joined") => came = self.came_in(&message),
                    // The server means it: we don't come back by ourselves.
                    Some("hub-out") => self.out(),
                    _ => {}
                }
                events.push(Event::Page(message));
                events.extend(came);
            }
            Heard::Message(message, at) => self.read(*message, at as f64 / 1e6, events),
        }
    }

    /// Else we left while this was on its way, and the server heard so since.
    fn ours(&self, room: &str) -> bool {
        self.room.as_ref().is_some_and(|r| r.eq_ignore_ascii_case(room))
    }

    /// Another match: nothing of the last one counts any more, nor where people were in it.
    fn fresh(&mut self) {
        (self.mine, self.hill) = (None, None);
        self.scores.clear();
        self.tallies.clear();
        self.past.clear();
        self.others.clear();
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
                self.tallies = players.iter().map(|p| (p.id, (p.shots, p.landed))).collect();
                self.profiles = players.into_iter().map(|p| (p.id, p)).collect();
                self.scores.retain(|id, _| self.profiles.contains_key(id));
                self.team = self.me.and_then(|me| self.profiles.get(&me)).and_then(|p| p.team);
                return;
            }
            FromServer::HubMeta { players } => {
                self.profiles.extend(players.into_iter().map(|p| (p.id, p)));
                return;
            }
            FromServer::PeerLeft { client_id } => {
                if self.hub.is_some() {
                    self.past.forget(&client_id);
                }
                self.profiles.remove(&client_id);
                self.scores.remove(&client_id);
                self.tallies.remove(&client_id);
                if self.hub.is_none() {
                    return;
                }
                // Its pages know people who have not stood anywhere yet, and would keep them for ever.
                Event::Page(json!({ "type": "hub-left", "id": client_id.as_str() }))
            }
            FromServer::Tally { shots, landed } => {
                self.me.map(|me| self.tallies.insert(me, (shots, landed)));
                return;
            }
            FromServer::Joined(joined) => {
                self.paid();
                if self.watching || !self.ours(&joined.room_id) {
                    return;
                }
                (self.room, self.chat) = (Some(joined.room_id.clone()), Chat::Match);
                // In another match how the stick is set is said again.
                (self.assist, self.stick) = (joined.assist.clone(), None);
                self.fresh();
                (self.mode, self.team, self.rules) = (joined.mode, joined.team, joined.rules.clone());
                self.resumes(joined.resume_at.unwrap_or(0.0));
                Event::Joined(joined)
            }
            FromServer::Assist { assist } => {
                self.assist = Some(assist);
                return;
            }
            FromServer::Spectating(watched) => {
                self.paid();
                if !self.watching || !self.ours(&watched.room_id) {
                    return;
                }
                self.fresh();
                self.chat = Chat::Match;
                (self.mode, self.team, self.rules) = (watched.mode, None, watched.rules.clone());
                self.resume_at = 0.0;
                Event::Watching(watched)
            }
            failed @ (FromServer::SpectateFailed {} | FromServer::SpectateEnded {}) => {
                if matches!(failed, FromServer::SpectateFailed {}) {
                    self.paid();
                }
                if !self.watching {
                    return;
                }
                self.out();
                Event::Refused("gone".into(), None)
            }
            FromServer::Rooms { rooms } => {
                // Only the menu is told of them.
                self.chat = Chat::Menu;
                Event::Rooms(rooms)
            }
            FromServer::Created { room_id } => return self.answered(Asked::Ours, room_id, events),
            FromServer::Matched { room_id, .. } => return self.answered(Asked::Match, room_id, events),
            FromServer::JoinFailed { reason, why } => {
                self.paid();
                // Nobody waits for that one any more. On the way to the Drive-in only the last answer is about
                // that: the others are to what was asked before it.
                let hub = self.hub.is_some() && self.owes == 0;
                if !hub && (self.hub.is_some() || self.room.is_none() && self.asking.is_none()) {
                    return;
                }
                self.out();
                Event::Refused(reason, why)
            }
            // The server throws out whoever does nothing, and closes the line behind them. Coming
            // back by ourselves would undo it.
            FromServer::Error { message } if message.to_lowercase().contains("inactivity") => {
                self.out();
                Event::Refused("afk".into(), None)
            }
            FromServer::Error { message } => Event::Trouble(message),
            FromServer::Match(rules) => {
                self.rules = rules;
                return;
            }
            FromServer::Hill(hill) => {
                self.hill = Some(hill);
                return;
            }
            FromServer::Kill(kill) => Event::Kill(Box::new(kill)),
            FromServer::Respawn(to) => Event::Moved(to),
            FromServer::Beam { id, ox, oy, oz, ex, ey, ez, shots, landed, t } => {
                if let Some(shots) = shots {
                    self.tallies.insert(id, (shots, landed));
                }
                Event::Beam { by: id, from: [ox, oy, oz], to: [ex, ey, ez], t }
            }
            FromServer::Taunt { id, look } => Event::Taunt { by: id, look },
            FromServer::Chat(_) if self.chat != Chat::Match => return,
            FromServer::Chat(said) => Event::Chat(said),
            FromServer::VoteStart {
                options,
                modes,
                ends_at,
                winner_id,
                winner_team,
                standings,
                by,
                play,
                cards,
                ..
            } => {
                let order = standings.iter().map(|s| s.id).collect();
                for Standing { id, frags, deaths, shots, landed } in standings {
                    let ping = self.scores.get(&id).map_or(0, |s| s.2);
                    self.scores.insert(id, (frags, deaths, ping));
                    self.tallies.insert(id, (shots, landed));
                    if let Some(mine) = self.mine.as_mut().filter(|m| m.id == id) {
                        (mine.frags, mine.deaths) = (frags, deaths);
                    }
                }
                let mode = |i: usize| modes.as_ref().and_then(|m| m.get(i)).copied().unwrap_or(self.mode);
                let maps = options.into_iter().enumerate().map(|(i, map)| (map, mode(i))).collect();
                let cards =
                    cards.into_iter().filter_map(|(who, card)| Some((Id::new(who.as_bytes())?, card))).collect();
                Event::Vote { maps, ends_at, winner: winner_id, winner_team, order, by: votes(by), play, cards }
            }
            FromServer::VoteUpdate { by, .. } => Event::Votes(votes(by)),
            FromServer::VoteResult { map_id, mode, team, resume_at, spawn } => {
                self.resumes(resume_at);
                if let Some(mode) = mode {
                    (self.mode, self.team) = (mode, team);
                }
                self.fresh();
                Event::NextMap { map: map_id, resume_at, spawn }
            }
            FromServer::Unknown => return,
        });
    }
}

/// Whoever keeps turning one way gets further from 0 all the time, and beyond 1000 the server takes it
/// for nonsense.
fn once_round(yaw: f64) -> f64 {
    if yaw.abs() > PI { (yaw + PI).rem_euclid(TAU) - PI } else { yaw }
}

fn votes(by: std::collections::BTreeMap<String, String>) -> Vec<(Id, String)> {
    by.into_iter().filter_map(|(who, map)| Some((Id::new(who.as_bytes())?, map))).collect()
}

impl Drop for Client {
    fn drop(&mut self) {
        self.hang_up();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One whose line leads nowhere. What the server says is put into its mouth.
    fn client() -> Client {
        Client::connect("ws://127.0.0.1:1/none", &[], None).unwrap()
    }

    fn says(client: &mut Client, words: serde_json::Value) -> Vec<Event> {
        let mut events = Vec::new();
        client.read(serde_json::from_value(words).unwrap(), 0.0, &mut events);
        events
    }

    fn joined(room: &str) -> serde_json::Value {
        json!({ "type": "joined", "roomId": room, "mode": "ffa", "mapId": "causeway",
            "spawn": { "x": 1, "y": 2, "z": 3, "yaw": 0.5 } })
    }

    #[test]
    fn two_hundred_times_round_is_once() {
        assert_eq!(once_round(-3.1), -3.1);
        assert!((once_round(1.0 - 400.0 * PI) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_line_is_free_again_once_every_question_is_answered() {
        let failed = || json!({ "type": "join-failed", "reason": "gone" });
        let mut client = client();
        client.join("AB");
        assert!(client.owes(), "the refusal of this one would look like that of the next");
        assert!(matches!(says(&mut client, failed())[..], [Event::Refused(..)]) && !client.owes());
        client.join("AB");
        client.leave();
        assert!(client.owes());
        assert!(says(&mut client, failed()).is_empty() && !client.owes(), "we had left already");
        client.watch("CD");
        assert!(client.owes());
        says(&mut client, json!({ "type": "spectate-failed" }));
        assert!(!client.owes());
        client.quick_match(None, "causeway");
        says(&mut client, json!({ "type": "matched", "roomId": "EF" }));
        client.join("EF");
        assert!(client.owes());
        says(&mut client, joined("EF"));
        assert!(!client.owes());
    }

    /// Too often, or too many at once: whoever waits for the Drive-in is told.
    #[test]
    fn the_drive_in_can_be_refused() {
        let failed = || json!({ "type": "join-failed", "reason": "rate" });
        let mut client = client();
        client.drive_in(None);
        assert!(matches!(&says(&mut client, failed())[..], [Event::Refused(why, None)] if why == "rate"));
        assert!(client.hub.is_none() && !client.owes(), "and does not ask again on the next line");
        assert!(says(&mut client, failed()).is_empty());
        client.join("AB");
        client.drive_in(None);
        assert!(says(&mut client, failed()).is_empty() && client.hub.is_some(), "that was about the match");
        assert!(matches!(says(&mut client, failed())[..], [Event::Refused(..)]));
    }

    #[test]
    fn who_leaves_the_drive_in_is_told_to_its_pages() {
        let mut client = client();
        let left = || json!({ "type": "peer-left", "clientId": "abc" });
        assert!(says(&mut client, left()).is_empty());
        client.drive_in(None);
        assert!(
            matches!(&says(&mut client, left())[..], [Event::Page(m)] if m["type"] == "hub-left" && m["id"] == "abc")
        );
    }

    #[test]
    fn an_answer_after_we_left_is_for_nobody() {
        let mut client = client();
        client.quick_match(None, "causeway");
        assert!(matches!(says(&mut client, json!({ "type": "matched", "roomId": "AB" }))[..], [Event::Room(_)]));
        client.join("AB");
        client.leave();
        assert!(says(&mut client, joined("AB")).is_empty());
        client.quick_match(None, "causeway");
        client.leave();
        assert!(says(&mut client, json!({ "type": "matched", "roomId": "AB" })).is_empty());
        client.join("CD");
        assert!(says(&mut client, joined("AB")).is_empty());
        let events = says(&mut client, joined("CD"));
        assert!(matches!(&events[..], [Event::Joined(j)] if j.spawn.yaw == Some(0.5)));
        assert_eq!(client.room(), Some("CD"));
    }

    /// Or the code of a private match would be taken for that of an open one.
    #[test]
    fn an_answer_is_for_the_question_it_was_asked() {
        let mut client = client();
        client.create("causeway", Mode::Ffa, false, 8, false);
        client.quick_match(None, "causeway");
        assert!(client.owes() && says(&mut client, json!({ "type": "created", "roomId": "AB" })).is_empty());
        client.join("AB");
        client.quick_match(None, "causeway");
        assert!(says(&mut client, joined("AB")).is_empty(), "we no longer want to go there");
        assert!(matches!(says(&mut client, json!({ "type": "matched", "roomId": "CD" }))[..], [Event::Room(_)]));
        assert!(client.owes(), "of the two for any match one is still to be answered");
        says(&mut client, json!({ "type": "matched", "roomId": "EF" }));
        assert!(!client.owes());
        client.quick_match(None, "causeway");
        client.leave();
        assert!(client.owes(), "whoever asks now gets the answer to that");
    }

    #[test]
    fn chat_belongs_to_where_it_was_said() {
        let mut client = client();
        let line = json!({ "type": "chat", "id": 7, "name": "pal", "text": "hi", "guest": false });
        let hears = |client: &mut Client| {
            let mut events = Vec::new();
            client.hear(Heard::Page(line.clone()), &mut events);
            client.hear(Heard::Message(serde_json::from_value(line.clone()).unwrap(), 0), &mut events);
            events
        };
        let paged = |events: Vec<Event>| matches!(&events[..], [Event::Page(m)] if m["id"] == 7);
        assert!(paged(hears(&mut client)), "on the pages");
        client.join("AB");
        assert!(paged(hears(&mut client)), "we have only asked to go there");
        says(&mut client, joined("AB"));
        assert!(matches!(&hears(&mut client)[..], [Event::Chat(said)] if said.text == "hi"), "in the match");
        client.leave();
        assert!(hears(&mut client).is_empty(), "somebody there spoke before the server heard of it");
        says(&mut client, json!({ "type": "rooms", "rooms": [] }));
        assert!(paged(hears(&mut client)));
    }

    #[test]
    fn whoever_was_thrown_out_does_not_come_back_alone() {
        let mut client = client();
        client.join("AB");
        says(&mut client, joined("AB"));
        let events = says(&mut client, json!({ "type": "error", "message": "Kicked for inactivity" }));
        assert!(matches!(&events[..], [Event::Refused(why, None)] if why == "afk"));
        assert_eq!(client.room(), None, "so nothing is resumed");
        let events = says(&mut client, json!({ "type": "error", "message": "Slow down" }));
        assert!(matches!(events[..], [Event::Trouble(_)]));
    }

    #[test]
    fn who_watches_is_no_player() {
        let mut client = client();
        let watched = |room: &str| {
            json!({ "type": "spectating", "roomId": room, "mode": "tdm", "mapId": "causeway", "state": "active",
                "fragLimit": 40, "endsAt": 0, "overtime": false })
        };
        client.watch("ab");
        assert!(says(&mut client, joined("AB")).is_empty());
        let events = says(&mut client, watched("AB"));
        assert!(matches!(&events[..], [Event::Watching(w)] if w.map_id == "causeway"));
        assert_eq!((client.mode, client.team, client.rules.frag_limit), (Mode::Tdm, None, 40));
        let events = says(&mut client, json!({ "type": "spectate-ended" }));
        assert!(matches!(&events[..], [Event::Refused(why, None)] if why == "gone"));
        assert!(says(&mut client, watched("AB")).is_empty(), "we left");
        assert!(says(&mut client, json!({ "type": "spectate-failed", "reason": "gone" })).is_empty());
    }

    #[test]
    fn the_hill_is_this_matchs() {
        let mut client = client();
        client.join("AB");
        let there = json!({ "type": "joined", "roomId": "AB", "mode": "hill", "mapId": "causeway", "teams": true,
            "spawn": { "x": 1, "y": 2, "z": 3 } });
        says(&mut client, there);
        assert_eq!((client.mode, client.rules.teams), (Mode::Hill, true));
        let hill = json!({ "type": "hill", "hill": { "id": "north-gate", "x": 0, "y": 6, "z": -24, "w": 7, "d": 6 },
            "next": null, "movesAt": 45000, "by": "them", "team": 1, "contested": false, "vs": null });
        assert!(says(&mut client, hill).is_empty());
        let hill = client.hill.as_ref().expect("the server said so");
        assert_eq!((hill.hill.z, hill.by, hill.team), (-24.0, Id::new(b"them"), Some(1)));
        says(&mut client, json!({ "type": "vote-result", "mapId": "library", "mode": "ffa", "resumeAt": 9 }));
        assert!(client.hill.is_none());
    }

    #[test]
    fn the_server_counts_shots() {
        let mut client = client();
        client.join("AB");
        says(&mut client, json!({ "type": "welcome", "clientId": "me", "serverTime": 0 }));
        says(&mut client, joined("AB"));
        let [me, them] = ["me", "them"].map(|n| Id::new(n.as_bytes()).unwrap());
        says(
            &mut client,
            json!({ "type": "meta", "players": [{ "id": "me", "name": "A" },
            { "id": "them", "name": "B", "shots": 9, "landed": 3 }] }),
        );
        says(&mut client, json!({ "type": "tally", "shots": 4, "landed": 1 }));
        says(
            &mut client,
            json!({ "type": "beam", "id": "them", "ox": 0, "oy": 0, "oz": 0, "ex": 0, "ey": 0,
            "ez": 1, "shots": 10, "landed": 4 }),
        );
        assert_eq!((client.tally(&me), client.tally(&them)), ((4, 1), (10, 4)));
        // The last kill is in no snapshot any more.
        let vote = json!({ "type": "vote-start", "options": ["library"], "endsAt": 5, "by": { "them": "library" },
            "standings": [{ "id": "them", "frags": 25, "deaths": 2, "shots": 11, "landed": 5 }],
            "cards": { "them": { "level": 7 } } });
        let events = says(&mut client, vote);
        assert!(matches!(&events[..], [Event::Vote { by, cards, .. }] if by.len() == 1 && cards[0].0 == them));
        assert_eq!((client.scores[&them], client.tally(&them)), ((25, 2, 0), (11, 5)));
        says(&mut client, json!({ "type": "vote-result", "mapId": "library", "resumeAt": 9 }));
        assert_eq!((client.scores.len(), client.tally(&them)), (0, (0, 0)));
    }
}
