//! How the rating moved: beside the row, before the coins. One of the first matches says which one it
//! was, and the last of those shows the rank. `playRated` in `src/screens/results/play.ts`.

use aim_ui::prelude::*;
use ig_items::count;
use ig_shell::Cx;
use ig_shell::kit::{CREAM, YELLOW, big, words};

use super::gains::{Placing, Rated, in_rank};
use super::pays::place;
use super::track;
use crate::art::RANK_HALVES;
use crate::juice::{
    self, Air, Burst, CHIPS, Cues, LAND_HIT, Pose, SPARKS, bump, ease_out, land_in, lerp, part, pop_in, slide_in,
};
use crate::known::{Rank, known};
use crate::parts::{INK, tag};

const WIDE: f32 = 330.0;
const DOWN: Color = Color::hex(0xFFA996);
const LESS: Color = Color::hex(0xE9674F);
const DROP: f32 = 0.42;

#[derive(Clone, Copy, PartialEq)]
enum Cue {
    Pip,
    /// A rank comes down.
    Lands,
    /// The number begins to run, and it stands.
    Runs,
    Ran,
    /// One rank down.
    Fell,
}

/// The number runs within one rank.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Run {
    at: f32,
    long: f32,
    from: f64,
    to: f64,
    rank: &'static Rank,
}

pub struct Moved {
    rated: Rated,
    begun: f64,
    cues: Cues<Cue>,
    runs: Vec<Run>,
    /// When the pip falls, when a rank comes down, when the lower one is only shown, and when what
    /// stands under the first rank of all comes.
    pip: f32,
    lands: f32,
    falls: f32,
    rest: f32,
    running: bool,
    pub end: f32,
}

/// What stands here before the last of the first matches: no rating yet.
fn hidden(placement: Option<Placing>) -> bool {
    placement.is_some_and(|p| p.n < p.of)
}

impl Moved {
    pub fn new(rated: Rated, now: f64) -> Moved {
        let mut m = Moved {
            begun: now,
            cues: Cues::new(Vec::new()),
            runs: Vec::new(),
            pip: f32::MAX,
            lands: f32::MAX,
            falls: f32::MAX,
            rest: 0.0,
            running: false,
            end: 0.0,
            rated: rated.clone(),
        };
        let Rated::By { from, to, placement, .. } = rated else { return m };
        let mut cues = Vec::new();
        let mut t = 0.2;
        if placement.is_some_and(|p| p.n > 0) {
            m.pip = t;
            cues.push((t + 0.2, Cue::Pip));
            t += 0.45;
        }
        let (was, is) = (known().rank(from), known().rank(to));
        let mut land = |t: &mut f32, cues: &mut Vec<_>| {
            m.lands = *t;
            cues.push((*t + DROP * LAND_HIT, Cue::Lands));
            *t += DROP;
        };
        let mut runs = Vec::new();
        let mut run = |t: &mut f32, cues: &mut Vec<_>, from: f64, to: f64, rank, long: f32| {
            runs.push(Run { at: *t, long, from, to, rank });
            cues.extend([(*t, Cue::Runs), (*t + long, Cue::Ran)]);
            *t += long;
        };
        if placement.is_some() && !hidden(placement) {
            land(&mut t, &mut cues);
            m.rest = t;
            t += 0.2;
        } else if placement.is_none() {
            t += 0.3;
            if was == is {
                if from != to {
                    run(&mut t, &mut cues, from, to, is, 0.7);
                }
            } else {
                // The bar ends where the rank does, and begins again in the other.
                let up = to > from;
                let edge = if up { is.min } else { was.min };
                run(&mut t, &mut cues, from, edge, was, 0.45);
                if up {
                    land(&mut t, &mut cues);
                } else {
                    // Up is a moment; down is only said.
                    cues.push((t, Cue::Fell));
                    m.falls = t;
                    t += 0.24;
                }
                run(&mut t, &mut cues, edge, to, is, 0.4);
            }
        }
        m.runs = runs;
        m.cues = Cues::new(cues);
        m.end = t + 0.1;
        m
    }

    pub fn time(&self, cx: &Cx) -> f32 {
        if cx.calm { f32::MAX } else { (cx.now - self.begun) as f32 }
    }

    /// The rating, its rank, and the two ends of the bar: what stays, and what came or went.
    fn now(&self, t: f32, from: f64, to: f64) -> (f64, &'static Rank, f32, f32) {
        let up = to >= from;
        let Some(i) = self.runs.iter().rposition(|r| t >= r.at) else {
            let rating = if self.runs.is_empty() { to } else { from };
            let rank = known().rank(rating);
            let at = in_rank(rating, rank);
            return (rating, rank, at, at);
        };
        let r = self.runs[i];
        // The next rank is there as soon as this one is done with.
        let rank = self.runs.get(i + 1).filter(|_| t >= r.at + r.long).map_or(r.rank, |n| n.rank);
        if rank != r.rank {
            let at = in_rank(r.to, rank);
            return (r.to, rank, at, at);
        }
        let k = ease_out(part(t, r.at, r.long));
        let (a, b) = (in_rank(r.from, rank), in_rank(r.to, rank));
        (r.from + (r.to - r.from) * f64::from(k), rank, if up { a } else { b }, lerp(a, b, k))
    }

