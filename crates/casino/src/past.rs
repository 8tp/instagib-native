//! "Check a past roll": the last rounds of this machine, and a mark on each that comes out the same
//! when this program plays it again. What was promised is written down here before a round is played.

use aim_ui::prelude::*;
use ig_desk::{Method, Ticket};
use ig_items::count;
use ig_shell::kit::{self, Tone, slab, symbols};
use ig_shell::{Cx, Keep};

use crate::fair::{Mark, Promised, add_promise, check};
use crate::hall::Hall;
use crate::program::{INK, PALE, PRICE, RULE, header, one_page, print, sheet};
use crate::sounds::CLICK;
use crate::wire::{self, Fair, Game, PastRound, Rounds, Shown};
use ig_shell::when::until;

const ROUNDS: &str = "/casino/rounds";
const FAIR: &str = "/casino/fair";
/// So many of them are shown.
const SHOWN: usize = 6;
/// Of `ROUNDS`, and how many of them are looked through for this game.
const PAGE: usize = 50;
const PAGES: usize = 4;
/// Seconds from one mark to the next, and how long each takes.
const STEP: f64 = 0.13;
const POP: f64 = 0.34;

#[derive(Default)]
enum List {
    #[default]
    Asked,
    Away,
    Here(Vec<wire::Past>),
}

#[derive(Default)]
pub struct Past {
    game: Option<Game>,
    list: List,
    /// None: no answer.
    marks: Option<Vec<Option<Mark>>>,
    /// Since when the marks are there.
    marked: f64,
    /// What is promised was asked when we sat down.
    fair: Option<Ticket>,
    /// The secret is being shown. What comes back says what is promised from then on, so it is heard
    /// whether or not the page is still there.
    asked: Option<Ticket>,
    /// A round is open, so it can't be.
    open: bool,
}

fn many(game: Game) -> &'static str {
    match game {
        Game::Double | Game::Popcorn | Game::Overcharge => "rolls",
        Game::Blackjack | Game::Poker => "hands",
        Game::Mines => "lawns",
        Game::Drop => "drops",
    }
}

// --- what was promised

fn file(who: &str) -> String {
    let name: String = who.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).collect();
    format!("casino-promised-{name}")
}

/// Writes down which secret decides the rounds to come.
pub fn note(keep: &Keep, who: &str, fair: &Fair) {
    let file = file(who);
    let mut list: Vec<Promised> = keep.read(&file);
    let before = list.clone();
    add_promise(&mut list, fair);
    if list != before {
        keep.write(&file, &list);
    }
}

// --- the page

impl Past {
    /// Looks anew.
    fn look(&mut self, cx: &mut Cx, game: Game) {
        cx.desk.forget(ROUNDS);
        (self.game, self.list, self.marks) = (Some(game), List::Asked, None);
    }

    pub fn shut(&mut self) {
        *self = Past { fair: self.fair, asked: self.asked, ..Past::default() };
    }

    /// Asks what is promised, when somebody sits down.
    pub fn ask_fair(&mut self, cx: &mut Cx) {
        self.fair = Some(cx.desk.send::<Fair>(Method::Get, FAIR, &()));
    }

    /// It is written down what is promised, or nobody will say so.
    pub fn noted(&self) -> bool {
        self.fair.is_none()
    }

    /// Once a frame, wherever we are: writes down what was promised.
    pub fn hear(&mut self, cx: &mut Cx) {
        let write = |cx: &mut Cx, fair: &Fair| {
            if let Some(who) = cx.desk.me().name() {
                note(cx.keep, who, fair);
            }
        };
        if let Some(answer) = self.fair.and_then(|t| cx.desk.answer::<Fair>(t)) {
            self.fair = None;
            if let Ok(fair) = answer {
                write(cx, &fair);
            }
        }
        if let Some(answer) = self.asked.and_then(|t| cx.desk.answer::<Shown>(t)) {
            (self.asked, self.open) = (None, false);
            match answer {
                Ok(shown) => {
                    write(cx, &shown.now);
                    if let Some(game) = self.game {
                        self.look(cx, game);
                    }
                }
                Err(t) if t.status == 409 => self.open = true,
                Err(_) => self.list = List::Away,
            }
        }
    }

    fn step(&mut self, cx: &mut Cx, game: Game) {
        if self.game != Some(game) {
            self.look(cx, game);
        }
        if matches!(self.list, List::Asked) {
            self.list = last_rounds(cx, game);
        }
        if let (List::Here(rounds), None) = (&self.list, &self.marks) {
            self.marks = marks(cx, rounds);
            self.marked = cx.now;
        }
    }

    fn has(&self, mark: Mark) -> bool {
        self.marks.as_ref().is_some_and(|m| m.contains(&Some(mark)))
    }

