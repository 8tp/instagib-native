//! The names over people. They lie on the picture and not in it, so what stands in front of one is cut
//! out of it here: [`super::cover`].

use aim_ui::prelude::*;
use ig_sim::Aabb;
use ig_sim::constants::PLAYER_HEIGHT;
use ig_sim::spawns::body_in_sight;

use super::cover::Cover;
use super::{Camera, MATE, Seen, triangle};
use crate::board::team_color;
use crate::kit::{BRIGHT, DIM, NIGHT, words};
use crate::people::{SKINS, Written, written};
use crate::play::{Game, Who};
use ig_shell::names::quarters;

/// Metres: over the head, the letters' own height, and who is near.
const ABOVE: f64 = 0.24;
const LETTER: f32 = 0.22;
const NEAR: f64 = 15.0;
/// Of the picture's height: close by the letters stop growing, so that they never cover who stands there.
const MOST: f32 = 19.0 / 810.0;
/// Pixels of the screen.
const LEAST: f32 = 2.0;
/// More names are never over anybody at once.
const PEOPLE: usize = 32;
/// Half as wide, from and to which height: what of a body hides a name behind it.
const BODY: [[f64; 3]; 2] = [[0.24, 0.0, 1.42], [0.14, 1.42, 1.74]];

struct Tag {
    who: Who,
    deep: f32,
    at: Vec2,
    letter: f32,
    color: Color,
    written: Written,
}

pub struct Names {
    tags: Vec<Tag>,
    bodies: Vec<(Who, Aabb)>,
    taken: Vec<Rect>,
    cover: Cover,
}

impl Default for Names {
    /// With room for everybody: nothing is fetched from the heap in the middle of a match.
    fn default() -> Names {
        let (tags, bodies) = (Vec::with_capacity(PEOPLE), Vec::with_capacity(2 * PEOPLE));
        Names { tags, bodies, taken: Vec::with_capacity(PEOPLE), cover: Cover::default() }
    }
}