    fn act(&mut self, ui: &mut Ui, cx: &mut Cx, air: &mut Air, t: f32) {
        let Rated::By { from, to, placement, .. } = self.rated else { return };
        while let Some(cue) = self.cues.due(t) {
            match cue {
                Cue::Pip => {
                    let last = !hidden(placement);
                    cx.sound_of(if last { "pipFull" } else { "pip" }, placement.map_or(0.0, |p| p.n as f32 - 1.0));
                    if let Some(r) = ui.rect_of(place("rank-pip")) {
                        let (n, fast) = if last { (16, 420.0) } else { (5, 220.0) };
                        let sparks = Burst {
                            n,
                            speed: [100.0, fast],
                            life: [0.16, 0.36],
                            size: [1.8, 3.0],
                            drag: 4.0,
                            ..SPARKS
                        };
                        air.burst(sparks, r.center(), &[YELLOW, Color::hex(0xFFF3D6)], cx);
                    }
                }
                Cue::Lands => {
                    cx.sound("levelUp");
                    if let Some(r) = ui.rect_of(place("rank")) {
                        let chips = Burst { n: 18, speed: [140.0, 440.0], life: [0.35, 0.7], ..CHIPS };
                        air.burst(chips, r.center(), &[known().rank(to).color(), CREAM, YELLOW], cx);
                    }
                }
                Cue::Runs => self.running = true,
                Cue::Ran => {
                    self.running = false;
                    cx.sound("xpFill-");
                }
                Cue::Fell => cx.sound_of("blockStop", 0.0),
            }
        }
        if self.running
            && let Some(r) = self.runs.iter().rev().find(|r| t >= r.at)
        {
            let k = ease_out(part(t, r.at, r.long));
            cx.sound_of("xpFill+", if to >= from { k } else { 1.0 - k });
        }
    }

    /// `worth`: what the same two once more would count, where the rematch is offered.
    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, air: &mut Air, edge: f32, again: &str) {
        let t = self.time(cx);
        self.act(ui, cx, air, t);
        if t < self.end + 1.0 {
            ui.keep_animating();
        }
        let all = col().inset(Len::Auto, 196.0, edge, Len::Auto).width(WIDE).gap(9.0).align(Align::Start);
        let (from, to, placement, worth) = match self.rated {
            Rated::Not(why) => {
                all.show(ui, |ui| _ = large(why, 52.0).show(ui));
                return;
            }
            Rated::By { from, to, placement, worth } => (from, to, placement, worth),
        };
        slide_in(part(t, 0.0, 0.2), vec2(0.0, -14.0)).on(all).show(ui, |ui| {
            if let Some(p) = placement {
                self.placing(ui, t, p);
            }
            if !hidden(placement) {
                self.rating(ui, t, from, to, placement.is_some());
            }
            let less = if worth.is_empty() { again } else { worth };
            if !less.is_empty() {
                tag(ui, less, words(20.0), CREAM, WIDE);
            }
        });
    }

    fn placing(&self, ui: &mut Ui, t: f32, p: Placing) {
        col().gap(12.0).pads(0.0, 0.0, 0.0, 14.0).align(Align::Start).show(ui, |ui| {
            large(&format!("Placement {} of {}", p.n, p.of), 52.0).show(ui);
            let fell = t - self.pip - 0.2;
            let knocked = if p.n >= p.of { juice::knock(120.0, fell) } else { 0.0 };
            row().gap(8.2).offset(0.0, knocked).show(ui, |ui| {
                for i in 0..p.of.min(20) {
                    let mine = i + 1 == p.n;
                    let on = i < p.n && (!mine || t >= self.pip);
                    let mut el = block().key(i).size(40.0, 40.0).rigid();
                    if mine {
                        let k = part(t, self.pip, 0.2);
                        el = el.id(place("rank-pip"));
                        el = if (0.0..1.0).contains(&k) {
                            el.offset(0.0, -22.0 * (1.0 - k * k))
                                .scale_xy(1.0, 1.5 - 0.5 * k)
                                .opacity((k * 3.0).min(1.0))
                        } else {
                            el.offset(0.0, juice::hop(9.0, fell)).scale(1.0 + bump(1.1, fell))
                        };
                    }
                    let colors = if on { [YELLOW, CREAM] } else { [INK.alpha(0.55), CREAM.alpha(0.42)] };
                    ui.canvas(el, |p, size| halves(p, size.to_rect(), colors));
                }
            });
        });
    }

    fn rating(&self, ui: &mut Ui, t: f32, from: f64, to: f64, first: bool) {
        let (rating, rank, stays, moves) = self.now(t, from, to);
        let by = (to - from).round() as i64;
        // A rank that is reached comes down, and its name after it.
        let (sym, name) = match self.lands {
            f32::MAX => (juice::HERE, juice::HERE),
            at if t < at && !first => (juice::HERE, juice::HERE),
            at => (land_in(part(t, at, DROP), 2.1), pop_in(part(t, at + 0.12, 0.24))),
        };
        let fell = if t >= self.falls { pop_in(part(t, self.falls, 0.24)) } else { juice::HERE };
        fell.on(row().height(53.0).gap(10.0)).show(ui, |ui| {
            let color = rank.color();
            let el = sym.on(block().id(place("rank")).size(53.0, 53.0));
            ui.canvas(el, |p, size| halves(p, size.to_rect(), [color.mix(Color::WHITE, 0.45), color]));
            name.on(row().pivot(0.0, 0.5)).show(ui, |ui| large(&rank.name, 46.0).show(ui));
        });
        let rest = |el: El| if first { slide_in(part(t, self.rest, 0.2), vec2(0.0, 10.0)).on(el) } else { el };
        rest(row().height(87.0).gap(18.4).align(Align::End)).show(ui, |ui| {
            let many = number(count(rating.round().max(0.0) as u64), big(92.0))
                .color(CREAM)
                .shadow(Shadow::glow(32.0, INK.alpha(0.6)));
            many.shadow(Shadow { offset: vec2(0.0, 5.0), ..Shadow::glow(0.0, INK) }).show(ui);
            if !first && by != 0 {
                let said = if by < 0 { format!("−{}", -by) } else { format!("+{by}") };
                let pose: Pose = pop_in(part(t, 0.2, 0.24));
                let el = pose.on(row().pivot(0.0, 0.7)).margin_bottom(7.0);
                let color = if by < 0 { DOWN } else { YELLOW };
                el.show(ui, |ui| tag(ui, &said, big(47.8).line_height(1.0), color, WIDE));
            }
        });
        let more = if by < 0 { LESS } else { YELLOW };
        ui.canvas(rest(block().size(WIDE, 12.0).margin_top(6.0)), |p, size| {
            track(p, size.to_rect(), stays, moves, more)
        });
        let next = known().next_rank(rank.min);
        rest(row().width(WIDE).justify(Justify::End).height(22.0)).show(ui, |ui| {
            if let Some(n) = next {
                tag(ui, &format!("{} {}", n.name, count(n.min as u64)), words(20.0), CREAM, WIDE);
            }
        });
    }
}

