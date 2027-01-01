//! The vote for the next map, large. Heads of those who voted stand on the map they want; ours stands
//! first and hops over when we change our mind. `src/screens/Vote.tsx`, `juice/menu/{hops,winner}.ts`.

use std::collections::HashMap;

use aim_ui::prelude::*;
use ig_shell::kit::{self, LABEL_L, Tone, big, slab, symbols, words};
use ig_shell::{Ask, Cx, mode_sym};
use serde_json::json;

use super::go::mode_word;
use super::{Results, Voter};
use crate::juice::{ease_out, lerp, part, ring};
use crate::known::known;
use crate::parts::{INK, count_on_picture, standing};

const TOP: f32 = 290.0;
const GAP: f32 = 25.0;
const HIGH: f32 = 424.0;
/// The box of a head, and how high the robot in it is: of the others, and ours.
const HEAD: [f32; 2] = [82.0, 57.0];
const MINE: [f32; 2] = [96.0, 75.0];
/// The losers are on their way out, then the winner glides to the middle.
const START: f32 = 0.11;
const GLIDE: f32 = 0.42;
const LARGE: f32 = 1.14;
const COMES: f32 = 0.3;
/// It is there, and heard.
const WINS: f32 = START + GLIDE * 0.8;

/// Where a head stands, where it came from, and when it set off.
#[derive(Clone, Copy)]
struct Hop {
    to: Vec2,
    from: Option<Vec2>,
    at: f64,
    landed: bool,
}

/// The heads remember where they stood.
#[derive(Default)]
pub struct Hops {
    all: HashMap<String, Hop>,
    begun: bool,
}

fn long(h: &Hop) -> f32 {
    match h.from {
        None => COMES,
        // A step closer together is a shuffle, another map is a jump.
        Some(from) => 0.16 + 0.12 * ((h.to - from).length() / 300.0).min(1.0),
    }
}

impl Hops {
    /// Somebody stands here now. What is the way there?
    fn stand(&mut self, who: &str, to: Vec2, cx: &mut Cx, me: bool) -> (Vec2, Vec2, bool) {
        let begun = self.begun;
        let new = Hop { to, from: None, at: if begun { cx.now } else { f64::MIN }, landed: !begun };
        let h = self.all.entry(who.into()).or_insert(new);
        if (h.to - to).length() > 2.0 {
            *h = Hop { to, from: Some(h.to), at: cx.now, landed: false };
        }
        let k = if cx.calm { 1.0 } else { ((cx.now - h.at) as f32 / long(h)).min(1.0) };
        let far = h.from.map_or(1.0, |from| ((h.to - from).length() / 300.0).min(1.0));
        if k > 0.8 && !h.landed {
            h.landed = true;
            if far > 0.3 {
                cx.sound_of("headLand", f32::from(u8::from(me)));
            }
        }
        let one = vec2(1.0, 1.0);
        if k >= 1.0 {
            return (vec2(0.0, 0.0), one, false);
        }
        let Some(from) = h.from else {
            // Up from behind the slab.
            return (vec2(0.0, 96.0 * (1.0 - ease_out(k))), one, true);
        };
        let by = from - h.to;
        let top = 96.0 * (0.12 + 0.6 * far);
        let (off, size) = match k {
            k if k < 0.46 => {
                let u = ease_out(k / 0.46);
                (by * lerp(1.0, 0.5, u) - vec2(0.0, top * u), vec2(lerp(1.06, 0.96, u), lerp(0.88, 1.07, u)))
            }
            k if k < 0.84 => {
                let u = ((k - 0.46) / 0.38).powi(2);
                (by * (0.5 * (1.0 - u)) - vec2(0.0, top * (1.0 - u)), vec2(lerp(0.96, 1.08, u), lerp(1.07, 0.86, u)))
            }
            k => {
                let u = ease_out((k - 0.84) / 0.16);
                (vec2(0.0, 0.0), vec2(lerp(1.08, 1.0, u), lerp(0.86, 1.0, u)))
            }
        };
        (off, size, true)
    }
}