impl Names {
    /// Over those of `who`. Of two over each other only the nearer one shows.
    pub fn view(&mut self, ui: &mut Ui, game: &Game, seen: &Seen, who: &[Who]) {
        let (size, camera) = (ui.window(), Camera::new(&seen.view));
        let (names, near) = (seen.settings.names, seen.settings.hud.near);
        let eye = game.eye();
        let Names { tags, bodies, taken, cover } = self;
        tags.clear();
        bodies.clear();
        taken.clear();
        for p in game.people().iter().filter(|p| who.contains(&p.who)) {
            let tip = [p.feet[0], p.feet[1] + PLAYER_HEIGHT + ABOVE, p.feet[2]];
            let [x, y, deep] = camera.sees(tip);
            let far = (0..3).map(|i| (p.feet[i] - camera.eye[i]).powi(2)).sum::<f64>().sqrt();
            // Our own team's always show.
            if deep < 0.5 || !(game.side(p.who).mate || names && (!near || far < NEAR)) {
                continue;
            }
            let k = size.y / 2.0 / camera.half / deep;
            let at = vec2(size.x / 2.0 + x * k, size.y / 2.0 - y * k);
            if at.x < 0.0 || at.x > size.x {
                continue;
            }
            // It hangs in the world: how large the HUD is has no say in who can be told from how far, and the
            // smallest letters there are have to do for the rest.
            let letter = (LETTER * k).min(MOST * size.y).max(LEAST / ui.scale());
            let letter = if letter < 7.0 { quarters(letter).max(LEAST / ui.scale()) } else { letter.round() };
            // Those we saw a moment ago may be behind a wall by now, and no end of their name is to say so.
            if !game.side(p.who).mate && !body_in_sight(eye, p.feet, &game.world.walls) {
                continue;
            }
            let written = game.looks(p.who).map(written).unwrap_or_default();
            let own = Color::hex(written.pointer.unwrap_or(SKINS[p.skin % SKINS.len()].1));
            let color = game.side(p.who).team.map_or(own, team_color);
            tags.push(Tag { who: p.who, deep, at, letter, color, written });
        }
        if tags.is_empty() {
            return;
        }
        tags.sort_unstable_by(|a, b| a.deep.total_cmp(&b.deep));
        for p in game.people() {
            let [x, y, z] = p.feet;
            let part = |[r, from, to]: [f64; 3]| Aabb::from_six([x - r, y + from, z - r, x + r, y + to, z + r]);
            bodies.extend(BODY.map(|b| (p.who, part(b))));
        }
        ui.canvas(block().cover().inert(), |p, _| {
            for Tag { who, deep, at, letter, color, written } in tags.iter() {
                let (name, side) = (game.name_of(*who), game.side(*who));
                let k = letter / 32.0;
                let mut id = p.res.text.shape(&[(name, words(*letter))]);
                let mut wide = p.res.text.measure(id, f32::INFINITY, 0);
                if let Some(font) = written.font {
                    let theirs = font.style(&mut p.res.text, name, words(*letter));
                    id = p.res.text.shape(&[(name, theirs)]);
                    wide.x = p.res.text.measure(id, f32::INFINITY, 0).x;
                }
                let bot = side.bot.then(|| {
                    let id = p.res.text.shape(&[("Bot", words((21.0 * k).round()))]);
                    (id, p.res.text.measure(id, f32::INFINITY, 0))
                });
                let mark = if side.mate { 27.0 * k } else { 0.0 };
                let word = bot.map_or(0.0, |b| b.1.x + 7.0 * k);
                let all = mark + word + wide.x;
                let tip = letter * 0.42;
                let r = rect(at.x - all / 2.0, at.y - tip * 1.5 - wide.y, all, wide.y);
                if taken.iter().any(|t| overlap(t, &r)) {
                    continue;
                }
                let edge = Shadow { spread: letter * 0.07, ..Shadow::glow(0.0, NIGHT) };
                // With its edge, and with the pointer under it.
                let soft = letter * 0.14 + 1.0;
                let (left, right) = ((at.x - tip - 2.0).min(r.x - soft), (at.x + tip + 2.0).max(r.right() + soft));
                let whole = Rect::from_edges(left, r.y - soft, right, at.y + 2.2);
                let others = bodies.iter().filter(|b| b.0 != *who).map(|b| &b.1);
                let solid = game.world.walls.iter().chain(&game.world.sheets).chain(others);
                let open = cover.open((&camera, size), (whole, *deep), solid);
                if open.is_empty() {
                    continue;
                }
                // Where nothing of it shows but its soft edge, another name has the place.
                if open.iter().any(|o| overlap(o, &r)) {
                    taken.push(r);
                }
                let draw = |p: &mut Painter| {
                    let said = rect(r.x + mark + word, r.y, wide.x, wide.y);
                    p.text_shadow(id, said, 0.0, 0, edge);
                    let ink = written.color.map_or(BRIGHT, Color::hex);
                    p.shaped_text(id, said, 0.0, 0, &[if side.team.is_some() { *color } else { ink }]);
                    if let Some((id, size)) = bot {
                        // On the same line as the name.
                        let r = rect(r.x + mark, r.y + (wide.y - size.y) * 0.76, size.x, size.y);
                        p.text_shadow(id, r, 0.0, 0, edge);
                        p.shaped_text(id, r, 0.0, 0, &[DIM]);
                    }
                    if side.mate {
                        let shield = rect(r.x, r.y + (wide.y - 22.5 * k) / 2.0, 22.5 * k, 22.5 * k);
                        let (grow, wider) = (2.0 * k + 0.5, 4.0 * k + 1.0);
                        p.icon(MATE, rect(shield.x - grow, shield.y - grow, shield.w + wider, shield.h + wider), NIGHT);
                        p.icon(MATE, shield, *color);
                    }
                    // Points at the head, in the colour of the robot.
                    for (grow, ink) in [((letter * 0.1).min(1.5), NIGHT), (0.0, *color)] {
                        let (w, y) = (tip + grow, at.y - tip);
                        let low = vec2(at.x, y + tip + grow * 1.4);
                        triangle(p, [vec2(at.x - w, y - grow), vec2(at.x + w, y - grow), low], ink);
                    }
                };
                match open {
                    [one] if *one == whole => draw(p),
                    parts => parts.iter().for_each(|part| p.clipped(*part, Corners::SQUARE, draw)),
                }
            }
        });
    }
}

fn overlap(a: &Rect, b: &Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}