    /// What is said under the list.
    fn words(&self, game: Game) -> String {
        let many = many(game);
        let rounds = match &self.list {
            List::Away => return "No answer. Try again in a moment.".into(),
            List::Asked => return String::new(),
            List::Here(rounds) => rounds,
        };
        if rounds.is_empty() {
            format!("No {many} yet.")
        } else if self.has(Mark::Off) {
            "One of these doesn’t match. Please tell us.".into()
        } else if self.open {
            "Finish your open round first.".into()
        } else if self.marks.is_none() {
            String::new()
        } else if self.has(Mark::Waits) {
            format!(
                "One secret number decides all your {many}. It is fixed before you play. Open it, and the game plays them again."
            )
        } else if let Some(marks) = self.marks.as_ref().filter(|m| m.contains(&None)) {
            // What nobody answered has not been played again.
            if marks.iter().all(Option::is_none) {
                "No answer. Try again in a moment.".into()
            } else {
                "Those with a mark were played again, all the same. For the others there was no answer.".into()
            }
        } else if self.has(Mark::Again) {
            "Played again, all the same. Gray ones are from another computer or an earlier visit.".into()
        } else {
            "Played again, all the same.".into()
        }
    }
}

/// The last ones of this game, the newest first.
fn last_rounds(cx: &mut Cx, game: Game) -> List {
    let mut mine: Vec<wire::Past> = Vec::new();
    let mut path = ROUNDS.to_owned();
    for _ in 0..PAGES {
        let seen = cx.desk.get::<Rounds>(&path);
        let Some(all) = seen.now else {
            return if seen.trouble.is_some() { List::Away } else { List::Asked };
        };
        mine.extend(all.rounds.iter().filter(|r| r.game == game).cloned());
        let Some(last) = all.rounds.last().filter(|_| all.rounds.len() >= PAGE && mine.len() < SHOWN) else { break };
        path = format!("{ROUNDS}?before={}", last.n);
    }
    mine.truncate(SHOWN);
    List::Here(mine)
}

/// None: not all of them are here yet.
fn marks(cx: &mut Cx, rounds: &[wire::Past]) -> Option<Vec<Option<Mark>>> {
    let list: Vec<Promised> = cx.desk.me().name().map(|who| cx.keep.read(&file(who))).unwrap_or_default();
    let ask = |r: &wire::Past| {
        let seen = cx.desk.get::<PastRound>(&format!("{ROUNDS}/{}", r.n));
        match seen.now {
            Some(round) => Some(Some(check(&round, &list))),
            None => seen.trouble.map(|_| None),
        }
    };
    // All are asked for at once.
    rounds.iter().map(ask).collect::<Vec<_>>().into_iter().collect()
}

pub fn view(ui: &mut Ui, hall: &mut Hall, cx: &mut Cx, game: Game) {
    let mut past = std::mem::take(&mut hall.past);
    past.step(cx, game);
    let mut open = false;
    let shut = sheet(ui, hall, |ui| one_page(ui, |ui| open = page(ui, &past, game, cx)));
    if open && past.asked.is_none() {
        hall.cue(CLICK);
        past.asked = Some(cx.desk.send::<Shown>(Method::Post, FAIR, &serde_json::json!({})));
        ui.again();
    }
    if shut {
        hall.info = None;
        past.shut();
        ui.again();
    }
    hall.past = past;
}

fn money(hundredths: i64) -> String {
    let whole = count((hundredths / 100).max(0) as u64);
    match hundredths % 100 {
        0 => whole,
        part if part % 10 == 0 => format!("{whole}.{}", part / 10),
        part => format!("{whole}.{part:02}"),
    }
}

/// True: the secret is to be shown.
fn page(ui: &mut Ui, past: &Past, game: Game, cx: &Cx) -> bool {
    header(ui, &format!("Past {}", many(game)), "Program");
    let rounds: &[wire::Past] = if let List::Here(rounds) = &past.list { rounds } else { &[] };
    let rows: Vec<[String; 3]> = rounds.iter().map(|r| row_of(r, cx.clock)).collect();
    let wide = columns(ui, &rows);
    // It keeps its place among the others while it is empty.
    col().key("rounds").show(ui, |ui| {
        if !rows.is_empty() {
            cells(ui, 21.0, wide, TITLES, [print(17.0).line_height(1.0); 3], [PALE; 3], |_| {});
        }
        for (i, (r, [when, bet, back])) in rounds.iter().zip(&rows).enumerate() {
            let mark = past.marks.as_ref().and_then(|m| m.get(i).copied().flatten());
            let t = if cx.calm { 1.0 } else { (cx.now - past.marked - i as f64 * STEP) / POP };
            col().key(r.n).show(ui, |ui| {
                cells(ui, 41.0, wide, [when, bet, back], styles(), [INK, INK, PRICE], |ui| stamp(ui, mark, t as f32));
                block().height(2.0).fill(RULE).leaf(ui);
            });
            if t < 1.0 && past.marks.is_some() {
                ui.keep_animating();
            }
        }
    });
    let done = !rounds.is_empty() && past.marks.is_some() && !past.has(Mark::Waits);
    text(&past.words(game), print(23.0).line_height(1.25)).color(INK).key("say").show(ui);
    if done && rounds.iter().any(|r| r.jackpot > 0) {
        let words = "The jackpot is drawn again too, but not how many coins were in it.";
        text(words, print(23.0).line_height(1.25)).color(INK).key("jackpot").show(ui);
    }
    let mut open = false;
    if past.has(Mark::Waits) && !past.open {
        row().key("open").show(ui, |ui| {
            open = slab("Open it").tone(Tone::Yellow).small().off(past.asked.is_some()).show(ui).clicked;
        });
    }
    open
}

