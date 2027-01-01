//! What stands over the replays at the end of a match: who it is about, who is about to fall, and how
//! to go on. `CinematicOverlay` of the web's `replay-cards.tsx`.

use std::borrow::Cow;

use aim_ui::prelude::*;
use ig_replay::finish::{Beat, Part};
use ig_shell::names;

use super::{SLIDE, come, crosshair, left};
use crate::board::{Line, place, team_color};
use crate::kit::{self, BRIGHT, Does, What, big, on_match, words};
use crate::medals::Medal;
use crate::people::{SKINS, head_in, written};
use crate::play::{Game, Showing, Who, team_name};
use crate::settings::Settings;
use crate::show::name;

const PLUM: Color = Color::hex(0x3D2A52);
const INK: Color = Color::hex(0x241630);
const HEAD: f32 = 76.0;
/// Of them fit beside each other.
const HEADS: usize = 6;
const CROSS: Icon = Icon::new(
    "struck",
    r##"<svg viewBox="0 0 40 40" fill="none"><path d="M7 7l26 26M33 7L7 33" stroke="#241630" stroke-width="11"/><path d="M8 8l24 24M32 8L8 32" stroke="#ff4d2e" stroke-width="6"/></svg>"##,
);

/// Kills of one go, as the badge for it has them. A head alone is a smaller one without a word.
fn badge(chain: u32, headshot: bool) -> Option<Medal> {
    match chain {
        0 | 1 => headshot.then_some(Medal::Headshot),
        2 => Some(Medal::DoubleKill),
        3 => Some(Medal::TripleKill),
        4 => Some(Medal::QuadKill),
        5 => Some(Medal::PentaKill),
        6 => Some(Medal::Overload),
        7 => Some(Medal::Meltdown),
        8 => Some(Medal::Blackout),
        _ => Some(Medal::Extinction),
    }
}

fn color_of(game: &Game, who: Who) -> Color {
    let own = Color::hex(SKINS[game.skin(who) % SKINS.len()].1);
    game.side(who).team.map_or(own, team_color)
}

/// `lines`: the board, which knows how everybody looks.
pub fn view(ui: &mut Ui, game: &Game, s: &Showing, lines: &[Line], settings: &Settings) {
    let calm = settings.calm;
    // Seconds into this part.
    let age = (s.total - s.left) as f32;
    if let Some(intro) = s.own.filter(|_| s.part == Part::Intro).map(|o| o.intro()) {
        return name::stamp(ui, game.name_of(s.star), intro.right, age - intro.name);
    }
    let clip = matches!(s.part, Part::Final | Part::Play);
    if clip {
        over_clip(ui, s, settings);
    } else {
        picture(ui, game, s, age, calm);
    }
    let at = kit::room_in_match(ui);
    let away = match s.beat {
        Beat::Leave if s.part != Part::Play && !calm => -460.0 * (1.0 - come(s.left as f32, 0.14)),
        // (After an opening of their own there was none yet.)
        _ if calm || s.part == Part::Play && s.own.is_none() => 0.0,
        _ => -460.0 * (1.0 - come(age - if clip { 0.05 } else { 0.42 }, SLIDE)),
    };
    let foot = col().inset(at.edge, Len::Auto, Len::Auto, 60.0).gap(6.0).align(Align::Start).inert();
    foot.show(ui, |ui| {
        if clip {
            heads(ui, game, (s, lines), age, calm);
        }
        row().gap(16.0).align(Align::End).show(ui, |ui| {
            row().offset(away, 0.0).show(ui, |ui| plate(ui, game, s));
            skip(ui, s);
        });
    });
}

fn over_clip(ui: &mut Ui, s: &Showing, settings: &Settings) {
    ui.canvas(block().cover().inert(), |p, size| {
        let dark = |a: f32| Color::BLACK.alpha(a);
        let (foot, top) = (size.y * 0.26, size.y * 0.24);
        let low = rect(0.0, size.y - foot, size.x, foot);
        p.gradient(low, Corners::SQUARE, 180.0, &[(0.0, dark(0.0)), (1.0, dark(0.34))]);
        p.gradient(rect(0.0, 0.0, size.x, top), Corners::SQUARE, 180.0, &[(0.0, dark(0.26)), (1.0, dark(0.0))]);
        if s.outside {
            return;
        }
        let c = vec2(size.x / 2.0, size.y / 2.0);
        if s.beat != Beat::Leave {
            crosshair(p, c, &settings.crosshair);
        }
        let since = s.since as f32;
        if s.hit > 0 && since < 0.42 {
            let (grow, seen) = (1.0 + 0.4 * (1.0 - come(since, 0.08)), (1.0 - since / 0.42).clamp(0.0, 1.0));
            let ink = if s.headshot { kit::YELLOW } else { BRIGHT };
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0_f32)] {
                let at = |d: f32| vec2(c.x + x * d * grow, c.y + y * d * grow);
                p.line(at(6.6), at(14.2), 2.6, ink.alpha(seen));
            }
        }
    });
    let Some(medal) = badge(s.chain, s.headshot).filter(|_| s.part == Part::Play && s.hit > 0 && s.since < 1.06) else {
        return;
    };
    let since = s.since as f32;
    let size = if medal.small() { 92.0 } else { 148.0 };
    let grow = if settings.calm { 1.0 } else { 1.0 + 1.1 * (1.0 - come(since, 0.12)) };
    let wide = || row().width(pct(100.0)).justify(Justify::Center).inert().opacity(left(since, 1.06));
    wide().at(0.0, 66.0).scale(grow).show(ui, |ui| kit::image(ui, block().size(size, size), medal.badge()));
    if !medal.small() {
        wide().at(0.0, 66.0 + size - 12.0).show(ui, |ui| {
            let (name, style) = kit::name_big(medal.words(), 54.0);
            on_match(&name, style, BRIGHT).show(ui);
        });
    }
}

