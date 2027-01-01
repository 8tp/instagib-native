//! `src/weekly-run.ts`: this week's challenge, as the range asks for it, and the way its runs take to the
//! server. What is sent is the tape, never a score. Nothing in here reaches the server: what is to be
//! asked comes out of [`Runs::due`], and `carry.rs` takes it there and brings the answer.

pub mod board;
mod carry;
mod kept;
mod post;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use crate::session::Session;
use crate::weekly::{Weekly, week_of, week_start};

pub(crate) use board::{Board, Place, next_up, top_lines};
pub use board::{Line, Next, Who};
pub(crate) use carry::Carry;
pub(crate) use kept::{Kept, Owner};

/// Seconds: a release takes the server away for a moment.
const AGAIN: [f64; 5] = [0.0, 2.0, 5.0, 10.0, 20.0];
/// And after those, for as long as the server would still take it.
const ON: f64 = 5.0;

/// What became of the last try.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeekNews {
    /// Also while the server is busy, or away for a moment.
    Saving,
    Saved(Stands),
    /// The best one was better.
    Kept(Stands),
    /// There is a newer version, whose rules are others.
    OldGame,
    /// No connection, gone.
    Away,
    /// The server did not take it.
    Refused,
    /// It went on for longer than the server takes one.
    TooLong,
    /// The server knows the account behind it no more: it waits for them to sign in again.
    SignedOut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stands {
    pub place: u32,
    pub of: u32,
    /// The place they would have with an account.
    pub guest: bool,
    pub paid: u64,
    /// It counts for the week that has just ended.
    pub over: bool,
}

impl WeekNews {
    pub fn stands(&self) -> Option<&Stands> {
        match self {
            WeekNews::Saved(s) | WeekNews::Kept(s) => Some(s),
            _ => None,
        }
    }

    pub fn is_guest(&self) -> bool {
        self.stands().is_some_and(|s| s.guest)
    }
}

/// Something the server is to be asked. The number is that of the try.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Want {
    Look,
    Start(u32, i64),
    Run(u32, String, Arc<[u8]>),
    /// Nobody yet, and a run is ready to be sent: from now on we are a guest, so that it has an owner.
    Guest(u32),
    /// How we stand in that week: a run was sent, and no word came back.
    Stand(u32, i64),
}

