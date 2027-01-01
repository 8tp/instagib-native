//! `src/weekly-run.ts`: this week's challenge, as the range asks for it, and the way its runs take to the
//! server. What is sent is the tape, never a score. Nothing in here reaches the server: what is to be
//! asked comes out of [`Runs::due`], and `carry.rs` takes it there and brings the answer.

pub mod board;
mod carry;
mod post;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use crate::session::Session;
use crate::weekly::{Weekly, week_of, week_start};

pub(crate) use board::{Board, Place, next_up, top_lines};
pub use board::{Line, Next, Who};
pub(crate) use carry::Carry;

/// Seconds: a release takes the server away for a moment.
const AGAIN: [f64; 5] = [0.0, 2.0, 5.0, 10.0, 20.0];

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
}

/// What it said.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Said {
    /// None: nothing came.
    Board(Option<Board>),
    Start(u32, Start),
    Run(u32, Run),
    Guest(u32),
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
    Taken { best: bool, paid: u64, me: Place },
    Nobody,
    Rules,
    Later,
    Refused,
}

#[derive(Debug)]
enum Ticket {
    /// The how manieth time it is asked for, and from when on.
    Due(usize, f64),
    Asked(usize),
    /// And how many seconds after the try began it came.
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
}

#[derive(Debug)]
struct Try {
    n: u32,
    week: Weekly,
    from: f64,
    ticket: Ticket,
    tape: Option<(Arc<[u8]>, Sent)>,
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
        self.open.push(Try { n: self.tries, week, from: 0.0, ticket: Ticket::None, tape: None });
    }

    /// A second into a try.
    pub fn begun(&mut self) {
        let now = self.now;
        if let Some(t) = self.open.iter_mut().find(|t| t.n == self.tries) {
            (t.from, t.ticket) = (now, Ticket::Due(0, now));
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
            t.tape = Some((tape.into(), Sent::Waits));
        }
        self.news == Some(WeekNews::Saving)
    }

    /// The try that is on was at a week that is over: it has to start anew. Says so once.
    pub fn again(&mut self) -> bool {
        std::mem::take(&mut self.again)
    }

    /// Once a frame. `now`: seconds since the program began; `clock`: milliseconds since 1970.
    pub(crate) fn due(&mut self, now: f64, clock: f64) -> Vec<Want> {
        (self.now, self.clock) = (now, clock);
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
            match (&*sent, &t.ticket) {
                (Sent::Waits, _) if self.news == Some(WeekNews::OldGame) => ended.push((t.n, WeekNews::OldGame)),
                (Sent::Waits, Ticket::None) => ended.push((t.n, WeekNews::Away)),
                // The server counts from the ticket: a run that seems too short is no run.
                (Sent::Waits, Ticket::Here(_, late)) => {
                    *sent = Sent::Due(0, now + if *late > 1.0 { *late } else { 0.0 }, false);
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
        if n == self.tries {
            self.news = Some(news);
        }
    }

    pub(crate) fn said(&mut self, said: Said) {
        match said {
            Said::Board(board) => self.looked(board),
            Said::Start(n, start) => self.ticket(n, start),
            Said::Run(n, run) => self.ran(n, run),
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
            Start::Ticket(ticket) => Ticket::Here(ticket, now - t.from),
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

    fn ran(&mut self, n: u32, run: Run) {
        let now = self.now;
        let Some(t) = self.open.iter_mut().find(|t| t.n == n) else { return };
        let Some((_, sent)) = &mut t.tape else { return };
        let Sent::Asked(k, guest) = *sent else { return };
        let news = match run {
            Run::Taken { best, paid, me } => {
                let over = t.week.week < week_of(self.clock + self.ahead);
                let stands = Stands { place: me.place, of: me.of, guest: me.guest, paid, over };
                if let Some(board) = self.board.as_mut().filter(|b| b.week == t.week.week) {
                    board.me = Some(me);
                }
                self.looks = true;
                if best { WeekNews::Saved(stands) } else { WeekNews::Kept(stands) }
            }
            Run::Rules => WeekNews::OldGame,
            Run::Refused => WeekNews::Refused,
            Run::Nobody if !guest => {
                *sent = Sent::Nobody(k);
                return;
            }
            Run::Nobody | Run::Later => match AGAIN.get(k + 1) {
                Some(wait) => {
                    *sent = Sent::Due(k + 1, now + wait, false);
                    return;
                }
                None => WeekNews::Away,
            },
        };
        self.end(n, news);
    }
}
