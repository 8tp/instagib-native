//! The show of our own case battle, over the lot: the sums over both heads, what came out, how many
//! rounds, and who takes it all. The cases, the reels and the things themselves are in the lot, and so
//! are their sounds; both go by the same clock. `screens/plaza/Show.tsx`, `battle.css`.

use aim_ui::prelude::*;
use ig_shell::Cx;
use ig_shell::kit::{self, Tone, slab, symbols, words};

use super::bits::{Hands, eased, loud, since, tag};
use super::dialog::dialog;
use super::goods::Good;
use super::known::{INK, PAPER_LIP, TOMATO, lip};
use super::meet::at;
use super::trade::Who;
use super::traded::{strip, word};
use crate::battle::beats::{Cue, What, beat_at, cues_of, known_at};
use crate::battle::fair::{Checked, check};
use crate::battle::reel::Known;
use crate::battle::{Battle, Fight};
use crate::inside::signs::Signs;
use crate::wire::{End, Side, Won};
use crate::words::number as written;

/// Milliseconds: later than this a sound says nothing any more.
const LATE: f64 = 400.0;
/// After the last round is known: long enough to see what one got. And never shorter than this.
const STAYS: f64 = 7500.0;
const LEAST: f64 = 1500.0;
const SIDES: [Side; 2] = [Side::You, Side::They];

#[derive(Debug)]
pub struct Window {
    pub id: i64,
    hands: Hands,
    called: bool,
    /// Up to when we have heard it, and what is still to come.
    heard: f64,
    cues: std::vec::IntoIter<Cue>,
    reels: Known,
    /// The sums as they are shown, and when they became that.
    sums: [(i64, f64); 2],
    /// Worked out again, while that is on the page.
    fair: Option<Checked>,
    /// When it closes by itself is put off for as long as it is checked, and after a skip.
    from: f64,
    jump: f64,
}

fn cues(f: &Fight) -> Vec<Cue> {
    cues_of(f.show.start_at, f.show.rounds.len() as u32)
}

/// Which of `a` and `b` one of the two is.
fn end_of(fight: &Fight, side: Side) -> End {
    if (side == Side::You) == fight.first { End::A } else { End::B }
}

impl Window {
    pub fn new(id: i64, now: f64, battle: &Battle) -> Window {
        Window {
            id,
            hands: Hands::fresh(now),
            called: false,
            heard: battle.time(),
            cues: battle.fight.as_deref().map_or_else(Vec::new, cues).into_iter(),
            reels: Known::default(),
            sums: [(0, now); 2],
            fair: None,
            from: now,
            jump: battle.jump,
        }
    }

    /// Once a frame, whatever is shown. True: seen enough.
    pub fn step(&mut self, cx: &mut Cx, battle: &Battle) -> bool {
        let Some(f) = &battle.fight else { return false };
        let (time, n) = (battle.time(), f.show.rounds.len() as u32);
        while let Some(cue) = self.cues.as_slice().first().filter(|c| c.at <= time).copied() {
            self.cues.next();
            if cue.at > self.heard && time - cue.at < LATE {
                match cue.what {
                    What::Call => cx.sound(if f.show.won == Won::You { "youWon" } else { "stamp" }),
                    What::Arrive if f.show.won != Won::Both => cx.sound_of("coinIn", 2.0),
                    _ => {}
                }
            }
        }
        self.heard = self.heard.max(time);
        let beat = beat_at(f.show.start_at, n, time);
        for (side, sum) in SIDES.into_iter().zip(&mut self.sums) {
            let now = f.show.rounds[..beat.counted as usize].iter().map(|r| r.of(side).value).sum();
            if sum.0 != now {
                *sum = (now, cx.now);
            }
        }
        if self.called != beat.called {
            self.called = beat.called;
        }
        if self.fair.is_some() || self.jump != battle.jump {
            (self.from, self.jump) = (cx.now, battle.jump);
        }
        let closes = (known_at(f.show.start_at, n - 1) + STAYS - time).max(0.0);
        self.fair.is_none() && closes <= 0.0 && (cx.now - self.from) * 1000.0 >= LEAST
    }

