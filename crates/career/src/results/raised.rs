//! The row in three dimensions, on the map that was played: the game stands everyone on their block
//! ([`Lineup`]), and this writes over their heads who they are, and on each block how it ended. `InRow`
//! in the web's `src/screens/results/Results.tsx`.

use std::cell::Cell;
use std::rc::Rc;

use aim_ui::prelude::*;
use ig_items::Slot;
use ig_shell::kit::{CREAM, words};
use ig_shell::staged::{Lineup, OnBlock, RowSaid, row_rules};
use ig_shell::{Cx, Doll, Shown, names};

use super::flat::{Flat, START, on_block};
use super::row::{Mark, Row, Spot, kills};
use crate::juice::{ease_out, land_in, part, pop_in};
use crate::known::{paint, slab_color};
use crate::parts::{INK, fit};

/// So long everybody has time to get dressed. Then it is the flat row, and stays it.
const WAIT: f64 = 1.5;
/// The smallest window that it fits in, 1100 by 481 points there.
const LEAST: Vec2 = vec2(1439.0, 697.0);
/// How a page over a scene is darkened at its lower and upper ends.
const SHADE: Color = Color::hex(0x281436);
/// What lies under each line: the edges of an arena run right behind them.
const GROUND: Color = INK.alpha(0.82);
/// Between a name and the hat under it, and two names side by side; and one line of them.
const OVER: f32 = 8.0;
const APART: f32 = 14.0;
const LINE: f32 = 30.0;
/// Below its name a robot can be pressed as well.
const REACH: f32 = 190.0;

pub struct Raised {
    lineup: Rc<Lineup>,
    /// Since when we wait, and when we were last built.
    since: Option<f64>,
    last: f64,
    /// How far each name is out of the way of the one before it.
    lifts: Vec<f32>,
}

impl Raised {
    /// None: there is no spot for a row on this map.
    pub fn new(row: &Row, map: &str) -> Option<Raised> {
        let rules = row_rules();
        rules.spot(map).filter(|_| crate::DOLLS && !row.spots.is_empty())?;
        let who: Vec<_> = row.spots.iter().map(|s| (s.who.me, s.side)).collect();
        let places = rules.places(&who);
        // Of a match that somebody lost, those clap slowly, one after another.
        let decided = row.spots.iter().any(|s| matches!(s.mark, Some(Mark::Win | Mark::Lost)));
        let mut sorry = 0;
        let stands = row.spots.iter().zip(places).map(|(s, place)| {
            let own = paint(&s.who.name, &s.who.looks);
            let team = |side: usize| rules.tone(["red", "blue"][side]);
            let does = if decided && !s.won {
                sorry += 1;
                ("emote.slowclap".into(), (sorry - 1) as f32 * rules.clap_step)
            } else {
                (s.who.looks.get(Slot::Emote).map_or("emote.cheer".into(), |l| l.id.clone()), 0.0)
            };
            OnBlock {
                name: s.who.name.clone(),
                looks: s.who.looks.clone(),
                robot: (!s.who.left).then_some(own),
                place,
                high: s.h,
                block: if s.who.me { slab_color(own) } else { s.side.map_or(rules.tone("plain"), team) },
                foot: s.side.filter(|_| s.who.me).map(team),
                does,
                won: s.won.then(|| slab_color(own)),
            }
        });
        let lineup = Lineup { map: map.into(), row: stands.collect(), said: Cell::new(RowSaid::default()) };
        Some(Raised { lineup: Rc::new(lineup), since: None, last: 0.0, lifts: Vec::new() })
    }

    fn show(&self, ui: &Ui, cx: &mut Cx, since: Option<f32>) {
        let what = Shown::Row(self.lineup.clone(), since);
        cx.dolls.push(Doll { at: ui.window().to_rect(), what, turn: 0.0, near: 1.0 });
    }

    /// Whether the row can begin. `Err`: there will be none.
    pub fn ready(&mut self, ui: &mut Ui, cx: &mut Cx) -> Result<bool, ()> {
        let window = ui.window();
        let since = *self.since.get_or_insert(cx.now);
        let ready = self.lineup.said.get().ready;
        if window.x < LEAST.x || window.y < LEAST.y || (!ready && cx.now - since > WAIT) {
            return Err(());
        }
        if !ready {
            self.show(ui, cx, None);
            ui.keep_animating();
        }
        Ok(ready)
    }

