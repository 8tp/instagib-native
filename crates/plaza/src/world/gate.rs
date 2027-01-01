//! The board at the gate: the last large wins of the games hall, or, without them, who plays where; and if
//! there is nothing to say, the name of the place. A cinema's letter board: a title and five lines, always
//! in the same places. `hub/board.ts`.

use std::rc::Rc;

use aim_ui::prelude::*;
use ig_render::plaza::{Flat, How, Sheet};
use ig_shell::kit::words;

use super::paper::{GATE, Paper, What, big, cut, written};
use super::space::{Pen, Wall};
use crate::corner::Corner;
use crate::here::Here;
use crate::tables::tables;
use crate::wire::{Board, Last};
use crate::words::number;

const WIDE: f32 = 1024.0;
const TITLE: f32 = 128.0;
const SIDE: f32 = 40.0;
/// Where the second column begins.
const GAME: f32 = 424.0;
const RED: Color = Color::hex(0xC23A26);
const DARK: Color = Color::hex(0x5A1F1A);
const CREAM: Color = Color::hex(0xECD3A6);
const RAIL: Color = Color::hex(0xC9AB7C);
const INK: Color = Color::hex(0x2A1630);

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    left: String,
    middle: String,
    right: String,
    star: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    title: String,
    lines: Vec<Line>,
}

fn called<'a>(names: &'a std::collections::HashMap<String, String>, id: &'a str) -> &'a str {
    names.get(id).map_or(id, String::as_str)
}

pub fn face_of(last: &[Last], now: Option<&Board>) -> Face {
    let (t, rows) = (tables(), tables().corner.last_rows);
    if !last.is_empty() {
        let line = |w: &Last| Line {
            left: w.name.clone(),
            middle: called(&t.called.games, &w.game).into(),
            right: number(w.coins),
            star: w.jackpot,
        };
        return Face { title: "BIG WINS".into(), lines: last.iter().take(rows).map(line).collect() };
    }
    let mut rooms: Vec<_> =
        now.map_or(&[][..], |n| &n.rooms).iter().map(|r| (r.players.len() as u32 + r.more, r)).collect();
    if rooms.is_empty() {
        return Face { title: t.name.to_uppercase(), lines: Vec::new() };
    }
    rooms.sort_by_key(|(people, _)| std::cmp::Reverse(*people));
    let line = |(people, r): &(u32, &crate::wire::Room)| Line {
        left: called(&t.called.modes, if r.ranked { "ranked" } else { &r.mode }).into(),
        middle: called(&t.called.maps, &r.map_id).into(),
        right: people.to_string(),
        star: false,
    };
    Face { title: "NOW PLAYING".into(), lines: rooms.iter().take(rows).map(line).collect() }
}

/// What it says now, made again only when there is news.
#[derive(Default)]
pub struct Gate {
    turns: Option<(u32, u32, bool)>,
    face: Option<Rc<Face>>,
}

impl Gate {
    /// `open`: the games hall is.
    pub fn step(&mut self, corner: &Corner, open: bool, here: &Here, paper: &mut Paper, out: &mut Vec<Flat>) {
        let turns = (corner.turn, here.turn, open);
        if self.turns.replace(turns) != Some(turns) {
            let face = face_of(if open { &corner.last } else { &[] }, here.board.as_ref());
            if self.face.as_deref() != Some(&face) {
                self.face = Some(Rc::new(face));
            }
        }
        let Some(face) = &self.face else { return };
        let s = &tables().places.board;
        let size = [WIDE, (f64::from(WIDE) * s.h / s.w).round() as f32];
        let on = rect(0.0, 0.0, size[0], size[1]);
        paper.put(GATE, 0, on, size, What::Face(face.clone()));
        // A little before its frame.
        let four = Wall::of(s).quad([0.0; 2], [s.w as f32, s.h as f32], 0.012);
        let pen = Pen { sheet: Sheet::Page(GATE), how: How::Cut, order: 0 };
        pen.quad(out, four, cut(on, size, 0.0), [1.0; 4]);
    }
}

pub fn paint(p: &mut Painter, face: &Face, at: Rect, k: f32) {
    let on = |x: f32, y: f32, w: f32, h: f32| rect(at.x + x * k, at.y + y * k, w * k, h * k);
    let high = at.h / k;
    p.fill(at, CREAM);
    let alone = face.lines.is_empty();
    let (size, apart, y) = if alone { (190.0, 26.0, high / 2.0) } else { (96.0, 12.0, TITLE / 2.0) };
    let style = TextStyle { tracking: apart / size, ..big(size * k) };
    for (d, color) in [(4.0, DARK), (0.0, RED)] {
        let to = on(WIDE / 2.0 + apart / 2.0 + d, y + 8.0 + d, 0.0, 0.0);
        written(p, &face.title, style, [to.x, to.y, 0.0], f32::INFINITY, 0.5, color);
    }
    if alone {
        return;
    }
    let (rows, style) = (tables().corner.last_rows, words(62.0 * k));
    let row = (high - TITLE - 14.0) / rows as f32;
    for i in 0..rows {
        let y = TITLE + (i as f32 + 0.5) * row;
        p.fill(on(SIDE - 16.0, y + row / 2.0 - 5.0, WIDE - 2.0 * SIDE + 32.0, 4.0), RAIL);
        let Some(line) = face.lines.get(i) else { continue };
        let mut write = |text: &str, x: f32, most: f32, side: f32, ink: Color| {
            let to = on(x, y, 0.0, 0.0);
            written(p, text, style, [to.x, to.y, 0.0], most * k, side, ink) / k
        };
        write(&line.left, SIDE, GAME - SIDE - 24.0, 0.0, INK);
        write(&line.middle, GAME, 330.0, 0.0, INK);
        let wide = write(&line.right, WIDE - SIDE, 160.0, 1.0, RED);
        if line.star {
            let to = on(WIDE - SIDE - wide - 30.0, y - 4.0, 0.0, 0.0);
            let star = Path::polygon((0..10).map(|n| {
                let (a, r) = (n as f32 * std::f32::consts::PI / 5.0, if n % 2 == 1 { 9.0 } else { 20.0 });
                vec2(a.sin(), -a.cos()) * (r * k)
            }));
            p.path(&star, vec2(to.x, to.y), Ink::Fill, RED);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_who_has_won_or_who_plays_or_where_we_are() {
        assert_eq!(face_of(&[], None), Face { title: "DRIVE-IN".into(), lines: vec![] });
        // As the server says it.
        let now: Board = serde_json::from_value(serde_json::json!({
            "online": 9, "here": 2, "searching": 0, "rooms": [
                {"id": "a", "mode": "ffa", "mapId": "deepend", "players": ["pal"], "more": 0, "bots": 3, "seats": 8, "ranked": false, "join": true},
                {"id": "b", "mode": "duel", "mapId": "library", "players": ["x", "y"], "more": 1, "bots": 0, "seats": 2, "ranked": true, "join": false},
            ],
        }))
        .unwrap();
        let said =
            |f: &Face| f.lines.iter().map(|l| format!("{} | {} | {}", l.left, l.middle, l.right)).collect::<Vec<_>>();
        let face = face_of(&[], Some(&now));
        assert_eq!(said(&face), ["Ranked | Overdue | 3", "Free for all | Deep End | 1"]);
        let won = Last { name: "pal".into(), game: "double".into(), coins: 12_500, jackpot: true };
        let face = face_of(&[won], Some(&now));
        assert_eq!((face.title.as_str(), said(&face)), ("BIG WINS", vec!["pal | The Late Show | 12,500".into()]));
    }
}
