//! The controller, drawn large, with a street for a screen: both sticks as they are and as the game takes
//! them, the triggers, every button that is pressed. What is set by a place on a stick or a trigger can be
//! pulled right there; each has a row below, too. `src/screens/pad/Console.tsx` of the web game.

use aim_ui::prelude::*;
use ig_pads::glyphs::{self, Sign, Way, word};
use ig_pads::setup::{DEAD_MOVE, TRIGGER};
use ig_pads::stick::{DEAD, FULL, Limit, curve_at, push};
use ig_pads::{Button, Family, Model, Reading, Setup};

use super::Feel;
use crate::kit::{self, TEXT, words};
use crate::options::rows::cloths;

/// What it is drawn in.
pub const W: f32 = 1100.0;
pub const H: f32 = 384.0;
/// A stick all the way.
const R: f32 = 80.0;
/// Walking has no setting for it.
const WALK_FULL: f64 = 0.92;
/// How far a trigger is pulled: from here, so long.
const BAR_AT: f32 = 88.0;
const BAR: f32 = 172.0;

const WELL: Color = Color::hex(0x1B1024);
const DEAD_EDGE: Color = Color::hex(0xFF8A70);

/// Where things are: the two sticks, the cross and the four buttons.
struct Plan {
    sticks: [Vec2; 2],
    cross: Vec2,
    face: Vec2,
}

fn plan(family: Family) -> Plan {
    let face = vec2(986.0, 130.0);
    if family == Family::PlayStation {
        // Both sticks at the bottom.
        return Plan { sticks: [vec2(220.0, 262.0), vec2(880.0, 262.0)], cross: vec2(114.0, 132.0), face };
    }
    Plan { sticks: [vec2(136.0, 158.0), vec2(880.0, 262.0)], cross: vec2(232.0, 292.0), face }
}

/// What is on the back sticks out at the bottom.
fn backs(model: Model) -> &'static [(Button, f32)] {
    use Button::{P1, P2, P3, P4};
    match model {
        Model::Plain => &[],
        Model::Elite => &[(P4, 196.0), (P3, 282.0), (P1, 768.0), (P2, 854.0)],
        Model::Edge => &[(P3, 196.0), (P1, 282.0), (P2, 768.0), (P4, 854.0)],
        Model::Switch2 => &[(P1, 236.0), (P2, 814.0)],
        Model::Steam => &[(P4, 196.0), (P3, 282.0), (P1, 768.0), (P2, 854.0)],
    }
}

/// What can be pulled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    Dead,
    Full,
    DeadMove,
    Trigger,
    /// The right stick itself, without a controller.
    Thumb,
}

impl Grip {
    fn words(self) -> &'static str {
        match self {
            Grip::Full => "Full speed at",
            Grip::Trigger => "Fires at",
            _ => "Dead zone",
        }
    }

    fn of(self, s: &mut Setup) -> Option<(&mut f64, Limit)> {
        Some(match self {
            Grip::Dead => (&mut s.stick.dead, DEAD),
            Grip::Full => (&mut s.stick.full, FULL),
            Grip::DeadMove => (&mut s.dead_move, DEAD_MOVE),
            Grip::Trigger => (&mut s.trigger, TRIGGER),
            Grip::Thumb => return None,
        })
    }
}

#[derive(Default)]
pub struct Console {
    grip: Option<Grip>,
    /// Where both sticks were in the last moments.
    trails: [Vec<Vec2>; 2],
    was: u32,
    /// The button that was pressed last, and until when it is named.
    said: Option<(Button, f64)>,
}

pub struct Hand {
    pub family: Family,
    pub model: Model,
    /// None: there is none.
    pub reading: Option<Reading>,
}

fn at_grip(p: Vec2, plan: &Plan, s: &Setup, trigger: bool) -> Option<Grip> {
    let in_bar = |x: f32| x > BAR_AT - 10.0 && x < BAR_AT + BAR + 10.0;
    if p.y < 32.0 && (in_bar(p.x) || in_bar(W - p.x)) {
        return trigger.then_some(Grip::Trigger);
    }
    let far = |i: usize| (p - plan.sticks[i]).length();
    let (l, r) = (far(0), far(1));
    if l < R + 12.0 {
        return (l < R * s.dead_move as f32 + 9.0).then_some(Grip::DeadMove);
    }
    if r > R + 12.0 {
        return None;
    }
    Some(match () {
        () if r < R * s.stick.dead as f32 + 9.0 => Grip::Dead,
        () if (r - R * s.stick.full as f32).abs() < 9.0 => Grip::Full,
        () => Grip::Thumb,
    })
}