    /// True: on, or out.
    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, battle: &mut Battle, signs: &Signs, us: Who) {
        let Some(f) = battle.fight.clone() else { return };
        let (time, rounds) = (battle.time(), &f.show.rounds);
        let beat = beat_at(f.show.start_at, rounds.len() as u32, time);
        ui.keep_animating();
        self.hands.keys(ui);
        let mut on = false;
        if self.fair.is_none() && ui.take_key(|k| k.is(NamedKey::Escape) && !k.repeat) {
            on = true;
        }
        if !beat.called {
            let drop = rounds[beat.round as usize].clone();
            for (i, side) in SIDES.into_iter().enumerate() {
                let out = self.reels.of(f.show.battle, beat.round, end_of(&f, side)).out;
                if time >= known_at(f.show.start_at, beat.round) + out {
                    let d = drop.of(side);
                    let at = at(ui, signs.cases[i], ([0.42, 0.58][i], 0.62));
                    dropped(ui, (i, beat.round), at, &Good::of(&d.item), d.value);
                }
            }
            pips(ui, rounds.len() as u32, beat.known, beat.round);
        } else {
            let (end, ink) = match f.show.won {
                Won::You => ("You win".to_owned(), kit::YELLOW),
                Won::They => (format!("{} wins", f.with.name), kit::CREAM),
                Won::Both => ("Equal".to_owned(), kit::CREAM),
            };
            let size = (1800.0 / end.chars().count() as f32).min(108.0);
            let t = since(ui, Id::global(("called", self.id)), true).unwrap_or(0.0);
            word(ui, t, &end, size, 16.0, ink);
            let ours: Vec<Good> = rounds
                .iter()
                .flat_map(|r| {
                    [(Won::They != f.show.won).then_some(&r.you), (Won::You == f.show.won).then_some(&r.they)]
                })
                .flatten()
                .map(|d| Good::of(&d.item))
                .collect();
            if !ours.is_empty() {
                let up = 1.0 - eased(ui, t - 1.2, 300.0, Curve::Bezier(0.2, 0.9, 0.3, 1.15));
                let words = if f.show.won == Won::You { "All yours" } else { "Yours" };
                strip(ui, words, &ours, 0, up, us.name);
            }
        }
        for (i, place, or) in [(0, signs.heads[0], (0.309, 0.126)), (1, signs.heads[1], (0.714, 0.15))] {
            let (sum, other) = (self.sums[i], self.sums[1 - i].0);
            if sum.0 > 0 {
                let ink = if sum.0 > other { kit::YELLOW } else { kit::CREAM };
                over_head(ui, i, at(ui, place, or), sum.0, (cx.now - sum.1) as f32, ink);
            }
        }
        let room = kit::room(ui);
        let acts = col().inset(Len::Auto, Len::Auto, room.edge, 30.0).min_width(130.0).gap(16.0);
        acts.show(ui, |ui| {
            if beat.called && slab("Check").sym(symbols::SEARCH).small().center().show(ui).clicked {
                cx.sound("uiClick");
                let no = Checked { terms: false, hash: false, yours: false, rounds: false };
                self.fair = Some(f.agreed.as_ref().map_or(no, |agreed| check(&f.show, agreed)));
            }
            let one = if beat.called { slab("Close").tone(Tone::Yellow) } else { slab("Skip").sym(symbols::AFTER) };
            kit::place::content();
            let r = one.id(Id::global("battle-on")).center().show(ui);
            kit::place::back(r.id);
            on |= r.clicked;
        });
        if on {
            cx.sound("uiBack");
            if beat.called { battle.leave() } else { battle.skip() }
        }
        self.hands.cover(ui);
        if let Some(checked) = self.fair
            && !fair(ui, checked)
        {
            cx.sound("uiBack");
            self.fair = None;
        }
    }
}

