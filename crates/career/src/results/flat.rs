//! The row as the page draws it: plain blocks that come up, a robot on each, and who it is. The web
//! game has it in 3D on the map that was played, too; this is its other one, for where that cannot be.

use aim_ui::prelude::*;
use ig_shell::Cx;
use ig_shell::kit::{CREAM, big, words};
use ig_shell::names;

use super::row::{Mark, Row, Spot, kills};
use crate::juice::{self, Air, CHIPS, Cues, LAND_HIT, Pose, land_in, part, pop_in};
use crate::known::{known, paint, slab_color};
use crate::parts::{self, INK, fit, standing, tag, tagged};

const LIP: f32 = 9.0;
const GAP: f32 = 10.0;
/// Between the teams.
const APART: f32 = 56.0;
/// Everything there is for the row, and for the highest block.
const WIDE: f32 = 1220.0;
const HIGH: f32 = 250.0;
/// From the lower edge of the window to the floor.
const FLOOR: f32 = 174.0;
const PLAIN: [Color; 2] = [Color::hex(0x6D5A86), Color::hex(0x4B3B62)];
const TEAMS: [[Color; 2]; 2] =
    [[Color::hex(0xC25245), Color::hex(0x8F3A30)], [Color::hex(0x4A78AC), Color::hex(0x335781)]];
/// What their robots are painted in.
const TEAM_HEX: [&str; 2] = ["cf4a3a", "3f78b8"];
/// Before the first block moves.
pub const START: f32 = 0.05;
const PAPER: [Color; 3] = [Color::hex(0xFFC71F), CREAM, Color::hex(0xFFD95C)];

#[derive(Clone, Copy, PartialEq)]
enum Cue {
    /// A block stands, so many after the first.
    Stop(usize),
    Stamp,
    Won,
}

/// The row with its times.
pub struct Flat {
    pub row: Row,
    cues: Cues<Cue>,
    /// When each of them stands, and all.
    pub stands: Vec<f32>,
    pub up: f32,
    /// Nothing comes up: on a slow machine the row in three dimensions is one picture.
    pub still: bool,
}

/// The one of these pictures in the colour somebody's robot has here: that of their team.
pub fn in_color(kind: &str, s: &Spot) -> String {
    match s.side {
        Some(side) => format!("{kind}-{}", TEAM_HEX[side]),
        None => parts::robot(kind, &s.who.name, &s.who.looks),
    }
}

pub fn my_mark() -> Id {
    Id::global("career-my-mark")
}

impl Flat {
    pub fn new(row: Row) -> Flat {
        Flat { row, cues: Cues::new(Vec::new()), stands: Vec::new(), up: 0.0, still: false }.timed(false)
    }

    /// The same row with the times of one that comes up, or of a still one.
    pub fn timed(self, still: bool) -> Flat {
        let row = self.row;
        // The lowest first, each a step higher.
        let mut order: Vec<usize> = (0..row.spots.len()).collect();
        order.sort_by(|a, b| row.spots[*a].h.total_cmp(&row.spots[*b].h));
        let mut stands = vec![0.0; order.len()];
        let mut cues = Vec::new();
        for (step, i) in order.into_iter().enumerate() {
            let s = &row.spots[i];
            stands[i] = START + if still { 0.1 + step as f32 * 0.05 } else { s.stands() };
            cues.push(match s.who.me {
                true => (stands[i] + 0.02 + 0.42 * LAND_HIT, Cue::Stamp),
                false => (stands[i], Cue::Stop(step)),
            });
        }
        let up = if still { START + 0.35 } else { stands.iter().copied().fold(START, f32::max) };
        if row.spots.iter().any(|s| s.won && s.who.me) {
            cues.push((up, Cue::Won));
        }
        Flat { row, cues: Cues::new(cues), stands, up, still }
    }

    /// What is heard of it, and what flies.
    pub fn hear(&mut self, ui: &mut Ui, cx: &mut Cx, air: &mut Air, t: f32) {
        while let Some(cue) = self.cues.due(t) {
            match cue {
                Cue::Stop(step) => cx.sound_of("blockStop", step as f32),
                Cue::Won => cx.sound("youWon"),
                Cue::Stamp => {
                    cx.sound("stamp");
                    if let Some(r) = ui.rect_of(my_mark()) {
                        air.burst(juice::Burst { spread: r.w * 0.3, ..CHIPS }, r.center(), &PAPER, cx);
                    }
                }
            }
        }
        if t < self.up + 1.0 {
            ui.keep_animating();
        }
    }