    /// `t`: seconds since the row began. Whoever was pressed.
    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, flat: &Flat, t: f32) -> Option<usize> {
        self.show(ui, cx, Some(t - START));
        ui.keep_animating();
        let (rules, window, row) = (row_rules(), ui.window(), &flat.row);
        let aspect = window.x / window.y;
        let over = |at: [f32; 3]| {
            let p = rules.project(at, aspect);
            vec2(p.x * window.x, p.y * window.y)
        };
        let n = row.spots.len();
        let room = if n > 5 {
            218.0
        } else if n > 3 {
            196.0
        } else {
            226.0
        };
        let tall = self.lineup.said.get().tall;
        let up = if flat.still { f32::INFINITY } else { t - START };
        let all: Vec<_> = row.spots.iter().zip(&self.lineup.row).collect();

        // Where every name would be, if it had the window to itself.
        let mut names: Vec<(Vec2, f32, f32)> = Vec::with_capacity(n);
        for (i, (s, on)) in all.iter().enumerate() {
            let [x, d, _] = on.place;
            let lines = lines(s);
            // In the window, and below the score of the teams.
            let front = over([x, 0.0, d - 0.5]).x / window.x;
            let score = row.sides.is_some() && (front - 0.5).abs() < 0.13;
            let least = if score { 82.0 } else { 24.0 } + lines;
            let at = over([x, rules.risen(on.high, up) + tall[i.min(tall.len() - 1)], d]);
            let wide = ui.rect_of(name_of(i)).map_or(0.0, |r| r.w);
            names.push((vec2(at.x, (at.y - OVER).max(least)), least, wide));
        }
        let lifts = lifts_of(&names);
        // (Hands go up and down: no jumps.)
        let dt = (cx.now - self.last).clamp(0.0, 0.1) as f32;
        let quick = if self.lifts.len() == n { 1.0 - (-14.0 * dt).exp() } else { 1.0 };
        self.lifts.resize(n, 0.0);
        self.lifts.iter_mut().zip(&lifts).for_each(|(now, to)| *now += (to - *now) * quick);
        self.last = cx.now;

        let mut pressed = None;
        for (i, (s, on)) in all.iter().enumerate() {
            let (at, least, _) = names[i];
            let foot = vec2(at.x, (at.y - self.lifts[i]).max(least - 20.0));
            if label(ui, s, i, n, foot, room, (flat, t)) {
                pressed = Some(i);
            }
            let Some(mark) = s.mark else { continue };
            let [x, d, _] = on.place;
            let top = over([x, on.high, d - 0.5]);
            let low = over([x, if on.foot.is_some() { rules.foot } else { 0.0 }, d - 0.5]).y;
            let high = low - top.y;
            let (size, mut y) = match mark {
                _ if s.who.me => ((high * 0.84).clamp(96.0, 122.0), (top.y + low) / 2.0),
                Mark::Number(_) => (80.0, (top.y + low) / 2.0),
                Mark::Win => (96.0, (top.y + low) / 2.0),
                _ => ((high * 0.86).min(72.0), (top.y + low) / 2.0),
            };
            if s.who.me && high < size {
                // On a low block it stands out over the top, never far below.
                y = (y + 2.0).min(low + 6.0 - size / 2.0);
            }
            let stands = flat.stands[i];
            let pose = match s.who.me {
                true => land_in(part(t, stands + 0.02, 0.42), 2.1),
                false => pop_in(part(t, stands, 0.24)),
            };
            on_block(ui, mark, s.who.me, rect(top.x - size / 2.0, y - size / 2.0, size, size), pose);
        }
        pressed
    }
}

/// What a page over a scene lies on.
pub fn shade(ui: &mut Ui) {
    ui.canvas(block().cover().inert(), |p, size| {
        for (way, a) in [(0.0, 0.5), (180.0, 0.46)] {
            let stops = [(0.0, SHADE.alpha(a)), (0.26, SHADE.alpha(0.0))];
            p.gradient(size.to_rect(), Corners::SQUARE, way, &stops);
        }
    });
}

