//! The picture over the whole window behind whoever won, or whose play it was: their card or the colour
//! of their team, what is said, and how it comes and goes. `Pictures` and `.rc-pic` of the web's
//! `replay-cards`.

use aim_ui::prelude::*;
use ig_shell::card::{self, Card};

use super::{CREAM, EASE_IN, STAMP, Star, WORD, big, kit, place_on};
use crate::play::{Game, team_name};

/// Seconds: it comes down, swings once, and goes up again. The next one covers it after so long.
const DROP: f32 = 0.2;
const SWING: f32 = 0.11;
const LIFT: f32 = 0.2;
const COVERED: f32 = 0.2;
/// Calm: it only appears.
const FADE: f32 = 0.1;
/// In heights of the window: from where it comes, how far it swings back, and how much higher it is for that.
const ABOVE: f32 = 1.12;
const SWINGS: f32 = 0.023;
const MORE: f32 = 0.04;
/// A team's colour behind its best (`.rc-side`): red, blue.
const SIDES: [Color; 2] = [Color::hex(0xC25245), Color::hex(0x4A78AC)];
/// How far down a border reaches in, on the left, above and below: shares of the picture.
const INSIDE: [f32; 3] = [0.02222, 0.038, 0.0765];

pub struct Picture<'a> {
    pub card: &'a Card,
    pub color: Color,
    /// They have won, or else it is their play that comes.
    pub won: bool,
    /// Theirs, if it has won.
    pub team: Option<u8>,
}

pub fn paint(p: &mut Painter, size: Vec2, now: &Picture) {
    let all = rect(0.0, 0.0, size.x, size.y * (1.0 + MORE));
    let mut dark = all;
    match now.team {
        Some(team) => card::plain(p, all, Corners::SQUARE, SIDES[usize::from(team).min(1)]),
        None => {
            card::window_art(p, all, now.card, now.color, if now.won { 0.9 } else { 0.55 }, size.y * MORE);
            if now.card.layers(true)[2].is_some() {
                let [left, above, below] = INSIDE;
                let (x, y) = (left * all.w, above * all.h);
                dark = rect(x, y, all.w - x, all.h * (1.0 - above - below));
            }
        }
    }
    p.gradient(dark, Corners::SQUARE, 90.0, &[(0.0, kit::INK.alpha(0.52)), (0.62, kit::INK.alpha(0.0))]);
}

impl<'a> Picture<'a> {
    pub fn of(star: &'a Star) -> Picture<'a> {
        Picture { card: &star.card, color: star.color, won: false, team: None }
    }

    fn show(&self, ui: &mut Ui, down: f32, seen: f32) {
        let high = ui.window().y;
        // (It moves so fast that it may lie between two pixels.)
        ui.canvas(block().cover().offset(0.0, down * high).opacity(seen).inert(), |p, size| paint(p, size, self));
    }

    pub fn comes(&self, ui: &mut Ui, age: f32, calm: bool) {
        if calm {
            return self.show(ui, 0.0, (age / FADE).clamp(0.0, 1.0));
        }
        let swing = (age - DROP) / SWING;
        let down = match swing {
            ..0.0 => -ABOVE * (1.0 - (age / DROP).max(0.0)),
            0.0..0.45 => -SWINGS * (1.0 + MORE) * swing / 0.45,
            0.45..1.0 => -SWINGS * (1.0 + MORE) * (1.0 - swing) / 0.55,
            _ => 0.0,
        };
        self.show(ui, down, 1.0);
    }

    /// The next one comes down over it.
    pub fn under(&self, ui: &mut Ui, age: f32) {
        if age < COVERED {
            self.show(ui, 0.0, 1.0);
        }
    }

    /// It goes, and the play begins behind it.
    pub fn goes(&self, ui: &mut Ui, age: f32, calm: bool) {
        match calm {
            true if age < FADE => self.show(ui, 0.0, 1.0 - age / FADE),
            false if age < LIFT => self.show(ui, -ABOVE * EASE_IN.at(age / LIFT), 1.0),
            _ => {}
        }
    }

    /// What is said of them, on the left. `seen`: how much of it is still there.
    pub fn words(&self, ui: &mut Ui, game: &Game, (age, calm): (f32, bool), seen: f32) {
        let team = self.team.map(team_name);
        let lines = match (self.won, team) {
            (true, Some(team)) => [Some(team), Some("wins")],
            (true, None) => [Some("Winner"), None],
            (false, _) => [Some("Play of"), Some("the game")],
        };
        let (size, up) = match (lines[1], team) {
            (None, _) => (250.0, 10.0),
            (_, Some(_)) => (186.0, 0.0),
            _ => (212.0, 0.0),
        };
        let window = ui.window();
        let size = if window.x < window.y { 0.21 * window.x } else { size };
        let edge = kit::room(ui).edge;
        let el = col().at(edge, window.y / 2.0 - 285.0 - up).align(Align::Start).inert().opacity(seen);
        el.show(ui, |ui| {
            for (i, words) in lines.into_iter().flatten().enumerate() {
                let el = row().key(i).height(size * 0.953).pivot(0.0, 0.6);
                WORD.on(el, age - 0.2 - i as f32 * 0.08, calm).show(ui, |ui| said(ui, words, size));
            }
            if !self.won {
                return;
            }
            let t = age - 0.5;
            if team.is_some() {
                let (a, b) = game.standing();
                let score = format!("{} – {}", a.max(b), a.min(b));
                let el = row().margin_top(26.0).height(108.0);
                WORD.on(el, t, calm).show(ui, |ui| said(ui, &score, 108.0));
            } else {
                let el = row().margin_top(42.0);
                STAMP.on(el, t, calm).show(ui, |ui| place_on(ui, "menu", 1, 210.0, false));
            }
        });
    }
}

/// In the big face, with a hard edge below and a dark around it.
fn said(ui: &mut Ui, words: &str, size: f32) {
    let below = Shadow { offset: vec2(0.0, 0.055 * size), ..Shadow::glow(0.0, kit::INK) };
    let around = Shadow::glow(0.35 * size, kit::INK.alpha(0.6));
    line(words, big(size)).color(CREAM).shadow(around).shadow(below).show(ui);
}