    /// Whoever was pressed.
    pub fn view(&mut self, ui: &mut Ui, t: f32) -> Option<usize> {
        let window = ui.window();
        let spots = &self.row.spots;
        let n = spots.len() as f32;
        let next_team = |i: usize| i > 0 && spots[i].side != spots[i - 1].side;
        let apart = if (0..spots.len()).any(next_team) { APART } else { 0.0 };
        let wide = ((WIDE - GAP * (n - 1.0) - apart) / n).min(190.0);
        let mut x = (window.x - wide * n - GAP * (n - 1.0) - apart) / 2.0;
        let mut pressed = None;
        // Nothing of a block is seen below the floor.
        let ground = block().inset(0.0, 0.0, 0.0, FLOOR - LIP - 1.0).clip();
        ground.show(ui, |ui| {
            for (i, s) in spots.iter().enumerate() {
                if next_team(i) {
                    x += APART;
                }
                let high = HIGH * (0.22 + 0.78 * s.who.kills as f32 / self.row.best as f32);
                let at = vec2(x, window.y - FLOOR - high * (1.0 - s.below(t - START)));
                if one(ui, s, rect(at.x, at.y, wide, high), t - START, self.row.points) {
                    pressed = Some(i);
                }
                x += wide + GAP;
            }
        });
        pressed
    }
}

fn one(ui: &mut Ui, s: &Spot, at: Rect, t: f32, points: bool) -> bool {
    let (wide, high) = (at.w, at.h);
    let frame = ((wide + 8.0) * 1.28).min(188.0);
    let bust = frame * known().pictures.bust[0] * 0.645;
    // From its head to the floor. Under the names there is a little room.
    let over = if s.who.left { 0.0 } else { bust.max(40.0) } + 5.0;
    let id = Id::global(("career-spot", &s.who.id));
    let robot = !s.who.bot && !s.who.left;
    let mut el = block().id(id).at(at.x, at.y - over).size(wide, high + over);
    if robot {
        el = el.clickable();
    }
    let r = el.show(ui, |ui| {
        let colors = match (s.who.me, s.side) {
            (true, _) => {
                let mine = match s.side {
                    Some(side) => slab_color(known_color(TEAM_HEX[side])),
                    None => slab_color(paint(&s.who.name, &s.who.looks)),
                };
                [mine, s.side.map_or(mine.mix(INK, 0.34), |side| TEAMS[side][1])]
            }
            (false, Some(side)) => TEAMS[side],
            (false, None) => PLAIN,
        };
        if !s.who.left {
            let el = block().at((wide - frame) / 2.0, 5.0).size(frame, over - 5.0);
            standing(ui, el, &in_color("career/bust", s), bust);
        }
        ui.canvas(block().at(0.0, over).size(wide, high), |p, size| {
            let (all, corners) = (
                size.to_rect(),
                Corners([Corner::Round(5.0), Corner::Round(5.0), Corner::Round(4.0), Corner::Round(4.0)]),
            );
            p.shape(all.translate(vec2(0.0, LIP)), corners, colors[1], None);
            p.shape(all, corners, colors[0], None);
            // Ours stands on the colour of our team.
            if let Some(side) = s.side.filter(|_| s.who.me) {
                let foot = rect(0.0, size.y - 20.0, size.x, 20.0);
                p.clipped(foot, Corners::SQUARE, |p| p.shape(all, corners, TEAMS[side][0], None));
            }
        });
        if let Some(mark) = s.mark {
            let (size, pose) = match s.who.me {
                true => ((0.84 * wide).min(122.0), land_in(part(t, s.stands() + 0.02, 0.42), 2.1)),
                false => ((0.74 * wide).min(72.0), pop_in(part(t, s.stands(), 0.24))),
            };
            on_block(ui, mark, s.who.me, rect((wide - size) / 2.0, over + (high - size) / 2.0, size, size), pose);
        }
        let named = if s.who.me { 30.0 } else { 26.0 };
        let seen = if s.who.left { 0.45 } else { 1.0 };
        let el = col().inset(-4.0, Len::Auto, -4.0, high + over).align(Align::Center);
        el.show(ui, |ui| {
            let shown = part(t, s.stands(), 0.16).clamp(0.0, 1.0);
            let bot = if s.who.bot { 0.35 * named + 0.72 * named * 1.5 } else { 0.0 };
            let style = fit(ui, &s.who.name, words(named), wide + 8.0 - bot, 15.0 / named);
            let style = names::style(&mut ui.res.text, &s.who.name, names::font_of(&s.who.looks), style);
            row().height(named * 1.2).gap(0.25 * style.size).opacity(shown * seen).show(ui, |ui| {
                tag(ui, &s.who.name, style, CREAM, wide + 8.0 - bot);
                if s.who.bot {
                    tag(ui, "Bot", words((0.72 * style.size).max(12.5)), CREAM.fade(0.8), 80.0);
                }
            });
            let count = kills(s.kills(t), points);
            row().height(28.8).opacity(seen).show(ui, |ui| {
                tagged(ui, 24.0, CREAM, |ui, color, [a, b]| {
                    number(&count, words(24.0)).color(color).shadow(a).shadow(b).show(ui);
                });
            });
            if s.note {
                row().height(26.4).show(ui, |ui| tag(ui, "Won, they left", words(22.0), CREAM, wide + 60.0));
            }
        });
    });
    r.clicked
}