impl Console {
    /// `id`: of the drawing. `wide`: how wide it stands on the page. Changes what is pulled, and says where the
    /// mouse holds the right stick.
    pub fn view(&mut self, ui: &mut Ui, id: Id, wide: f32, hand: &Hand, feel: &mut Feel, s: &mut Setup) {
        let (k, plan) = (wide / W, plan(hand.family));
        let trigger = hand.model != Model::Switch2;
        let state = ui.peek(id);
        let place = |p: Vec2| p * (1.0 / k);
        let over = ui.pointer_in(id).filter(|_| state.hovered).and_then(|p| at_grip(place(p), &plan, s, trigger));
        if let Some(drag) = state.drag {
            let p = place(drag.pos);
            if drag.began {
                self.grip = at_grip(place(drag.start), &plan, s, trigger);
            }
            if let Some(grip) = self.grip {
                feel.thumb = (grip == Grip::Thumb).then(|| {
                    let d = (p - plan.sticks[1]) * (1.0 / R);
                    let far = d.length().max(1.0);
                    [f64::from(d.x / far), f64::from(d.y / far)]
                });
                let way = match grip {
                    Grip::Trigger => (if p.x < W / 2.0 { p.x - BAR_AT } else { W - BAR_AT - p.x }) / BAR,
                    Grip::DeadMove => (p - plan.sticks[0]).length() / R,
                    _ => (p - plan.sticks[1]).length() / R,
                };
                if let Some((value, limit)) = grip.of(s) {
                    let to = (f64::from(way) / limit.step).round() * limit.step;
                    *value = ((to * 100.0).round() / 100.0).clamp(limit.least, limit.most);
                }
            }
        } else {
            (self.grip, feel.thumb) = (None, None);
        }
        let word_at = self.grip.or(over).filter(|g| *g != Grip::Thumb);
        self.remember(ui.now(), hand, feel, s);

        let cursor = match self.grip.or(over) {
            Some(Grip::Trigger) => Cursor::ResizeX,
            Some(_) => Cursor::Hand,
            None => Cursor::Arrow,
        };
        if state.focused {
            crate::options::rows::says(ig_pads::place::Press::Down("Settings"));
        }
        let el = block().id(id).size(wide, H * k).draggable().quiet_focus().cursor(cursor);
        let trails = &self.trails;
        ui.canvas(el, |p, _| {
            p.transformed(Affine::scale(k, k), |p| {
                // Where one is: its outline lights up, no frame around all of it.
                let rim = if state.focus_visible { cloths().cream } else { cloths().plum[2] };
                behind(p, hand, feel, s, rim, trigger);
                front(p, hand, feel, &plan, rim);
                for i in 0..2 {
                    well(p, i, plan.sticks[i], hand, feel, s, &trails[i]);
                }
                if let Some(grip) = word_at {
                    let value = grip.of(&mut s.clone()).map_or(0.0, |v| *v.0);
                    name_grip(p, grip, value, &plan, s);
                }
            });
        });
    }

    fn remember(&mut self, now: f64, hand: &Hand, feel: &Feel, s: &Setup) {
        let down = feel.down(s);
        let news = down & !self.was;
        self.was = down;
        if let Some(button) = Button::ALL.into_iter().find(|b| news & b.bit() != 0) {
            self.said = Some((button, now + 1.6));
        }
        for (trail, (stick, rest)) in self.trails.iter_mut().zip(feel.sticks.iter().zip(&feel.rest)) {
            trail.push(vec2((stick[0] + rest[0]) as f32, (stick[1] + rest[1]) as f32) * R);
            if trail.len() > 16 {
                trail.remove(0);
            }
        }
        if self.said.is_some_and(|s| now > s.1) || hand.reading.is_none() {
            self.said = None;
        }
    }

