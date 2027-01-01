//! Reels: what is seen where they stop, what it pays, and a show of free rolls.

use crate::book::{Machine, tables};
use crate::fair::Draw;
use crate::wire::{Film, Game, Show, Spin};

pub const ROWS: usize = 3;

/// A line that pays.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub line: usize,
    pub is: char,
    pub count: usize,
    pub pays: i64,
}

pub struct Window {
    pub lines: Vec<Line>,
    pub pays: i64,
    /// Film reels in sight.
    pub reels: usize,
}

/// The reels of a machine, or those it has in a film.
pub fn reels(m: &Machine, film: Option<Film>) -> &[String] {
    film.zip(m.show.as_ref()).and_then(|(f, show)| show.films.get(&f)).unwrap_or(&m.reels)
}

/// What is seen, by reel and row. `stay`: places where a Wild stands, whatever would be there.
pub fn grid(m: &Machine, film: Option<Film>, stops: &[usize], stay: &[usize]) -> Vec<Vec<char>> {
    let wild = m.wild.as_ref().map_or(' ', |w| w.is);
    let row_of = |reel: usize, strip: &str| {
        let strip: Vec<char> = strip.chars().collect();
        let stop = stops.get(reel).copied().unwrap_or(0);
        let at =
            |row: usize| if stay.contains(&(reel * ROWS + row)) { wild } else { strip[(stop + row) % strip.len()] };
        (0..ROWS).map(at).collect()
    };
    reels(m, film).iter().enumerate().map(|(i, strip)| row_of(i, strip)).collect()
}

pub fn read(m: &Machine, all: &[Vec<char>]) -> Window {
    let mut lines = Vec::new();
    for (line, rows) in m.lines.iter().enumerate() {
        let seen: Vec<char> = rows.iter().zip(all).map(|(row, reel)| reel[*row]).collect();
        let own = m.wild.as_ref().map(|w| w.is).filter(|w| m.pays.contains_key(w));
        let mut best: Option<Line> = None;
        for is in seen.iter().copied().filter(|s| m.pays.contains_key(s)).chain(own) {
            let (mut count, mut times) = (0_usize, 1);
            for s in &seen {
                match &m.wild {
                    _ if *s == is => count += 1,
                    Some(w) if *s == w.is => (count, times) = (count + 1, times * w.times),
                    _ => break,
                }
            }
            let pays = count.checked_sub(2).and_then(|i| m.pays[&is].get(i)).copied().unwrap_or(0) * times;
            if pays > best.as_ref().map_or(0, |b| b.pays) {
                best = Some(Line { line, is, count, pays });
            }
        }
        lines.extend(best);
    }
    let film = m.show.as_ref().map(|s| s.is);
    Window {
        pays: lines.iter().map(|l| l.pays).sum(),
        reels: all.iter().flatten().filter(|s| Some(**s) == film).count(),
        lines,
    }
}

pub struct Rolled {
    pub spins: Vec<Spin>,
    pub pays: i64,
    pub jackpot: bool,
    pub show: Option<Show>,
}

fn stops(draw: &mut Draw, reels: &[String]) -> Vec<usize> {
    reels.iter().map(|strip| draw.draw(strip.len() as u32) as usize).collect()
}

pub fn play(draw: &mut Draw, game: Game, bet: i64, film: Option<Film>) -> Option<Rolled> {
    let m = tables().machine(game)?;
    let at = stops(draw, &m.reels);
    let first = read(m, &grid(m, None, &at, &[]));
    let mut spins = vec![Spin { stops: at, pays: first.pays, ..Spin::default() }];
    // The jackpot is not on the reels: a draw of its own, before the show, so that no film changes it.
    let jackpot = i64::from(draw.draw(tables().pot_one_in(game) as u32)) < bet;
    let rolls = m.show.as_ref().and_then(|s| s.rolls.get(&first.reels)).copied().unwrap_or(0);
    let Some(rules) = m.show.as_ref().filter(|_| rolls > 0) else {
        return Some(Rolled { spins, pays: first.pays, jackpot, show: None });
    };
    let Some(film) = film else {
        return Some(Rolled { spins, pays: first.pays, jackpot, show: Some(Show { rolls, ..Show::default() }) });
    };
    let most = rules.pays - first.pays;
    let (all, pays) = play_show(draw, m, film, rolls, most);
    spins.extend(all);
    let show = Show { rolls, film: Some(film), pays: Some(pays), sold_out: pays >= most };
    Some(Rolled { spins, pays: first.pays + pays, jackpot, show: Some(show) })
}

/// All rolls of a show. It ends when it has brought `most`.
fn play_show(draw: &mut Draw, m: &Machine, film: Film, rolls: u32, most: i64) -> (Vec<Spin>, i64) {
    let Some(rules) = &m.show else { return (Vec::new(), 0) };
    let wild = m.wild.as_ref().map_or(' ', |w| w.is);
    let (mut spins, mut left, mut pays, mut times) = (Vec::new(), rolls, 0, 1);
    let mut stay: Vec<usize> = Vec::new();
    while left > 0 && pays < most {
        let at = stops(draw, reels(m, Some(film)));
        if film == Film::Western {
            let all = grid(m, Some(film), &at, &stay);
            stay = all.iter().flatten().enumerate().filter(|(_, s)| **s == wild).map(|(i, _)| i).collect();
        }
        let seen = read(m, &grid(m, Some(film), &at, &stay));
        let brought = (most - pays).min(seen.pays * times);
        pays += brought;
        left -= 1;
        let opens = rules.rolls.contains_key(&seen.reels) && pays < most;
        let more = if opens { rules.more.min(rules.most - spins.len() as u32 - 1 - left) } else { 0 };
        left += more;
        let western = film == Film::Western;
        spins.push(Spin {
            stops: at,
            pays: brought,
            stay: western.then(|| stay.clone()),
            times: (!western).then_some(times),
            more: (more > 0).then_some(more),
        });
        if !western && brought > 0 {
            times = tables().times_most.min(times + 1);
        }
    }
    (spins, pays)
}