fn known_color(hex: &str) -> Color {
    crate::known::color(&format!("#{hex}"))
}

pub fn on_block(ui: &mut Ui, mark: Mark, me: bool, at: Rect, pose: Pose) {
    let el = block().at(at.x, at.y).size(at.w, at.h);
    let el = if me { el.id(my_mark()) } else { el };
    ui.canvas(pose.on(el), |p, size| {
        let all = size.to_rect();
        let (word, k) = match mark {
            Mark::Place(nth) => return parts::place(p, all, nth, !me, true),
            Mark::Number(nth) => {
                let (nth, style) = (nth.to_string(), big(46.0));
                let at = vec2((size.x - p.number_width(&nth, style)) / 2.0, (size.y - 46.0) / 2.0);
                p.number_shadow(&nth, style, at, Shadow::glow(16.0, INK.alpha(0.6)));
                p.number_shadow(&nth, style, at, Shadow { offset: vec2(0.0, 2.5), ..Shadow::glow(0.0, INK) });
                p.number(&nth, style, at, CREAM);
                return;
            }
            Mark::Win => ("WIN", size.x / 240.0),
            Mark::Lost => ("LOST", size.x / 240.0),
            Mark::Draw => ("DRAW", size.x / 240.0),
        };
        // The drawing reaches a little beyond the badge, each by as much as its picture has.
        let (picture, out, tall, foot) =
            if mark == Mark::Win { ("career/win", 0.05, 78.0, 149.0) } else { ("place-4-hud", 0.125, 80.0, 148.0) };
        let id = p.res.images.get(picture);
        p.image(id, all.inset(-size.x * out), Corners::SQUARE, 1.0);
        let style = big(tall * k);
        let x = (size.x - p.number_width(word, style)) / 2.0;
        p.number(word, style, vec2(x, foot * k - 0.85 * style.size), CREAM);
    });
}

/// The score of the two teams, hanging from the upper edge.
pub fn score(ui: &mut Ui, [red, blue]: [u32; 2]) {
    let top = row().inset(0.0, 0.0, 0.0, Len::Auto).justify(Justify::Center).align(Align::Start);
    top.show(ui, |ui| {
        for (i, (n, other)) in [(red, blue), (blue, red)].into_iter().enumerate() {
            let (high, size) = if n > other { (73.0, 62.0) } else { (55.0, 45.0) };
            let round = |on: bool| if on { Corner::Round(6.0) } else { Corner::Square };
            let corners =
                Corners([Corner::Square, Corner::Square, round(i == 1 || n > other), round(i == 0 || n > other)]);
            let el = row().key(i).size(112.0, high).center().corners(corners).fill(known_color(TEAM_HEX[i]));
            el.show(ui, |ui| number(n, big(size)).color(ig_shell::kit::BRIGHT).show(ui));
        }
    });
}