    /// Over the street on its screen, in the page's own pixels.
    pub fn words(&self, ui: &mut Ui, hand: &Hand, s: &Setup) {
        let shade = cloths().ink.alpha(0.72);
        if s.stick.assist && s.gyro {
            let el = row().inset(Len::Auto, 8.0, 8.0, Len::Auto).pads(10.0, 6.0, 10.0, 6.0).round(5.0).fill(shade);
            el.inert().show(ui, |ui| _ = line("No aim assist with gyro", TEXT).color(cloths().cream).show(ui));
        }
        if hand.reading.is_none() {
            row().cover().center().inert().show(ui, |ui| {
                let el = row().pads(14.0, 9.0, 14.0, 9.0).round(5.0).fill(cloths().cream);
                el.show(ui, |ui| _ = line("Press any button on your controller", TEXT).color(cloths().ink).show(ui));
            });
        }
        let Some((button, _)) = self.said.filter(|s| s.0 != Button::Home) else { return };
        let does = s.binds.table()[button as usize];
        let whose = (hand.family, hand.model);
        let el = row().inset(8.0, Len::Auto, Len::Auto, 8.0).pads(10.0, 6.0, 10.0, 6.0).gap(8.0).round(5.0);
        el.fill(shade).align(Align::Center).inert().show(ui, |ui| {
            ig_pads::signs::button(ui, Sign::Button(button), whose, 28.0, Way::default());
            let nothing;
            let words = match does {
                Some(does) => does.short(),
                None => {
                    nothing = format!("{}: nothing", word(hand.family, hand.model, button));
                    &nothing
                }
            };
            line(words, kit::CONTROL).color(cloths().cream).show(ui);
        });
    }
}

thread_local! {
    static PATHS: [Path; 4] = [
        // A trigger with its shoulder, the body, its lip, and the cross.
        "M66-2H262q14 0 14 14V120H40V24Q40-2 66-2z",
        "M122 64H978q84 0 98 82l18 126q12 92-62 96-42 2-78-24H146q-36 26-78 24-74-4-62-96l18-126q14-82 98-82z",
        "M122 72H978q84 0 98 82l18 126q12 92-62 96-42 2-78-24H146q-36 26-78 24-74-4-62-96l18-126q14-82 98-82z",
        "M-13-36q0-4 4-4H9q4 0 4 4V-13H36q4 0 4 4V9q0 4-4 4H13V36q0 4-4 4H-9q-4 0-4-4V13H-36q-4 0-4-4V-9q0-4 4-4H-13z",
    ]
    .map(Path::svg);
}

fn rimmed(p: &mut Painter, path: &Path, rim: Color) {
    p.path(path, Vec2::ZERO, Ink::Fill, cloths().plum[1]);
    p.path(path, Vec2::ZERO, Ink::RoundStroke(5.0), rim);
}

fn sign(p: &mut Painter, button: Button, hand: &Hand, feel: &Feel, s: &Setup, r: Rect) {
    let lit = feel.down(s) & button.bit() != 0;
    let there = if hand.reading.is_some() { 1.0 } else { 0.5 };
    let whose = (hand.family, hand.model);
    p.faded(there, |p| glyphs::paint(p, Sign::Button(button), whose, r, Way { lit, edge: false }));
}

