//! Everyone stands on a block; the more kills, the higher. This says who stands where, how high, and
//! what is on the front of each block. Only numbers: `src/screens/results/rules.ts`.

use ig_shell::Mode;

use super::{Ended, Stood, Winner};

/// On the front of a block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    /// A badge, and only a number.
    Place(usize),
    Number(usize),
    Win,
    Lost,
    Draw,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub who: Stood,
    /// In metres, as the web game has them: they say how long a block takes to come up.
    pub h: f32,
    pub mark: Option<Mark>,
    pub won: bool,
    /// The team of whoever stands here.
    pub side: Option<usize>,
    /// "Won, they left": it was won with fewer kills, maybe.
    pub note: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub spots: Vec<Spot>,
    /// The most kills of any.
    pub best: u32,
    pub sides: Option<[u32; 2]>,
    pub points: bool,
}

const MAX: usize = 8;
/// A block without a kill, and the highest: in teams the score stands above it, and a duel that was
/// left has a line more over our head.
const LOW: f32 = 0.35;
const HIGH: f32 = 1.44;
const HIGH_TEAMS: f32 = 1.2;
const HIGH_LEFT: f32 = 1.26;
/// Metres a second. All come up as fast, so the lowest stops first and the winner last.
const RISE: f32 = 1.4;

/// The same kills are the same place.
fn place(one: &Stood, all: &[&Stood]) -> usize {
    1 + all.iter().filter(|o| o.kills > one.kills).count()
}

pub fn teams(e: &Ended) -> bool {
    e.mode == Mode::Tdm || (e.mode == Mode::Hill && e.sides.is_some())
}

pub fn row_of(e: &Ended) -> Row {
    let (duel, teams) = (e.mode == Mode::Duel, teams(e));
    // Elsewhere whoever left has no block.
    let mut all: Vec<&Stood> = e.players.iter().filter(|p| duel || !p.left).collect();
    all.sort_by(|a, b| {
        let by = b.kills.cmp(&a.kills).then(b.me.cmp(&a.me));
        by.then(a.deaths.cmp(&b.deaths)).then_with(|| a.name.cmp(&b.name))
    });
    let me = all.iter().find(|p| p.me).copied();
    let team = |p: &Stood| p.team.map_or(0, |t| usize::from(t.min(1)));

    let sum = |side: usize| e.players.iter().filter(|p| p.team.is_some() && team(p) == side).map(|p| p.kills).sum();
    let sides = teams.then(|| e.sides.unwrap_or_else(|| [sum(0), sum(1)]));
    // The team that won, or whether we did.
    let won_side = sides.and_then(|[red, blue]| match e.winner {
        Winner::Team(t) => Some(usize::from(t.min(1))),
        Winner::Nobody => None,
        _ if red == blue => None,
        _ => Some(usize::from(blue > red)),
    });
    let other = all.iter().find(|p| !p.me).copied();
    let we_won = match (&e.winner, other) {
        (Winner::Player(id), _) => me.map(|me| me.id == *id),
        (_, Some(o)) if o.left => Some(true),
        (Winner::Nobody, _) => None,
        (_, Some(o)) => me.filter(|me| me.kills != o.kills).map(|me| me.kills > o.kills),
        _ => None,
    };
    if teams {
        let mine = me.map_or(0, team);
        all.sort_by_key(|p| team(p) != mine);
    } else if let (true, Some(won)) = (duel, we_won) {
        // The winner stands first, whatever the kills were.
        all.sort_by_key(|p| p.me != won);
    }

    let mut shown: Vec<&Stood> = all.iter().take(MAX).copied().collect();
    if let Some(me) = me.filter(|me| !shown.iter().any(|p| p.id == me.id)) {
        shown[MAX - 1] = me;
    }
    let best = shown.iter().map(|p| p.kills).max().unwrap_or(0).max(1);
    let gone = duel && shown.iter().any(|p| p.left);
    let high = if teams {
        HIGH_TEAMS
    } else if gone {
        HIGH_LEFT
    } else {
        HIGH
    };
    let ours = |won: Option<bool>| match won {
        Some(true) => Mark::Win,
        Some(false) => Mark::Lost,
        None => Mark::Draw,
    };
    let spots = shown.into_iter().map(|p| {
        let (won, mark) = if teams {
            let won = won_side.map(|s| s == team(p));
            (won == Some(true), p.me.then(|| ours(won)))
        } else if duel {
            let won = we_won.map(|we| we == p.me);
            (won == Some(true), if p.me { Some(ours(won)) } else { (won == Some(true)).then_some(Mark::Win) })
        } else {
            // Places count everybody, also whoever no longer fits.
            let at = place(p, &all);
            (at == 1, Some(if p.me || at <= 3 { Mark::Place(at) } else { Mark::Number(at) }))
        };
        Spot {
            h: LOW + (high - LOW) * p.kills as f32 / best as f32,
            mark,
            won,
            side: teams.then(|| team(p)),
            note: gone && p.me && won,
            who: p.clone(),
        }
    });
    Row { spots: spots.collect(), best, sides, points: e.mode == Mode::Hill }
}