/// Whoever it is about, with what it is under their name.
fn plate(ui: &mut Ui, game: &Game, s: &Showing) {
    let o = kit::over();
    let side = game.side(s.star).team;
    let name = game.name(s.star);
    let fit = match name.chars().count() {
        16.. => 0.55,
        13.. => 0.64,
        10.. => 0.74,
        8.. => 0.82,
        _ => 0.89,
    };
    let sub = match (s.part, side) {
        (Part::Final, _) => Some("Final kill".to_owned()),
        (Part::Winner, Some(team)) => Some(format!("Best of {}", team_name(team))),
        (Part::Winner, None) => None,
        (Part::Intro, _) => None,
        (Part::Play, _) => Some("Play of the game".to_owned()),
    };
    let el = row().height(108.8).pads(27.0, 0.0, 30.0, 0.0).gap(24.0).round(5.0).fill(o.panel).clip();
    el.align(Align::Center).show(ui, |ui| {
        block().at(0.0, 0.0).size(6.4, 108.8).fill(color_of(game, s.star)).leaf(ui);
        icon(kit::symbols::ROBOT.0[0], 57.6).color(o.text).show(ui);
        col().gap(2.0).show(ui, |ui| {
            let written = game.looks(s.star).map(written).unwrap_or_default();
            let style = names::style(&mut ui.res.text, &name, written.font, words(62.4 * fit).line_height(1.0));
            kit::on_panel(&name, style, written.color.map_or(o.text, |c| o.own(Color::hex(c)))).show(ui);
            if let Some(sub) = &sub {
                kit::on_panel(sub, kit::TEXT, o.dim).show(ui);
            }
        });
    });
}

fn skip(ui: &mut Ui, s: &Showing) {
    let o = kit::over();
    let el = row().height(46.0).pads(14.0, 0.0, 14.0, 0.0).gap(11.0).round(5.0).fill(o.panel).clip();
    el.align(Align::Center).show(ui, |ui| {
        kit::on_panel("Skip", kit::TEXT, o.text).show(ui);
        kit::cap_for(ui, What::Do(Does::Jump), "Space", 28.0);
        let left = (s.left / s.total.max(1e-3)).clamp(0.0, 1.0) as f32;
        block().inset(0.0, Len::Auto, Len::Auto, 0.0).width(pct(100.0 * left)).height(4.0).fill(o.text).leaf(ui);
    });
}

/// Those who are about to be hit, in order. Whoever was is struck out.
fn heads(ui: &mut Ui, game: &Game, (s, lines): (&Showing, &[Line]), age: f32, calm: bool) {
    row().gap(4.0).show(ui, |ui| {
        for (i, who) in s.targets.iter().take(HEADS).enumerate() {
            let hit = i < s.hit;
            let since = if i + 1 == s.hit { s.since as f32 } else { 9.0 };
            let up = if calm { 0.0 } else { (1.0 - come(age - 0.1 - i as f32 * 0.05, 0.16)) * 1.1 * HEAD };
            let shake = match hit && !calm && since < 0.24 {
                true => 6.0 * (1.0 - since / 0.24) * (since * 52.0).cos(),
                false => 0.0,
            };
            row().key(i).size(HEAD, HEAD - 2.0).clip().show(ui, |ui| {
                // Somebody who has left is no longer on the board.
                let left = || Cow::Owned(head_in(game.side(*who).team, game.skin(*who)));
                let here = lines.iter().find(|l| l.who == *who).map(|l| Cow::Borrowed(l.head.as_str()));
                let picture = here.unwrap_or_else(left);
                let dim = if hit { 0.55 } else { 1.0 };
                let el = block().size(HEAD, HEAD - 2.0).offset(shake, up).opacity(dim);
                // All of it, hat included, on the floor of its box.
                ui.canvas(el, |p, size| {
                    let id = p.res.images.get(&picture);
                    let (w, h) = p.res.images.size(id);
                    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
                    let fit = (size.x / w).min(size.y / h);
                    let at = rect((size.x - w * fit) / 2.0, size.y - h * fit, w * fit, h * fit);
                    p.image(id, at, Corners::SQUARE, 1.0);
                });
                if hit {
                    let grow = if calm { 1.0 } else { 1.0 + 1.2 * (1.0 - come(since, 0.1)) };
                    row().at(18.0, 24.0).size(40.0, 40.0).scale(grow).show(ui, |ui| _ = icon(CROSS, 40.0).show(ui));
                }
            });
        }
    });
}