/// Behind the body: the triggers, the shoulders, what is on the back.
fn behind(p: &mut Painter, hand: &Hand, feel: &Feel, s: &Setup, rim: Color, trigger: bool) {
    PATHS.with(|[housing, body, lip, _]| {
        let down = feel.down(s);
        let there = if hand.reading.is_some() { 1.0 } else { 0.5 };
        for side in 0..2 {
            let mirror =
                if side == 0 { Affine::IDENTITY } else { Affine::translate(W, 0.0) * Affine::scale(-1.0, 1.0) };
            p.transformed(mirror, |p| {
                rimmed(p, housing, rim);
                p.shape(rect(BAR_AT - 8.0, 5.0, BAR + 16.0, 26.0), Corners::round(8.0), WELL, None);
                let pulled = feel.pulls[side] as f32 * BAR;
                if pulled > 0.5 {
                    p.shape(rect(BAR_AT, 11.0, pulled, 14.0), Corners::round(3.0), kit::YELLOW, None);
                }
                if trigger {
                    let x = BAR_AT + BAR * s.trigger as f32;
                    p.shape(rect(x - 2.5, 3.0, 5.0, 30.0), Corners::round(2.5), cloths().cream, None);
                }
                let shoulder = [Button::Lb, Button::Rb][side];
                let ink = if down & shoulder.bit() != 0 { kit::YELLOW } else { cloths().plum[2].fade(there) };
                p.shape(rect(BAR_AT - 8.0, 36.0, BAR + 16.0, 24.0), Corners::round(8.0), ink, None);
            });
        }
        for (button, x) in backs(hand.model) {
            let ink = if down & button.bit() != 0 { kit::YELLOW } else { cloths().plum[2].fade(there) };
            p.shape(rect(x - 4.0, 330.0, 72.0, 52.0), Corners::round(10.0), ink, None);
        }
        p.path(lip, Vec2::ZERO, Ink::Fill, cloths().plum[2]);
        rimmed(p, body, rim);
        p.shape(rect(311.0, 70.0, 478.0, 276.0), Corners::round(12.0), cloths().plum[2], None);
        let square = |x: f32, y: f32, size: f32| rect(x, y, size, size);
        sign(p, Button::Lt, hand, feel, s, square(44.0, 2.0, 32.0));
        sign(p, Button::Rt, hand, feel, s, square(1024.0, 2.0, 32.0));
        // On their own slab, which lights up instead of them.
        for (button, x) in [(Button::Lb, 157.0), (Button::Rb, 909.0)] {
            let whose = (hand.family, hand.model);
            glyphs::paint(p, Sign::Button(button), whose, square(x, 31.7, 34.0), Way::default());
        }
        for (button, x) in backs(hand.model) {
            let r = square(x + 20.0, 351.0, 24.0);
            glyphs::paint(p, Sign::Button(*button), (hand.family, hand.model), r, Way::default());
        }
    });
}

fn front(p: &mut Painter, hand: &Hand, feel: &Feel, plan: &Plan, _: Color) {
    let s = &feel.setup;
    for (button, x, y) in [
        (Button::View, 276.0, 100.0),
        (Button::Touch, 276.0, 140.0),
        (Button::Menu, 824.0, 100.0),
        (Button::Home, 824.0, 140.0),
    ] {
        // An Elite has no Share.
        if button != Button::Touch || hand.model != Model::Elite {
            sign(p, button, hand, feel, s, rect(x - 15.0, y - 15.0, 30.0, 30.0));
        }
    }
    for (button, x, y) in
        [(Button::Y, 0.0, -36.0), (Button::X, -36.0, 0.0), (Button::B, 36.0, 0.0), (Button::A, 0.0, 36.0)]
    {
        sign(p, button, hand, feel, s, rect(plan.face.x + x - 19.0, plan.face.y + y - 19.0, 38.0, 38.0));
    }
    PATHS.with(|[_, _, _, cross]| p.path(cross, plan.cross, Ink::Fill, cloths().cream));
    let down = feel.down(s);
    for (button, x, y, w, h) in [
        (Button::Up, -13.0, -40.0, 26.0, 27.0),
        (Button::Down, -13.0, 13.0, 26.0, 27.0),
        (Button::Left, -40.0, -13.0, 27.0, 26.0),
        (Button::Right, 13.0, -13.0, 27.0, 26.0),
    ] {
        if down & button.bit() != 0 {
            let r = rect(plan.cross.x + x, plan.cross.y + y, w, h);
            p.shape(r, Corners::round(4.0), kit::YELLOW, None);
        }
    }
}

fn disc(p: &mut Painter, c: Vec2, r: f32, fill: Color, edge: Option<(f32, Color)>) {
    // An edge lies on the line, as a stroke does.
    let wide = edge.map_or(0.0, |e| e.0);
    let r = r + wide / 2.0;
    let border = edge.map(|(width, color)| Border { width, color });
    p.shape(rect(c.x - r, c.y - r, 2.0 * r, 2.0 * r), Corners::round(r), fill, border);
}