impl Spot {
    /// When it stands, in seconds.
    pub fn stands(&self) -> f32 {
        self.h / RISE
    }

    /// How much of it is still in the ground.
    pub fn below(&self, t: f32) -> f32 {
        let up = t.max(0.0) * RISE;
        if up < self.h {
            return 1.0 - up / self.h;
        }
        // It stops with a small give.
        let since = t - self.stands();
        if since > 0.5 { 0.0 } else { -0.03 * (-10.0 * since).exp() * (since * 30.0).sin() / self.h }
    }

    /// The kills are counted while it rises.
    pub fn kills(&self, t: f32) -> u32 {
        if t >= self.stands() {
            return self.who.kills;
        }
        let k = (t * RISE - LOW) / (self.h - LOW).max(0.01);
        (self.who.kills as f32 * k).floor().max(0.0) as u32
    }
}

pub fn kills(n: u32, points: bool) -> String {
    format!("{n} {}{}", if points { "point" } else { "kill" }, if n == 1 { "" } else { "s" })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(name: &str, kills: u32, team: Option<u8>) -> Stood {
        Stood { id: name.into(), name: name.into(), kills, team, me: name == "me", ..Stood::default() }
    }

    fn row(mode: Mode, players: Vec<Stood>, winner: Winner) -> Row {
        row_of(&Ended { mode, players, winner, ..Ended::default() })
    }

    fn names(row: &Row) -> Vec<&str> {
        row.spots.iter().map(|s| s.who.name.as_str()).collect()
    }

    fn mine(row: &Row) -> Option<Mark> {
        row.spots.iter().find(|s| s.who.me).unwrap().mark
    }

    #[test]
    fn eight_stand_there_and_always_we() {
        let mut all: Vec<_> = (0..10).map(|i| one(&format!("p{i}"), 20 - i, None)).collect();
        all.push(one("me", 2, None));
        let row = row(Mode::Ffa, all, Winner::Count);
        assert_eq!((row.spots.len(), row.spots[7].who.name.as_str(), mine(&row)), (8, "me", Some(Mark::Place(11))));
        assert_eq!((row.spots[2].mark, row.spots[3].mark), (Some(Mark::Place(3)), Some(Mark::Number(4))));
        assert!((row.spots[0].h - HIGH).abs() < 1e-5 && row.spots[7].h < row.spots[6].h);
    }

    #[test]
    fn our_team_stands_first_and_only_our_block_says_how_it_ended() {
        let players = vec![one("a", 9, Some(1)), one("b", 7, Some(0)), one("me", 5, Some(0))];
        let counted = row(Mode::Tdm, players.clone(), Winner::Count);
        assert_eq!(
            (names(&counted), counted.sides, mine(&counted)),
            (vec!["b", "me", "a"], Some([12, 9]), Some(Mark::Win))
        );
        assert_eq!((counted.spots[0].mark, counted.spots[0].won), (None, true));
        assert_eq!(mine(&row(Mode::Tdm, players.clone(), Winner::Team(1))), Some(Mark::Lost));
        assert_eq!(mine(&row(Mode::Tdm, players, Winner::Nobody)), Some(Mark::Draw));
    }

    #[test]
    fn whoever_won_a_duel_stands_first() {
        let players = vec![one("you", 9, None), one("me", 5, None)];
        let lost = row(Mode::Duel, players.clone(), Winner::Player("you".into()));
        assert_eq!(
            (names(&lost), lost.spots[0].mark, mine(&lost)),
            (vec!["you", "me"], Some(Mark::Win), Some(Mark::Lost))
        );
        // They went away while they led.
        let mut left = players;
        left[0].left = true;
        let won = row(Mode::Duel, left, Winner::Count);
        assert_eq!(
            (names(&won), mine(&won), won.spots[0].note, won.spots[1].mark),
            (vec!["me", "you"], Some(Mark::Win), true, None)
        );
        assert_eq!(
            mine(&row(Mode::Duel, vec![one("me", 5, None), one("you", 5, None)], Winner::Count)),
            Some(Mark::Draw)
        );
    }

    #[test]
    fn a_block_comes_up_and_its_kills_with_it() {
        let row = row(Mode::Ffa, vec![one("me", 20, None), one("b", 0, None)], Winner::Count);
        let s = &row.spots[0];
        assert_eq!((s.below(0.0), s.kills(0.0)), (1.0, 0));
        assert!(s.kills(0.7) > 5 && s.kills(0.7) < 20 && s.below(0.7) > 0.2);
        assert_eq!((s.below(9.0), s.kills(9.0)), (0.0, 20));
        assert!(row.spots[1].stands() < s.stands());
        assert_eq!((kills(1, false), kills(0, true)), ("1 kill".into(), "0 points".into()));
    }
}