/// The winner, or whose play it is, over the whole window.
fn picture(ui: &mut Ui, game: &Game, s: &Showing, age: f32, calm: bool) {
    let window = ui.window();
    let color = color_of(game, s.star);
    let winner = s.part == Part::Winner;
    let team = game.side(s.star).team.filter(|_| winner);
    // It drops in and stands.
    let drop = if calm { 0.0 } else { -window.y * 1.12 * (1.0 - come(age, 0.2)) };
    block().cover().fill(INK).opacity(come(age, 0.1)).inert().leaf(ui);
    col().cover().offset(0.0, drop).inert().show(ui, |ui| {
        ui.canvas(block().cover(), |p, size| {
            let all = size.to_rect();
            p.fill(all, PLUM.mix(color, 0.42));
            // A pattern of slanted bars, so that it is no plain wall.
            // (One bar in many places: each that is made takes a millisecond.)
            let (wide, slant) = (size.y * 0.16, size.y * 0.4);
            let bar = [vec2(slant, 0.0), vec2(slant + wide, 0.0), vec2(wide, size.y), vec2(0.0, size.y)];
            let bar = Path::polygon(bar);
            for i in 0..(size.x / wide) as i32 + 4 {
                let x = i as f32 * wide * 2.0 - slant;
                p.path(&bar, vec2(x, 0.0), Ink::Fill, Color::WHITE.alpha(0.05));
            }
            let dark = [(0.0, INK.alpha(0.62)), (0.62, INK.alpha(0.0))];
            p.gradient(all, Corners::SQUARE, 90.0, &dark);
        });
        let hex = match team {
            Some(_) => "ff6873".to_owned(),
            None => format!("{:06x}", SKINS[game.skin(s.star) % SKINS.len()].1),
        };
        let name = format!("career/them-{hex}");
        let id = ui.res.images.get(&name);
        let (w, h) = ui.res.images.size(id);
        // To the knees, the head a little below the edge.
        let high = window.y * 1.25;
        let wide = high * w as f32 / h.max(1) as f32;
        let el = block().at(window.x - wide - window.x * 0.05, window.y * 0.07).size(wide, high);
        kit::image(ui, el, &name);
    });
    let lines: Vec<String> = match (winner, team) {
        (true, Some(team)) => vec![team_name(team).into(), "wins".into()],
        (true, None) => vec!["Winner".into()],
        _ => vec!["Play of".into(), "the game".into()],
    };
    let letter = match (lines.len(), team) {
        (1, _) => 250.0,
        (_, Some(_)) => 186.0,
        _ => 212.0,
    };
    let letter = letter * (window.y / 900.0).clamp(0.6, 1.2);
    let at = kit::room_in_match(ui);
    let gone = if s.beat == Beat::Leave { come(s.left as f32, 0.12) } else { 1.0 };
    let el = col().at(at.edge, (window.y / 2.0 - 285.0).max(40.0)).align(Align::Start).inert().opacity(gone);
    el.show(ui, |ui| {
        for (i, words) in lines.iter().enumerate() {
            let t = age - 0.2 - i as f32 * 0.08;
            let grow = if calm { 1.0 } else { 1.0 + 0.5 * (1.0 - come(t, 0.1)) };
            let one = row().key(i).opacity(come(t, 0.1)).scale(grow).height(letter * 0.953);
            one.show(ui, |ui| _ = on_match(words, big(letter), BRIGHT).show(ui));
        }
        if winner {
            let t = age - 0.5;
            let el = row().margin_top(32.0).opacity(come(t, 0.08));
            match team {
                Some(_) => {
                    let (a, b) = game.standing();
                    let score = format!("{} – {}", a.max(b), a.min(b));
                    el.show(ui, |ui| _ = on_match(&score, big(108.0), BRIGHT).show(ui));
                }
                None => {
                    let grow = if calm { 1.0 } else { 1.0 + 1.1 * (1.0 - come(t, 0.1)) };
                    el.scale(grow).show(ui, |ui| place(ui, 1, 190.0, false));
                }
            }
        }
    });
}