const TITLES: [&str; 3] = ["Time", "Bet", "Back"];
/// What the first three columns have together, and what keeps the last two of them apart.
const WIDE: f32 = 524.0 - MARK;
const MARK: f32 = 66.0;
const APART: f32 = 20.0;

fn styles() -> [TextStyle; 3] {
    [print(24.0), kit::words(24.0), kit::words(24.0)]
}

fn row_of(r: &wire::Past, clock: f64) -> [String; 3] {
    [until(r.at, clock), count(r.staked.max(0) as u64), money(r.won)]
}

/// As a browser lays out a table: every column is as wide as the longest in it, and what is left over is
/// shared out by that. Is there too little, those that can break give way.
fn columns(ui: &mut Ui, rows: &[[String; 3]]) -> [f32; 3] {
    let (titles, styles) = (print(17.0), styles());
    let mut need = [(0.0_f32, 0.0_f32); 3];
    for (i, (least, most)) in need.iter_mut().enumerate() {
        let all = rows.iter().map(|r| (&*r[i], styles[i])).chain([(TITLES[i], titles)]);
        for (words, style) in all {
            let id = ui.res.text.shape(&[(words, style)]);
            let (a, b) = ui.res.text.widths(id);
            (*least, *most) = (least.max(a), most.max(b));
        }
        if i > 0 {
            (*least, *most) = (*least + APART, *most + APART);
        }
    }
    let (least, most) = need.iter().fold((0.0, 0.0), |(a, b), n| (a + n.0, b + n.1));
    need.map(
        |(a, b)| {
            if most <= WIDE { b * WIDE / most } else { a + (b - a) * ((WIDE - least) / (most - least)).max(0.0) }
        },
    )
}

fn cells(
    ui: &mut Ui,
    high: f32,
    wide: [f32; 3],
    words: [&str; 3],
    styles: [TextStyle; 3],
    inks: [Color; 3],
    last: impl FnOnce(&mut Ui),
) {
    row().min_height(high).align(Align::Center).show(ui, |ui| {
        for i in 0..3 {
            let side = if i == 0 { Justify::Start } else { Justify::End };
            row().key(i).width(wide[i]).justify(side).show(ui, |ui| {
                text(words[i], styles[i]).color(inks[i]).show(ui);
            });
        }
        row().width(MARK).justify(Justify::End).show(ui, last);
    });
}

/// A round mark that is stamped on, `t` from 0 to 1.
fn stamp(ui: &mut Ui, mark: Option<Mark>, t: f32) {
    let (color, sym) = match mark {
        None | Some(Mark::Waits) => return,
        Some(Mark::Same) => (0x2F8F7D, symbols::CHECK),
        Some(Mark::Again) => (0xA08D95, symbols::CHECK),
        Some(Mark::Off) => (0xD8391F, symbols::CLOSE),
    };
    let t = t.clamp(0.0, 1.0);
    let k = if t < 1.0 { Curve::Bezier(0.2, 1.7, 0.4, 1.0).at(t) } else { 1.0 };
    let el = row().size(30.0, 30.0).round(15.0).fill(Color::hex(color)).center();
    el.opacity(k.clamp(0.0, 1.0)).scale(1.9 - 0.9 * k).rotate(-24.0 * (1.0 - k)).show(ui, |ui| {
        icon(sym.0[0], 19.0 * 1.15).color(Color::hex(0xFFF6E2)).show(ui);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_said_of_rounds_nobody_checked() {
        let round = |n: i64| wire::Past {
            n,
            at: 0.0,
            game: Game::Popcorn,
            bet: 5,
            how: Default::default(),
            staked: 5,
            won: 12_500,
            jackpot: 100,
        };
        let says = |marks: &[Option<Mark>]| {
            let list = List::Here((0..marks.len() as i64).map(round).collect());
            Past { list, marks: Some(marks.to_vec()), ..Past::default() }.words(Game::Popcorn)
        };
        assert_eq!(says(&[Some(Mark::Same); 2]), "Played again, all the same.");
        assert!(says(&[None, None]).starts_with("No answer"));
        assert!(says(&[Some(Mark::Same), None]).contains("there was no answer"));
        assert!(says(&[Some(Mark::Off), None]).contains("doesn’t match"));
        // The jackpot is in what was won already.
        assert_eq!(row_of(&round(1), 0.0)[2], "125");
    }
}