/// What it said.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Said {
    /// None: nothing came.
    Board(Option<Board>),
    Start(u32, Start),
    Run(u32, Run),
    Guest(u32),
    /// None: no answer.
    Stand(u32, Option<Board>),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Start {
    Ticket(String),
    /// It is another week there.
    Week(Option<i64>),
    Rules,
    /// Slow down, or no answer at all.
    Later,
    No,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Run {
    Taken {
        best: bool,
        paid: u64,
        me: Place,
    },
    Nobody,
    Rules,
    Later,
    /// No answer, and it may have it.
    Lost,
    Refused,
}

#[derive(Debug)]
enum Ticket {
    /// The how manieth time it is asked for, and from when on.
    Due(usize, f64),
    Asked(usize),
    /// And when it came.
    Here(String, f64),
    None,
}

#[derive(Debug)]
enum Sent {
    /// Until the ticket is here.
    Waits,
    /// Which go it is, from when on, and whether it is its second half: as the guest we have become.
    Due(usize, f64, bool),
    Asked(usize, bool),
    Nobody(usize),
    Becoming(usize),
    /// It may be there already: first we look, from when on …
    Doubt(usize, f64),
    /// … and we do.
    Looks(usize),
}

#[derive(Debug)]
struct Try {
    n: u32,
    week: Weekly,
    ticket: Ticket,
    tape: Option<(Arc<[u8]>, Sent)>,
    points: i64,
    /// It went out once and no word came back, so it may be there: every further go looks first.
    lost: bool,
}

impl Try {
    /// By our own time, which no wrong clock moves: when the server takes it no more.
    fn until(&self) -> Option<f64> {
        let (Ticket::Here(_, at), Some((tape, _))) = (&self.ticket, &self.tape) else { return None };
        Some(at + length(tape) + GRACE)
    }
}

/// `GRACE_MS` of `server/weekly.ts`, in seconds.
const GRACE: f64 = 60.0;

/// How many seconds after its ticket a run is over: that is fetched a second into it.
fn length(tape: &[u8]) -> f64 {
    let ticks = tape.get(1..5).and_then(|b| b.try_into().ok()).map_or(0, u32::from_le_bytes);
    f64::from(ticks) * ig_sim::constants::TICK_DT - 1.0
}

/// The server's clock, in milliseconds, when the run was over, going by its ticket. None: not one of its
/// tickets.
fn over(ticket: &str, tape: &[u8]) -> Option<f64> {
    let at: f64 = ticket.split('.').nth(1)?.parse().ok()?;
    at.is_finite().then(|| at + length(tape) * 1000.0)
}

#[derive(Debug, Default)]
pub struct Runs {
    /// On the board. Empty for a guest.
    pub(crate) name: String,
    /// Milliseconds the server's clock is before the one we are given: it says when Monday is.
    ahead: f64,
    clock: f64,
    now: f64,
    news: Option<WeekNews>,
    board: Option<Board>,
    lines: Vec<Line>,
    tries: u32,
    open: Vec<Try>,
    looks: bool,
    /// Which try was at the wrong week, and which one the server said it is.
    fix: Option<(u32, Option<i64>)>,
    /// The try that is on cannot count: start over.
    again: bool,
    /// What is to be kept in case the program ends is no longer what it was.
    changed: bool,
}

impl Runs {
    pub fn new(name: &str) -> Runs {
        Runs { name: name.into(), looks: true, ..Runs::default() }
    }

    fn week(&self, clock: f64) -> i64 {
        week_of(clock + self.ahead)
    }

    /// What a try that starts now is at.
    pub fn now(&self, clock: f64) -> Weekly {
        Weekly::of(self.week(clock))
    }

    pub fn news(&self) -> Option<&WeekNews> {
        self.news.as_ref()
    }

    /// The first ten, and us among them or under them.
    pub fn lines(&self) -> &[Line] {
        &self.lines
    }

    fn of(&self, on: &Weekly) -> Option<&Board> {
        self.board.as_ref().filter(|b| b.week == on.week)
    }

    fn me(&self, on: &Weekly) -> Option<Place> {
        self.of(on)?.me
    }

    pub fn best(&self, on: &Weekly) -> Option<f64> {
        self.me(on).map(|m| m.score)
    }

    /// What stands right above a score.
    pub fn next(&self, on: &Weekly, score: f64) -> Option<Next> {
        next_up(on, score, self.of(on), &self.name)
    }

    /// Something one did is still on its way to the server.
    pub(crate) fn is_sending(&self) -> bool {
        self.open.iter().any(|t| t.tape.is_some())
    }

    /// The same, and a word of it is to come any moment.
    pub(crate) fn is_arriving(&self) -> bool {
        let soon = self.now + 1.0;
        self.open.iter().filter_map(|t| Some((t.tape.as_ref()?, &t.ticket))).any(|((_, sent), ticket)| match sent {
            Sent::Waits => match ticket {
                Ticket::Due(_, at) => *at < soon,
                Ticket::Asked(_) | Ticket::Here(..) => true,
                Ticket::None => false,
            },
            Sent::Due(_, at, _) | Sent::Doubt(_, at) => *at < soon,
            _ => true,
        })
    }

    /// We are somebody else now. What the other did is not ours to send: that is given back.
    pub(crate) fn another(&mut self, theirs: &Owner) -> Vec<(Kept, f64)> {
        let (done, open) = std::mem::take(&mut self.open).into_iter().partition(|t| t.tape.is_some());
        self.open = open;
        (self.board, self.looks) = (None, true);
        self.lines.clear();
        if self.news != Some(WeekNews::OldGame) {
            self.news = None;
        }
        self.changed |= !done.is_empty();
        done.iter().filter_map(|t| Kept::of(t, theirs).map(|kept| (kept, t.until().unwrap_or(f64::MAX)))).collect()
    }

    /// The account they belong to is signed out.
    pub(crate) fn signed_out(&mut self) {
        if self.news != Some(WeekNews::OldGame) {
            self.news = Some(WeekNews::SignedOut);
        }
    }

    /// Our name on the board is another one.
    pub(crate) fn call(&mut self, name: &str) {
        if self.name != name {
            self.name = name.into();
            self.lines = self.board.as_ref().map_or_else(Vec::new, |b| top_lines(b, name));
        }
    }

    /// The server's clock.
    fn there(&self) -> f64 {
        self.clock + self.ahead
    }

    pub fn started(&mut self, clock: f64) {
        self.tries += 1;
        if self.news != Some(WeekNews::OldGame) {
            self.news = None;
        }
        if self.board.as_ref().is_some_and(|b| b.week != self.week(clock)) {
            // It is Monday.
            self.lines.clear();
            self.looks = true;
        }
        let week = self.now(clock);
        self.open.retain(|t| t.tape.is_some());
        self.open.push(Try { n: self.tries, week, ticket: Ticket::None, tape: None, points: 0, lost: false });
    }

    /// A second into a try.
    pub fn begun(&mut self) {
        let now = self.now;
        if let Some(t) = self.open.iter_mut().find(|t| t.n == self.tries) {
            t.ticket = Ticket::Due(0, now);
        }
    }

    /// True: it is on its way to the server.
    pub fn ended(&mut self, on: &Weekly, tape: Vec<u8>, run: &Session) -> bool {
        // Nothing to save, and nobody becomes a guest for it.
        if run.score == 0 && !on.is_timed() {
            return false;
        }
        let points = on.points(run.score, run.t, run.per_hit());
        self.send(on, tape, points)
    }

    fn send(&mut self, on: &Weekly, tape: Vec<u8>, points: i64) -> bool {
        if let Some(me) = self.me(on).filter(|me| points <= me.points) {
            let Place { place, of, guest, .. } = me;
            self.news = Some(WeekNews::Kept(Stands { place, of, guest, paid: 0, over: false }));
            return false;
        }
        if self.news != Some(WeekNews::OldGame) {
            self.news = Some(WeekNews::Saving);
        }
        let n = self.tries;
        if let Some(t) = self.open.iter_mut().find(|t| t.n == n) {
            (t.tape, t.points) = (Some((tape.into(), Sent::Waits)), points);
            self.changed = true;
        }
        self.news == Some(WeekNews::Saving)
    }

    /// The try that is on has gone on for longer than the server takes one.
    pub(crate) fn too_long(&mut self) {
        let n = self.tries;
        self.end(n, WeekNews::TooLong);
    }

    /// The try that is on was at a week that is over: it has to start anew. Says so once.
    pub fn again(&mut self) -> bool {
        std::mem::take(&mut self.again)
    }

    /// `now`: seconds since the program began; `clock`: milliseconds since 1970.
    pub(crate) fn at(&mut self, now: f64, clock: f64) {
        (self.now, self.clock) = (now, clock);
    }

    /// Once a frame, after the answers.
    pub(crate) fn due(&mut self) -> Vec<Want> {
        let now = self.now;
        let mut wants = Vec::new();
        if std::mem::take(&mut self.looks) {
            wants.push(Want::Look);
        }
        let mut ended = Vec::new();
        for t in &mut self.open {
            if let Ticket::Due(k, at) = t.ticket
                && now >= at
            {
                t.ticket = Ticket::Asked(k);
                wants.push(Want::Start(t.n, t.week.week));
            }
            let Some((tape, sent)) = &mut t.tape else { continue };
            // The server counts from the ticket: a run that seems too short is no run.
            if let (Sent::Waits, Ticket::Here(_, at)) = (&*sent, &t.ticket)
                && self.news != Some(WeekNews::OldGame)
            {
                let wait = at + length(tape) - now;
                *sent = Sent::Due(0, now + if wait > 1.0 { wait } else { 0.0 }, false);
            }
            match (&*sent, &t.ticket) {
                (Sent::Waits, _) if self.news == Some(WeekNews::OldGame) => ended.push((t.n, WeekNews::OldGame)),
                (Sent::Waits, Ticket::None) => ended.push((t.n, WeekNews::Away)),
                (Sent::Doubt(k, at), _) if now >= *at => {
                    *sent = Sent::Looks(*k);
                    wants.push(Want::Stand(t.n, t.week.week));
                }
                (Sent::Due(k, at, guest), Ticket::Here(ticket, _)) if now >= *at => {
                    *sent = Sent::Asked(*k, *guest);
                    wants.push(Want::Run(t.n, ticket.clone(), tape.clone()));
                }
                (Sent::Nobody(k), _) => {
                    *sent = Sent::Becoming(*k);
                    wants.push(Want::Guest(t.n));
                }
                _ => {}
            }
        }
        for (n, news) in ended {
            self.end(n, news);
        }
        wants
    }

    /// An answer that comes in the middle of the next try is about nothing one sees.
    fn end(&mut self, n: u32, news: WeekNews) {
        self.open.retain(|t| t.n != n);
        self.changed = true;
        if n == self.tries {
            self.news = Some(news);
        }
    }

    pub(crate) fn said(&mut self, said: Said) {
        match said {
            Said::Board(board) => self.looked(board),
            Said::Start(n, start) => self.ticket(n, start),
            Said::Run(n, run) => self.ran(n, run),
            Said::Stand(n, board) => self.stands(n, board),
            Said::Guest(n) => {
                let now = self.now;
                let sent = self.open.iter_mut().find(|t| t.n == n).and_then(|t| t.tape.as_mut()).map(|t| &mut t.1);
                if let Some(sent) = sent
                    && let Sent::Becoming(k) = *sent
                {
                    *sent = Sent::Due(k, now, true);
                }
            }
        }
    }

    fn looked(&mut self, board: Option<Board>) {
        if let Some(board) = board {
            self.ahead = board.now - self.clock;
            self.lines = top_lines(&board, &self.name);
            self.board = Some(board);
        }
        if let Some((n, week)) = self.fix.take() {
            if let Some(week) = week.filter(|w| *w != self.week(self.clock)) {
                self.ahead = week_start(week) - self.clock;
            }
            self.again = n == self.tries;
        }
    }

    fn ticket(&mut self, n: u32, start: Start) {
        let now = self.now;
        let Some(t) = self.open.iter_mut().find(|t| t.n == n) else { return };
        let Ticket::Asked(k) = t.ticket else { return };
        t.ticket = match start {
            Start::Ticket(ticket) => {
                self.changed |= t.tape.is_some();
                Ticket::Here(ticket, now)
            }
            Start::Later => AGAIN.get(k + 1).map_or(Ticket::None, |wait| Ticket::Due(k + 1, now + wait)),
            Start::Rules => {
                self.news = Some(WeekNews::OldGame);
                Ticket::None
            }
            Start::Week(week) => {
                // Monday came in this second, or the clock here is wrong.
                (self.looks, self.fix) = (true, Some((n, week)));
                Ticket::None
            }
            Start::No => Ticket::None,
        };
    }

    /// The next go after this one. None: that was the last.
    fn later(&self, n: u32, k: usize) -> Option<(usize, f64)> {
        let wait = match AGAIN.get(k + 1) {
            Some(wait) => *wait,
            None => self.open.iter().find(|t| t.n == n)?.until().filter(|until| self.now + ON < *until).map(|_| ON)?,
        };
        Some((k + 1, self.now + wait))
    }

    /// It has it, with these points or better ones.
    fn taken(&mut self, n: u32, best: bool, paid: u64, me: Place) {
        let Some(t) = self.open.iter().find(|t| t.n == n) else { return };
        let week = t.week.week;
        let stands = Stands { place: me.place, of: me.of, guest: me.guest, paid, over: week < self.week(self.clock) };
        if let Some(board) = self.board.as_mut().filter(|b| b.week == week) {
            board.me = Some(me);
        }
        self.looks = true;
        self.end(n, if best { WeekNews::Saved(stands) } else { WeekNews::Kept(stands) });
    }

    fn ran(&mut self, n: u32, run: Run) {
        let Some(t) = self.open.iter_mut().find(|t| t.n == n) else { return };
        let Some((_, Sent::Asked(k, guest))) = t.tape else { return };
        t.lost |= run == Run::Lost;
        // "Slow down" may also mean that the first one is being looked at just now.
        let lost = t.lost;
        let again = |(k, at)| if lost { Sent::Doubt(k, at) } else { Sent::Due(k, at, false) };
        let next = match run {
            Run::Taken { best, paid, me } => return self.taken(n, best, paid, me),
            Run::Rules => return self.end(n, WeekNews::OldGame),
            Run::Refused => return self.end(n, WeekNews::Refused),
            Run::Nobody if !guest => Some(Sent::Nobody(k)),
            Run::Nobody | Run::Later | Run::Lost => self.later(n, k).map(again),
        };
        self.goes_on(n, next);
    }

    /// A second one of the same run would count as another try, and its answer would say that the first was
    /// better.
    fn stands(&mut self, n: u32, board: Option<Board>) {
        if let Some(board) = &board {
            self.ahead = board.now - self.clock;
        }
        let Some(t) = self.open.iter().find(|t| t.n == n) else { return };
        let (Ticket::Here(ticket, _), Some((tape, Sent::Looks(k)))) = (&t.ticket, &t.tape) else { return };
        let next = match board {
            Some(Board { me: Some(me), .. }) if me.points >= t.points => {
                return self.taken(n, me.points == t.points, 0, me);
            }
            Some(_) if over(ticket, tape).is_some_and(|over| self.there() > over + GRACE * 1000.0) => None,
            Some(_) => {
                // Before it can have been played it is refused, and one of an earlier time had to wait for that.
                let early = over(ticket, tape).map_or(0.0, |over| (over - self.there()) / 1000.0);
                Some(Sent::Due(*k, self.now + early.clamp(0.0, 60.0), false))
            }
            None => self.later(n, *k).map(|(k, at)| Sent::Doubt(k, at)),
        };
        self.goes_on(n, next);
    }

    fn goes_on(&mut self, n: u32, next: Option<Sent>) {
        let Some(next) = next else { return self.end(n, WeekNews::Away) };
        if let Some((_, sent)) = self.open.iter_mut().find(|t| t.n == n).and_then(|t| t.tape.as_mut()) {
            *sent = next;
        }
    }
}
