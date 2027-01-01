//! The thread that talks to Discord. It sleeps until the game has news, Discord has something to say, or
//! a moment has come that it waits for; without Discord it looks for it once a minute.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::activity::{Activity, Plain, Time};
use crate::frame::{self, Frame};
use crate::pipe::{Alarm, Line};
use crate::{Clock, join, text};

/// Discord takes a frame at once or not at all.
const PATIENCE: Duration = Duration::from_millis(250);
/// Of five states in a row, one may take the last away.
const CLEARS: u32 = 4;
/// More than this in a minute is not Discord.
const MUCH: usize = 1 << 20;
const MINUTE: Duration = Duration::from_secs(60);
/// What Discord tells us of by itself: a friend let us in, and somebody asks to come in.
const TELLS: [&str; 2] = ["ACTIVITY_JOIN", "ACTIVITY_JOIN_REQUEST"];

pub(crate) enum Message {
    /// None: nothing is shown, and Discord is left alone.
    Show(Option<Box<Told>>),
    /// Hear what Discord has to say, whatever is shown.
    Listen,
    /// Whoever asked may come in, or not.
    Answer(String, bool),
    Quit,
}

pub(crate) struct Told {
    pub activity: Activity,
    pub clock: Option<Clock>,
    pub at: Instant,
}