/// A rank, its upper half in the first of the colours.
fn halves(p: &mut Painter, at: Rect, colors: [Color; 2]) {
    for (art, color) in RANK_HALVES.into_iter().zip(colors) {
        p.icon(art, at, color);
    }
}

/// The big face on the scene.
fn large(s: &str, size: f32) -> Text<'_> {
    let below = Shadow { offset: vec2(0.0, 0.055 * size), ..Shadow::glow(0.0, INK) };
    line(s, big(size).line_height(1.0)).color(CREAM).shadow(Shadow::glow(0.35 * size, INK.alpha(0.6))).shadow(below)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(from: f64, to: f64, placement: Option<Placing>) -> Moved {
        Moved::new(Rated::By { from, to, placement, worth: "" }, 0.0)
    }

    #[test]
    fn into_the_next_rank_the_bar_ends_and_begins_again() {
        let m = moved(1390.0, 1410.0, None);
        assert_eq!(m.runs.len(), 2);
        let (rating, rank, stays, moves) = m.now(0.0, 1390.0, 1410.0);
        assert_eq!((rating, rank.name.as_str(), stays == moves), (1390.0, "Gold", true));
        // Between the two it is exactly the edge, empty, in the new rank.
        let between = m.runs[0].at + m.runs[0].long;
        let (rating, rank, stays, _) = m.now(between, 1390.0, 1410.0);
        assert_eq!((rating, rank.name.as_str(), stays), (1400.0, "Platinum", 0.0));
        let (rating, rank, stays, moves) = m.now(99.0, 1390.0, 1410.0);
        assert_eq!((rating, rank.name.as_str(), stays), (1410.0, "Platinum", 0.0));
        assert!(moves > 0.0);
    }

    #[test]
    fn down_shows_what_is_gone() {
        let m = moved(1300.0, 1280.0, None);
        let half = m.runs[0].at + 0.1;
        let (rating, _, stays, moves) = m.now(half, 1300.0, 1280.0);
        assert!(rating < 1300.0 && rating > 1280.0 && moves > stays);
        // Nothing to run: it says what it is.
        assert_eq!(moved(1300.0, 1300.0, None).now(0.0, 1300.0, 1300.0).0, 1300.0);
    }

    #[test]
    fn the_last_of_the_first_matches_shows_the_rank() {
        assert!(moved(1000.0, 1032.0, Some(Placing { n: 3, of: 5 })).lands == f32::MAX);
        let m = moved(1160.0, 1232.0, Some(Placing { n: 5, of: 5 }));
        assert!(m.lands > m.pip && m.rest > m.lands && m.now(0.0, 1160.0, 1232.0).0 == 1232.0);
    }
}