/// 9 on and 7 off, all the way round.
fn dashes(p: &mut Painter, c: Vec2, r: f32, width: f32, color: Color) {
    let count = (std::f32::consts::TAU * r / 16.0).round().max(3.0) as usize;
    let step = std::f32::consts::TAU / count as f32;
    for i in 0..count {
        let (a, b) = (i as f32 * step, (i as f32 + 9.0 / 16.0) * step);
        let at = |a: f32| vec2(c.x + a.cos() * r, c.y + a.sin() * r);
        p.line(at(a), at(b), width, color);
    }
}

fn well(p: &mut Painter, i: usize, c: Vec2, hand: &Hand, feel: &Feel, s: &Setup, trail: &[Vec2]) {
    let (dead, full) = if i == 0 { (s.dead_move, WALK_FULL) } else { (s.stick.dead, s.stick.full) };
    disc(p, c + vec2(0.0, 5.0), R + 10.0, cloths().plum[2], None);
    disc(p, c, R + 10.0, WELL, None);
    disc(p, c, R, Color::TRANSPARENT, Some((2.0, cloths().cream.alpha(0.18))));
    let (wide, ink) = if i == 0 { (2.0, cloths().cream.alpha(0.4)) } else { (3.0, kit::YELLOW) };
    dashes(p, c, R * full as f32, wide, ink);
    let small = (R * dead as f32).max(2.5);
    disc(p, c, small, Color::hex(0xD9483A).alpha(0.45), Some((2.5, DEAD_EDGE)));
    if trail.len() > 1 && trail.iter().any(|t| (*t - trail[0]).length() > 0.5) {
        let points: Vec<Vec2> = trail.iter().map(|t| c + *t).collect();
        p.strand(&points, 7.0, kit::YELLOW.alpha(0.35));
    }
    let (stick, rest) = (feel.sticks[i], feel.rest[i]);
    let rest = vec2(rest[0] as f32, rest[1] as f32) * R;
    if rest.length() > 0.015 * R {
        for d in [vec2(5.0, 0.0), vec2(0.0, 5.0)] {
            p.line(c + rest - d, c + rest + d, 2.5, DEAD_EDGE);
        }
    }
    // As it is, and as the game takes it.
    let [x, y] = stick;
    let far = x.hypot(y);
    let k = push(x, y, dead, full);
    let made = if i == 0 { k } else { curve_at(s.stick.curve, k) } / if far > 0.0 { far } else { 1.0 };
    let there = if hand.reading.is_some() { 1.0 } else { 0.5 };
    let taken = c + vec2((x * made) as f32, (y * made) as f32) * R;
    disc(p, taken, 13.0, cloths().cream.fade(there), Some((2.5, cloths().ink.fade(there))));
    let raw = c + vec2(x as f32, y as f32) * R + rest;
    disc(p, raw, 5.0, kit::YELLOW.fade(there), Some((2.0, cloths().ink.fade(there))));
    if feel.down(s) & [Button::Ls, Button::Rs][i].bit() != 0 {
        disc(p, c, R + 6.0, Color::TRANSPARENT, Some((6.0, kit::YELLOW)));
    }
}

/// What it is that one is about to pull, and how far it is.
fn name_grip(p: &mut Painter, grip: Grip, value: f64, plan: &Plan, s: &Setup) {
    let style = words(19.0);
    let text = format!("{} {:.0}%", grip.words(), value * 100.0);
    let wide = p.number_width(&text, style);
    let (x, y) = match grip {
        Grip::Trigger => (292.0, 9.0),
        _ => {
            let c = plan.sticks[usize::from(grip != Grip::DeadMove)];
            let under = if grip == Grip::Full { 34.0 } else { R * value as f32 + 26.0 };
            (c.x - wide / 2.0, c.y + under - 16.0)
        }
    };
    let _ = s;
    for d in [vec2(-2.0, 0.0), vec2(2.0, 0.0), vec2(0.0, -2.0), vec2(0.0, 2.0), vec2(1.5, 1.5), vec2(-1.5, 1.5)] {
        p.number(&text, style, vec2(x, y) + d, cloths().ink);
    }
    p.number(&text, style, vec2(x, y), cloths().cream);
}