/// What came of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum News {
    Ready,
    /// Discord took what was sent last.
    Taken,
    /// Discord does not show it, for this reason.
    Refused(String),
    Lost(String),
    /// The player wants to join a friend: the code of the match.
    Join(String),
    /// Somebody on Discord wants to come into our match.
    Asks {
        id: String,
        name: String,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct Pace {
    /// From one status to the next. Discord takes five in 20 seconds; this leaves one to clear it.
    pub every: Duration,
    /// A state counts once it has lasted this long, so that a menu on the way to a match does not.
    pub settle: Duration,
    /// The first and last part of a match in which nothing at all happens here.
    pub quiet: Duration,
    /// How long Discord may think about a handshake.
    pub answer: Duration,
    /// How long a player who shows nothing is there for Discord after [`crate::Presence::listen`]. It
    /// forgets a friend's invitation after three minutes.
    pub listen: Duration,
    /// Before the next try, longer each time.
    pub again: [Duration; 5],
}

impl Default for Pace {
    fn default() -> Pace {
        let ms = Duration::from_millis;
        Pace {
            every: ms(5000),
            settle: ms(1000),
            quiet: ms(1000),
            answer: ms(5000),
            listen: 3 * MINUTE,
            again: [2, 5, 10, 30, 60].map(Duration::from_secs),
        }
    }
}

struct Call {
    line: Line,
    since: Instant,
    /// It has answered the handshake.
    ready: bool,
    /// What came and is no whole frame yet.
    heard: Vec<u8>,
    /// Bytes that came since then.
    lately: (Instant, usize),
    /// What Discord was sent last.
    shown: Option<Value>,
    plain: Plain,
}

pub(crate) struct Worker {
    application: String,
    places: Vec<PathBuf>,
    pace: Pace,
    inbox: Receiver<Message>,
    alarm: Alarm,
    news: Box<dyn Fn(News)>,
    told: Option<Box<Told>>,
    /// Discord is listened to until then.
    listens: Option<Instant>,
    /// For those who asked on this line to come into this match.
    answers: Vec<(String, bool)>,
    /// Since when there is something Discord has not been told.
    unsaid: Option<Instant>,
    call: Option<Call>,
    /// The last status sent, on any line.
    sent: Option<Instant>,
    /// When one was last taken away on leaving.
    cleared: Option<Instant>,
    tries: usize,
    again: Option<Instant>,
}

impl Worker {
    pub fn new(
        application: String,
        places: Vec<PathBuf>,
        pace: Pace,
        inbox: Receiver<Message>,
        alarm: Alarm,
        news: Box<dyn Fn(News)>,
    ) -> Worker {
        Worker {
            application,
            places,
            pace,
            inbox,
            alarm,
            news,
            told: None,
            listens: None,
            answers: Vec::new(),
            unsaid: None,
            call: None,
            sent: None,
            cleared: None,
            tries: 0,
            again: None,
        }
    }

    /// Until the game closes.
    pub fn work(mut self) {
        while self.read_inbox() {
            let now = Instant::now();
            if let Some(until) = self.quiet_until(now) {
                self.alarm.wait(None, Some(until));
                continue;
            }
            let until = self.step(now);
            self.alarm.wait(self.call.as_ref().map(|c| &c.line), until);
        }
        self.hang_up();
    }

    /// Keeps the newest state. False when the game closes.
    fn read_inbox(&mut self) -> bool {
        loop {
            match self.inbox.try_recv() {
                Ok(Message::Show(told)) => {
                    let way_in =
                        |told: &Option<Box<Told>>| told.as_ref().and_then(|t| t.activity.way_in().map(str::to_owned));
                    if way_in(&told) != way_in(&self.told) {
                        self.answers.clear();
                    }
                    self.told = told;
                    self.unsaid.get_or_insert_with(Instant::now);
                }
                Ok(Message::Listen) => {
                    self.listens = Some(Instant::now() + self.pace.listen);
                    // It has just started us, so it is there.
                    self.again = None;
                }
                // Without the line they asked on there is nobody to answer.
                Ok(Message::Answer(id, yes)) if self.call.as_ref().is_some_and(|c| c.ready) => {
                    self.answers.push((id, yes));
                }
                Ok(Message::Answer(..)) => {}
                Err(TryRecvError::Empty) => return true,
                Ok(Message::Quit) | Err(TryRecvError::Disconnected) => return false,
            }
        }
    }

    /// The end of the stretch around a match's start or end that we are in.
    fn quiet_until(&self, now: Instant) -> Option<Instant> {
        let told = self.told.as_ref()?;
        let clock = told.clock?;
        let (start, quiet) = (told.at + clock.starts_in, self.pace.quiet);
        // Told in the middle of a match, some or all of its first part is over.
        let over = if clock.starts_in.is_zero() { clock.played } else { Duration::ZERO };
        // Frames are not exact, and a write takes a moment too.
        let spare = quiet / 4;
        let around = |from: Instant, to: Instant| (from <= now + spare && now < to).then_some(to);
        let end = clock.left.map(|left| start + left);
        around(start, start + quiet.saturating_sub(over))
            .or_else(|| end.and_then(|end| around(end.checked_sub(quiet)?, end + spare)))
    }

    /// Does what is due. When there is more to do, says when.
    fn step(&mut self, now: Instant) -> Option<Instant> {
        self.listens.take_if(|until| *until <= now);
        if self.told.is_none() && self.listens.is_none() {
            self.hang_up();
            return None;
        }
        if self.call.is_none() {
            if self.places.is_empty() {
                return None;
            }
            if self.again.is_none_or(|again| now >= again) {
                self.dial(now);
            }
        }
        if let Err(why) = self.listen(now).and_then(|()| self.speak(now)) {
            self.lose(now, why);
        }
        let next = match &self.call {
            None => self.again,
            Some(call) if !call.ready => Some(call.since + self.pace.answer),
            Some(_) => self.due(),
        };
        // Then a player who shows nothing is left alone again.
        next.into_iter().chain(self.listens.filter(|_| self.told.is_none())).min()
    }

    /// The first pipe that somebody holds the other end of.
    fn dial(&mut self, now: Instant) {
        let found = self.places.iter().enumerate().find_map(|(i, place)| Some((i, Line::open(place).ok()?)));
        let Some((at, line)) = found else {
            return self.wait_longer(now);
        };
        // Should this one stay silent, the others are tried before it.
        self.places.rotate_left(at);
        self.call = Some(Call {
            line,
            since: now,
            ready: false,
            heard: Vec::new(),
            lately: (now, 0),
            shown: None,
            plain: Plain::Full,
        });
        let hello = json!({"v": 1, "client_id": self.application});
        if let Err(why) = self.write(&Frame::json(frame::HANDSHAKE, &hello)) {
            self.lose(now, why);
        }
    }

    fn listen(&mut self, now: Instant) -> Result<(), String> {
        let answer = self.pace.answer;
        while let Some(call) = &mut self.call {
            let n = call.line.read(&mut call.heard).map_err(|e| format!("Discord is gone: {e}"))?;
            if now >= call.lately.0 + MINUTE {
                call.lately = (now, 0);
            }
            call.lately.1 += n;
            if call.lately.1 > MUCH {
                return Err("Discord does not stop talking".into());
            }
            while let Some(frame) = self.call.as_mut().map_or(Ok(None), |c| Frame::take(&mut c.heard))? {
                self.hear(frame)?;
            }
            if n == 0 {
                break;
            }
        }
        match &self.call {
            Some(call) if !call.ready && now >= call.since + answer => Err("Discord does not answer".into()),
            _ => Ok(()),
        }
    }

    fn hear(&mut self, frame: Frame) -> Result<(), String> {
        match frame.op {
            frame::PING => {
                return self.write(&Frame { op: frame::PONG, ..frame });
            }
            frame::FRAME | frame::CLOSE => {}
            _ => return Ok(()),
        }
        let body: Value = serde_json::from_slice(&frame.body).map_err(|_| "Discord sent no JSON")?;
        let why = |of: &Value| of["message"].as_str().and_then(text::piece).unwrap_or_else(|| "no reason".into());
        if frame.op == frame::CLOSE {
            return Err(format!("Discord hung up: {}", why(&body)));
        }
        // Before it has said hello nobody can be in our match or theirs.
        let ready = self.call.as_ref().is_some_and(|c| c.ready);
        match (body["evt"].as_str(), body["cmd"].as_str()) {
            (Some("READY"), _) => {
                let Some(call) = self.call.as_mut().filter(|c| !c.ready) else {
                    return Ok(());
                };
                call.ready = true;
                self.unsaid.get_or_insert_with(Instant::now);
                for what in TELLS {
                    self.write(&command("SUBSCRIBE", Some(what), json!({})))?;
                }
                (self.news)(News::Ready);
            }
            (Some("ERROR"), cmd) => {
                if let Some(call) = self.call.as_mut().filter(|c| cmd == Some("SET_ACTIVITY") && c.shown.is_some())
                    && let Some(plain) = call.plain.next()
                {
                    // Some older version, or a newer one with other rules.
                    (call.plain, call.shown) = (plain, None);
                    self.unsaid.get_or_insert_with(Instant::now);
                }
                (self.news)(News::Refused(why(&body["data"])));
            }
            (Some("ACTIVITY_JOIN"), Some("DISPATCH")) if ready => {
                if let Some(code) = body["data"]["secret"].as_str().and_then(join::read) {
                    (self.news)(News::Join(code));
                }
            }
            (Some("ACTIVITY_JOIN_REQUEST"), Some("DISPATCH")) if ready => {
                let user = &body["data"]["user"];
                let name = ["global_name", "username"].iter().find_map(|k| text::piece(user[*k].as_str()?));
                let id = user["id"].as_str().filter(|id| id.len() <= 20 && id.bytes().all(|b| b.is_ascii_digit()));
                if let Some(id) = id.filter(|id| !id.is_empty()) {
                    (self.news)(News::Asks { id: id.into(), name: name.unwrap_or_else(|| "Somebody".into()) });
                }
            }
            (_, Some("SET_ACTIVITY")) => (self.news)(News::Taken),
            _ => {}
        }
        Ok(())
    }

    /// When the state that is waiting may go. One change after the other cannot put it off for ever.
    fn due(&self) -> Option<Instant> {
        let unsaid = self.unsaid?;
        // That there is nothing to show any more goes at once.
        let settled = self.told.as_ref().map_or(unsaid, |t| (t.at + self.pace.settle).min(unsaid + self.pace.every));
        Some(self.sent.map_or(settled, |sent| settled.max(sent + self.pace.every)))
    }

    fn speak(&mut self, now: Instant) -> Result<(), String> {
        let Some(call) = self.call.as_ref().filter(|c| c.ready) else { return Ok(()) };
        let (plain, shown) = (call.plain, call.shown.is_some());
        let way_in = self.told.as_ref().is_some_and(|t| t.activity.way_in().is_some());
        for (id, yes) in std::mem::take(&mut self.answers) {
            let yes = yes && way_in;
            let what = if yes { "SEND_ACTIVITY_JOIN_INVITE" } else { "CLOSE_ACTIVITY_JOIN_REQUEST" };
            self.write(&command(what, None, json!({"user_id": id})))?;
        }
        if self.due().is_none_or(|due| now < due) {
            return Ok(());
        }
        self.unsaid = None;
        let activity = self.told.as_ref().map(|t| t.activity.json(t.clock.map(|clock| time(clock, t.at)), plain));
        if self.call.as_ref().is_some_and(|c| c.shown == activity) || activity.is_none() && !shown {
            return Ok(());
        }
        self.sent = Some(now);
        self.write(&set(activity.as_ref().unwrap_or(&Value::Null)))?;
        if let Some(call) = &mut self.call {
            call.shown = activity;
        }
        Ok(())
    }

    fn write(&mut self, frame: &Frame) -> Result<(), String> {
        let Some(call) = &mut self.call else {
            return Ok(());
        };
        call.line.write(&frame.bytes(), PATIENCE).map_err(|e| format!("Discord does not listen: {e}"))
    }

    fn lose(&mut self, now: Instant, why: String) {
        let Some(call) = self.call.take() else { return };
        self.answers.clear();
        if !call.ready {
            self.places.rotate_left(1);
        } else if now > call.since + MINUTE {
            // It was fine until now, so it was closed or started again.
            self.tries = 0;
        }
        self.wait_longer(now);
        (self.news)(News::Lost(why));
    }

    fn wait_longer(&mut self, now: Instant) {
        self.again = Some(now + self.pace.again[self.tries.min(self.pace.again.len() - 1)]);
        self.tries += 1;
    }

    /// Takes the status away and leaves.
    fn hang_up(&mut self) {
        // Closing the pipe clears it as well, should it have been said too often already.
        let now = Instant::now();
        let may = self.cleared.is_none_or(|cleared| now >= cleared + self.pace.every * CLEARS);
        if may && self.call.as_ref().is_some_and(|c| c.shown.is_some()) {
            self.cleared = Some(now);
            let _ = self.write(&set(&Value::Null));
        }
        self.answers.clear();
        (self.call, self.tries, self.again) = (None, 0, None);
    }
}

fn set(activity: &Value) -> Frame {
    command("SET_ACTIVITY", None, json!({"pid": std::process::id(), "activity": activity}))
}

fn command(name: &str, event: Option<&str>, args: Value) -> Frame {
    // Discord answers with the same word. Nobody here looks at it, but without one it is an error.
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos()).to_string();
    let mut body = json!({"cmd": name, "args": args, "nonce": nonce});
    if let Some(event) = event {
        body["evt"] = json!(event);
    }
    Frame::json(frame::FRAME, &body)
}

/// From the match's clock to the one on the wall.
fn time(clock: Clock, at: Instant) -> Time {
    let start = SystemTime::now() + clock.starts_in;
    let start = start.checked_sub(at.elapsed()).unwrap_or(start);
    let unix = |t: SystemTime| t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs_f64().round() as i64);
    match clock.left {
        Some(left) => Time::Until(unix(start + left)),
        None => Time::Since(unix(start.checked_sub(clock.played).unwrap_or(start))),
    }
}
