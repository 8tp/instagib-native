//! Who stands where this week, and what the next thing is above a score.

use serde::Deserialize;

use crate::weekly::Weekly;

/// Lines of the board, while one plays.
const LINES: usize = 10;

/// What `GET /weekly` says, as far as the range needs it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Board {
    /// The server's clock.
    pub now: f64,
    pub week: i64,
    pub board: Vec<Row>,
    pub me: Option<Place>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Row {
    pub name: String,
    pub score: f64,
}

/// Our best of the week, and the place it has.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Place {
    pub points: i64,
    pub score: f64,
    pub place: u32,
    pub of: u32,
    /// The place it would have.
    pub guest: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub place: u32,
    pub name: String,
    pub score: f64,
    pub me: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Who {
    You,
    Medal(u8),
    Player(String),
}

/// The next thing above us.
#[derive(Clone, Debug, PartialEq)]
pub struct Next {
    pub who: Who,
    pub score: f64,
}

/// The first ten, and we among them or under them. A guest's row stands where it would.
pub fn top_lines(board: &Board, name: &str) -> Vec<Line> {
    let line = |(i, r): (usize, &Row)| {
        let me = !name.is_empty() && r.name == name;
        Line { place: i as u32 + 1, name: r.name.clone(), score: r.score, me }
    };
    let mut all: Vec<Line> = board.board.iter().enumerate().map(line).collect();
    if let Some(me) = board.me.filter(|_| !all.iter().any(|l| l.me)) {
        let name = if name.is_empty() { "You" } else { name };
        let at = (me.place.max(1) as usize - 1).min(all.len());
        all.insert(at, Line { place: me.place, name: name.into(), score: me.score, me: true });
        if me.guest {
            all.iter_mut().skip(me.place as usize).for_each(|l| l.place += 1);
        }
    }
    if let Some(mine) = all.iter().position(|l| l.me).filter(|i| *i >= LINES) {
        all.swap(LINES - 1, mine);
    }
    all.truncate(LINES);
    all
}

/// What stands right above `score`: once there is a run on the board our own first, then only what is
/// better than that.
pub fn next_up(on: &Weekly, score: f64, board: Option<&Board>, name: &str) -> Option<Next> {
    let fast = on.is_timed();
    let best = board.and_then(|b| b.me).map(|m| m.score);
    let above = |a: f64, b: f64| if fast { a < b } else { a > b };
    let medals = (1u8..).zip(on.turn.limits);
    let medals = medals.filter(|(m, _)| best.is_none_or(|b| *m > on.medal(b)));
    let medals = medals.map(|(m, score)| Next { who: Who::Medal(m), score });
    let players = board.into_iter().flat_map(|b| &b.board).filter(|r| r.name != name);
    let players = players.filter(|r| best.is_none_or(|b| above(r.score, b)));
    let players = players.map(|r| Next { who: Who::Player(r.name.clone()), score: r.score });
    let you = best.map(|score| Next { who: Who::You, score });
    // On the course the clock runs away from the best ones first.
    let open = medals.chain(players).chain(you).filter(|n| match n.who {
        _ if fast => n.score > score,
        Who::Medal(_) => n.score > score,
        _ => n.score >= score,
    });
    // Of two with the same score the first one.
    open.reduce(|a, b| if b.score < a.score { b } else { a })
}