fn over_head(ui: &mut Ui, i: usize, at: Vec2, sum: i64, t: f32, ink: Color) {
    let k = eased(ui, t, 420.0, Curve::Bezier(0.25, 1.6, 0.4, 1.0));
    let style = kit::big(74.0).line_height(0.9);
    let el = row().key(("sum", i)).at(at.x - 300.0, at.y - 67.0).width(600.0).justify(Justify::Center);
    el.pivot(0.5, 1.0).scale(1.7 - 0.7 * k).show(ui, |ui| {
        loud(ui, &written(sum), style, ink, 5.0);
    });
}

fn dropped(ui: &mut Ui, id: (usize, u32), at: Vec2, good: &Good, value: i64) {
    let t = since(ui, Id::global(("drop", id)), true).unwrap_or(0.0);
    let k = eased(ui, t, 240.0, Curve::Bezier(0.3, 1.6, 0.5, 1.0));
    let el = col().key(("drop", id)).at(at.x - 105.0, at.y).width(210.0).gap(5.0).align(Align::Center);
    el.pivot(0.5, 1.2).scale(k).show(ui, |ui| {
        let back = lip(good.tier).unwrap_or(PAPER_LIP);
        row().pads(10.0, 3.0, 10.0, 4.0).corners(kit::ROUND).fill(back).show(ui, |ui| {
            line(&written(value), kit::MID.line_height(1.0)).color(INK).show(ui);
        });
        tag(&good.name, kit::CONTROL.line_height(1.05)).show(ui);
    });
}

/// A case that is open: with a dark lock.
const OPENED: Icon = Icon::new(
    "plaza-opened",
    r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M2 11.500h22V23H2z"></path><path d="M4.500 4h17L24 9.700H2z"></path><path fill="#241630" d="M10 8.500h6v7h-6z"></path></svg>"##,
);

fn pips(ui: &mut Ui, n: u32, known: u32, round: u32) {
    let all = row().inset(0.0, 26.0, 0.0, Len::Auto).justify(Justify::Center).gap(12.0);
    all.show(ui, |ui| {
        for i in 0..n {
            ui.canvas(block().key(i).size(40.0, 40.0), |p, size| {
                let r = size.to_rect();
                let (ink, sign) = match () {
                    () if i < known => (kit::YELLOW, OPENED),
                    () if i == round => (kit::CREAM, symbols::CRATE.0[0]),
                    () => (kit::CREAM.alpha(0.42), symbols::CRATE.0[3]),
                };
                p.icon(sign, r.translate(vec2(0.0, 3.0)), INK.alpha(0.75 * ink.a));
                p.icon(sign, r, ink);
            });
        }
    });
}

/// All of it worked out again here, from the numbers of both sides. False: closed.
fn fair(ui: &mut Ui, is: Checked) -> bool {
    dialog(ui, "battle-fair", 560.0, |ui, close| {
        line("Worked out again", kit::big(44.0)).color(kit::CREAM).show(ui);
        col().gap(16.0).show(ui, |ui| {
            for (ok, words_) in [
                (is.terms, "The battle you agreed to"),
                (is.hash, "The number promised before that"),
                (is.yours, "Your own number is in it"),
                (is.rounds, "Every case follows from the numbers"),
            ] {
                row().key(words_).gap(12.0).align(Align::Center).show(ui, |ui| {
                    let (sign, ink) =
                        if ok { (symbols::CHECK, kit::cloth(Tone::You).face) } else { (symbols::CLOSE, TOMATO) };
                    icon(sign.0[0], 1.2 * kit::LABEL.size).color(ink).show(ui);
                    line(words_, words(21.0).line_height(1.2)).color(kit::CREAM).show(ui);
                });
            }
        });
        row().show(ui, |ui| {
            let one = slab("Close").id(Id::global("fair-close")).tone(Tone::Yellow).center().min_width(150.0);
            if one.show(ui).clicked {
                *close = true;
            }
        });
    })
}