fn name_of(i: usize) -> Id {
    Id::global(("career-row-name", i))
}

/// How high what is written over somebody is.
fn lines(s: &Spot) -> f32 {
    let (name, note) = (if s.who.me { 36.0 } else { 32.0 }, if s.note { 27.0 } else { 0.0 });
    name + 29.0 + note
}

/// Two names side by side that would touch: the right one goes a line up, over its neighbour. Of each
/// the middle of its foot, and how wide it is.
fn lifts_of(names: &[(Vec2, f32, f32)]) -> Vec<f32> {
    let mut up = vec![0.0; names.len()];
    for i in 1..names.len() {
        let ((left, _, wide_left), (at, _, wide)) = (names[i - 1], names[i]);
        let over = left.y - up[i - 1] - LINE;
        let touch = at.x - left.x < (wide + wide_left) / 2.0 + APART;
        if touch && at.y > over && at.y < over + 2.0 * LINE {
            up[i] = at.y - over;
        }
    }
    up
}

/// Who it is, over `foot`. True: they were pressed.
fn label(ui: &mut Ui, s: &Spot, i: usize, n: usize, foot: Vec2, room: f32, (flat, t): (&Flat, f32)) -> bool {
    let high = lines(s);
    let robot = !s.who.bot && !s.who.left;
    let side = if n > 5 { 0.31 } else { 0.22 };
    let wide = room * (1.0 - 2.0 * side);
    let id = Id::global(("career-spot", &s.who.id));
    let area = block().id(id).at(foot.x - wide / 2.0, foot.y - high).size(wide, high + REACH);
    let pressed = if robot { area.clickable().leaf(ui).clicked } else { false };

    let seen = if s.who.left { 0.7 } else { 1.0 };
    let shown = part(t, flat.stands[i], 0.16).clamp(0.0, 1.0);
    let ground = |size: f32| row().height(size * 1.2).pad_x(0.36 * size).round(5.0).fill(GROUND);
    let count = match flat.still {
        true => (s.who.kills as f32 * ease_out(((t - START) / 0.8).clamp(0.0, 1.0))).round() as u32,
        false => s.kills(t - START),
    };
    let window = ui.window();
    let el = col().inset(foot.x - room / 2.0, Len::Auto, Len::Auto, window.y - foot.y).width(room);
    el.align(Align::Center).inert().show(ui, |ui| {
        let named = if s.who.me { 30.0 } else { 26.0 };
        let bot = if s.who.bot { 0.35 * named + 0.72 * named * 1.6 } else { 0.0 };
        let most = room - 0.72 * named - bot;
        let style = fit(ui, &s.who.name, words(named), most, 15.0 / named);
        let style = names::style(&mut ui.res.text, &s.who.name, names::font_of(&s.who.looks), style);
        let el = ground(style.size).id(name_of(i)).gap(0.35 * style.size).opacity(shown * seen);
        el.show(ui, |ui| {
            line(&s.who.name, style).color(CREAM).max_width(most).show(ui);
            if s.who.bot {
                line("Bot", words((0.72 * style.size).max(12.5))).color(CREAM.fade(0.8)).show(ui);
            }
        });
        ground(24.0).opacity(seen).show(ui, |ui| {
            number(kills(count, flat.row.points), words(24.0)).color(CREAM).show(ui);
        });
        if s.note {
            ground(22.0).show(ui, |ui| line("Won, they left", words(22.0)).color(CREAM).show(ui));
        }
    });
    pressed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_goes_over_the_one_it_would_touch() {
        let name = |x: f32, y: f32| (vec2(x, y), 0.0, 120.0);
        assert_eq!(lifts_of(&[name(100.0, 300.0), name(300.0, 300.0)]), [0.0, 0.0]);
        assert_eq!(lifts_of(&[name(100.0, 300.0), name(200.0, 300.0)]), [0.0, 30.0]);
        // Far enough above it already.
        assert_eq!(lifts_of(&[name(100.0, 300.0), name(200.0, 200.0)]), [0.0, 0.0]);
    }
}
