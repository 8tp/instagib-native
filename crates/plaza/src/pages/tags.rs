//! How the names over people are drawn: the name in its own font and colour, no box, and a small pointer in
//! the robot's colour. Of two over each other only the nearer one shows.

use aim_ui::prelude::*;
use ig_shell::kit::{BRIGHT, DIM, NIGHT, words};
use ig_shell::names;

use crate::inside::Inside;

/// Of the height of the letters: the small word before a bot's name, the gap after it, the pointer's half
/// width and height, and the dark edge.
const BOT: f32 = 21.0 / 32.0;
const GAP: f32 = 7.0 / 32.0;
const TIP: f32 = 0.42;
const EDGE: f32 = 0.07;

/// Points down at `at`.
fn pointer(w: f32, h: f32) -> Path {
    Path::new().move_to(-w, -h).line_to(w, -h).line_to(0.0, 0.0).close()
}

/// The smallest letters there are, in pixels of the screen: they have to do for whoever is farther away.
const LEAST: f32 = 2.0;

pub fn view(ui: &mut Ui, inside: &mut Inside) {
    let Inside { tags, ground, .. } = inside;
    let Some(lot) = ground.as_ref().map(|g| &g.lot).filter(|_| !tags.spots.is_empty()) else { return };
    let least = LEAST / ui.scale();
    ui.canvas(block().cover(), |p, _| {
        let mut taken: Vec<Rect> = Vec::with_capacity(tags.spots.len());
        for i in 0..tags.spots.len() {
            let spot = tags.spots[i];
            let (tag, letter) = (&tags.all[spot.tag], names::quarters(spot.letter).max(least));
            let style = names::style(&mut p.res.text, &tag.name, tag.font, words(letter));
            let name = p.res.text.shape(&[(&tag.name, style)]);
            let wide = p.res.text.measure(name, f32::INFINITY, 0);
            let bot = tag.bot.then(|| {
                let id = p
                    .res
                    .text
                    .shape(&[("Bot", words(if letter < 7.0 { BOT * letter } else { (BOT * letter).round() }))]);
                (id, p.res.text.measure(id, f32::INFINITY, 0))
            });
            let before = bot.map_or(0.0, |b| b.1.x + GAP * letter);
            let (all, tip) = (before + wide.x, TIP * letter);
            let r = rect(spot.at.x - all / 2.0, spot.at.y - tip * 1.5 - wide.y, all, wide.y);
            if taken.iter().any(|t| overlap(t, &r)) {
                continue;
            }
            let (ink, points) = (tag.ink.unwrap_or(BRIGHT), tag.pointer);
            // With its edge, and with the pointer under it.
            let (soft, k) = (letter * 0.14 + 1.0, (letter / 15.0).min(1.0));
            let side = (all / 2.0 + soft).max(tip + 2.5);
            let whole = Rect::from_edges(spot.at.x - side, r.y - soft, spot.at.x + side, spot.at.y + 2.5);
            let open = tags.open(&spot, whole, lot);
            // Where nothing of it shows but its soft edge, another name has the place.
            if open.iter().any(|o| overlap(o, &r)) {
                taken.push(r);
            }
            let draw = |p: &mut Painter| {
                let edge = Shadow { spread: letter * EDGE, ..Shadow::glow(0.0, NIGHT) };
                let mut say = |id, r, ink| {
                    p.text_shadow(id, r, 0.0, 0, edge);
                    p.shaped_text(id, r, 0.0, 0, &[ink]);
                };
                say(name, rect(r.x + before, r.y, wide.x, wide.y), ink);
                if let Some((id, size)) = bot {
                    // On the same line as the name.
                    say(id, rect(r.x, r.y + (wide.y - size.y) * 0.76, size.x, size.y), DIM);
                }
                let (w, h) = (tip, tip * 1.2);
                p.path(&pointer(w + 2.5 * k, h + 3.5 * k), spot.at + vec2(0.0, 2.0 * k), Ink::Fill, NIGHT);
                p.path(&pointer(w, h), spot.at, Ink::Fill, points);
            };
            match open {
                [one] if *one == whole => draw(p),
                parts => parts.iter().for_each(|part| p.clipped(*part, Corners::SQUARE, draw)),
            }
        }
    });
}

fn overlap(a: &Rect, b: &Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}