impl Results {
    pub(super) fn vote(&mut self, ui: &mut Ui, cx: &mut Cx, edge: f32) {
        let Some(ballot) = self.ballot().cloned() else { return };
        let winner = self.next.as_ref().map(|n| (n.map.clone(), n.since.map_or(0.0, |s| (cx.now - s) as f32)));
        if winner.is_none() && ui.shortcut(NamedKey::Escape) {
            cx.sound("back");
            self.shut(ui);
            return;
        }
        if let Some(next) =
            self.next.as_mut().filter(|n| !n.heard && (cx.calm || n.since.is_some_and(|s| cx.now - s >= WINS.into())))
        {
            next.heard = true;
            cx.sound("mapWins");
        }
        ui.canvas(block().cover(), |p, size| {
            let stops = [(0.0, 0.72), (0.4, 0.56), (1.0, 0.72)].map(|(at, a)| (at, kit::NIGHT.alpha(a)));
            p.gradient(size.to_rect(), Corners::SQUARE, 180.0, &stops);
        });
        let ends = self.next.as_ref().map_or(ballot.ends_at, |n| n.starts);
        let left = ((ends - cx.clock) / 1000.0).ceil().max(0.0) as u32;
        ui.wake_at(ui.now() + 0.2);
        row().inset(edge, 34.0, edge, Len::Auto).height(98.0).align(Align::End).show(ui, |ui| {
            kit::on_picture("Next map", big(98.0)).show(ui);
            spring(ui);
            count_on_picture(left, big(98.0)).show(ui);
            let said = if left == 1 { "second" } else { "seconds" };
            kit::on_picture(said, LABEL_L).margin_left(10.0).margin_bottom(9.0).show(ui);
        });

        let window = ui.window();
        let wide = (window.x - 2.0 * edge - 2.0 * GAP) / 3.0;
        let modes = self.several();
        let mut wants = None;
        // The winner lies over what is beside it.
        let mut order: Vec<usize> = (0..ballot.maps.len().min(3)).collect();
        if let Some((map, _)) = &winner {
            order.sort_by_key(|i| ballot.maps[*i].0 == *map);
        }
        for i in order {
            let (map, mode) = &ballot.maps[i];
            let mine = self.mine.as_ref() == Some(map);
            let x = edge + i as f32 * (wide + GAP);
            let mut el = block().key(("vote", map)).at(x, TOP).size(wide, HIGH);
            let mut hopped = None;
            match &winner {
                Some((won, t)) if won == map => {
                    let way = (window.x - wide) / 2.0 - x;
                    let (off, size) = glide(if cx.calm { 9.0 } else { *t }, way);
                    el = el.offset(off, 0.0).scale(size);
                    hopped = Some(*t - START - GLIDE * 0.8);
                    ui.keep_animating();
                }
                Some((_, t)) => {
                    let k = if cx.calm { 1.0 } else { part(*t, 0.0, 0.2).clamp(0.0, 1.0) };
                    el = el.opacity(1.0 - k * k).offset(0.0, 60.0 * k * k);
                }
                None => {}
            }
            let voters: Vec<Voter> = self.voters(map);
            el.show(ui, |ui| {
                // Room for five; more stand closer together.
                let step = 82.0_f32.min((434.0 - 100.0) / (voters.len().max(2) - 1) as f32);
                for (at, v) in voters.iter().enumerate().rev() {
                    let [room, high] = if v.me { MINE } else { HEAD };
                    let left = 12.0 + if v.me { -8.0 } else { at as f32 * step };
                    let (mut off, size, moves) = self.hops.stand(&v.id, vec2(x + left, TOP), cx, v.me);
                    if moves {
                        ui.keep_animating();
                    }
                    // Those who wanted the map that won hop.
                    if let Some(t) = hopped.filter(|_| !cx.calm) {
                        off.y += ring(3.0, 0.3, -560.0, t - 0.07 * at as f32).min(0.0);
                    }
                    let el = block().key(&v.id).at(left, -high).size(room, high).offset(off.x, off.y);
                    standing(ui, el.scale_xy(size.x, size.y).pivot(0.5, 1.0), &v.head, high);
                }
                let one = slab("").id(Id::global(("career-vote", i))).chosen(mine);
                let one = one.pads(12.0, 12.0, 12.0, 20.0).size(wide, HIGH);
                let r = one.holding(ui, |ui, mut cloth| {
                    if mine {
                        // In the colour of our own robot.
                        let (face, lip) = (self.color, self.color.mix(INK, 0.34));
                        ui.canvas(block().cover(), |p, size| {
                            p.shape(size.to_rect().translate(vec2(0.0, 7.0)), kit::ROUND, lip, None);
                            p.shape(size.to_rect(), kit::ROUND, face, None);
                        });
                        cloth = kit::cloth(Tone::You);
                        cloth.ink = kit::NIGHT;
                    }
                    col().expand(1.0).height(HIGH - 32.0).align(Align::Stretch).show(ui, |ui| {
                        kit::image(ui, block().height(286.0).rigid(), map);
                        row().expand(1.0).gap(12.0).align(Align::End).pads(6.0, 0.0, 4.0, 0.0).show(ui, |ui| {
                            col().gap(12.0).show(ui, |ui| {
                                line(known().map(map), words(40.0).line_height(1.1)).color(cloth.ink).show(ui);
                                if modes {
                                    row().gap(12.0).show(ui, |ui| {
                                        kit::sym(ui, mode_sym(*mode), 26.0, cloth);
                                        line(mode_word(*mode), words(24.0).line_height(1.1)).color(cloth.ink).show(ui);
                                    });
                                }
                            });
                            spring(ui);
                            let n = ballot.votes(map);
                            if n > 0 {
                                number(n, big(88.0).line_height(0.84)).color(cloth.ink).show(ui);
                            }
                        });
                    });
                });
                if r.clicked && winner.is_none() && !mine {
                    wants = Some(map.clone());
                }
            });
        }
        self.hops.begun = true;
        if let Some(map) = wants {
            cx.ask(Ask::Say(json!({ "type": "vote", "mapId": map })));
            self.mine = Some(map);
            ui.again();
        }
        if winner.is_none() {
            let back = slab("Back").sym(symbols::BACK).inset(edge, Len::Auto, Len::Auto, 24.0);
            if back.show(ui).clicked {
                cx.sound("back");
                self.shut(ui);
            }
        }
        if std::mem::take(&mut self.fresh_vote) {
            ui.focus_quietly(Id::global(("career-vote", 0)));
        }
    }

    fn shut(&mut self, ui: &mut Ui) {
        self.voting = false;
        self.hops = Hops::default();
        ui.focus_quietly(super::go::first());
        ui.again();
    }
}

/// How far the winner is on its way to the middle, and how large.
fn glide(t: f32, way: f32) -> (f32, f32) {
    const EASE: Curve = Curve::Bezier(0.45, 0.0, 0.15, 1.0);
    let k = part(t, START, GLIDE).clamp(0.0, 1.0);
    // It goes a little too large and settles.
    let (on, size) = if k < 0.8 {
        let u = EASE.at(k / 0.8);
        (u, lerp(1.0, LARGE * 1.03, u))
    } else {
        (1.0, lerp(LARGE * 1.03, LARGE, crate::juice::in_out((k - 0.8) / 0.2)))
    };
    (way * on, size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_winner_ends_in_the_middle() {
        assert_eq!((glide(0.0, 459.0), glide(9.0, 459.0)), ((0.0, 1.0), (459.0, LARGE)));
        assert!(glide(WINS, 459.0).1 > LARGE);
    }
}
