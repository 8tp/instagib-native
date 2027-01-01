//! A slab that has to be held, with the mouse, Enter or Space. It fills up; let go and it runs back.
//! `screens/plaza/Hold.tsx`. And the plate under this and the other large slabs of these windows.

use aim_ui::prelude::*;
use ig_shell::kit::{self, Tone, place};

use super::bits::ring;
use super::known::{INK, PAPER_LIP, SHADE};

pub const PLUM_LIT: Color = Color::hex(0x5F447A);

/// Face, under the pointer, lip, ink.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plate(pub Color, pub Color, pub Color, pub Color);

impl Plate {
    pub fn of(tone: Tone) -> Plate {
        let c = kit::cloth(tone);
        let (hover, lip) = match tone {
            Tone::Yellow => (Color::hex(0xFFD95C), Color::hex(0xC67C00)),
            Tone::Paper => (Color::hex(0xFFFAF0), PAPER_LIP),
            Tone::Red => (Color::hex(0xCF4A3A), Color::hex(0x7D2116)),
            _ => (PLUM_LIT, Color::hex(0x23142F)),
        };
        Plate(c.face, hover, lip, c.ink)
    }

    /// Switched off.
    pub const OFF: Plate =
        Plate(Color::hex(0x3B2A4A), Color::hex(0x3B2A4A), Color::hex(0x2A1E35), Color::hex(0xB3A3BD));
}

/// How it stands just now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Feel {
    pub hovered: bool,
    pub ring: bool,
    /// How far it is pressed down.
    pub sink: f32,
    pub lip: f32,
    /// A part of it from the left in another colour: how much, and which.
    pub fill: (f32, Color),
}

pub fn plate(p: &mut Painter, size: Vec2, on: Plate, feel: Feel) {
    let Plate(face, hover, lip, _) = on;
    let r = size.to_rect();
    let up = 1.0 - feel.sink / feel.lip;
    let (far, soft) = if feel.lip > 5.0 { (16.0, 26.0) } else { (10.0, 18.0) };
    let shade = Shadow {
        offset: vec2(0.0, 4.0 + feel.lip + (far - 4.0 - feel.lip) * up),
        blur: 10.0 + (soft - 10.0) * up,
        spread: 0.0,
        color: SHADE.alpha(0.34),
    };
    p.shadow(r, kit::ROUND, shade);
    p.shape(r.translate(vec2(0.0, feel.lip)), kit::ROUND, lip, None);
    let top = r.translate(vec2(0.0, feel.sink));
    p.shape(top, kit::ROUND, if feel.hovered { hover } else { face }, None);
    if feel.fill.0 > 0.0 {
        let part = Rect { w: top.w * feel.fill.0.min(1.0), ..top };
        p.clipped(part, Corners::SQUARE, |p| p.shape(top, kit::ROUND, feel.fill.1, None));
    }
    if feel.ring {
        let edge = Border { width: 4.0, color: kit::CREAM };
        p.shape(top.inset(-9.0), Corners::round(14.0), Fill::None, Some(edge));
    }
}

pub struct Hold {
    pub id: Id,
    /// So long, in milliseconds.
    pub ms: f64,
    pub red: bool,
    pub done: bool,
    /// It can't be held yet: milliseconds left, and of how many.
    pub wait: (f64, f64),
}

#[derive(Default)]
struct Held {
    since: Option<f64>,
    /// The build of the page it was last there in.
    there: u64,
    by_key: bool,
    /// Where it ran back from, and when.
    left: (f32, f64),
}

/// What came of it in this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Did {
    pub began: bool,
    pub done: bool,
}

impl Hold {
    /// `let_go`: nothing that could hold it is down but the mouse: no Enter, no Space, no button of a controller.
    pub fn show(self, ui: &mut Ui, let_go: bool, words: impl FnOnce(&mut Ui, Color)) -> Did {
        let Hold { id, ms, red, done, wait } = self;
        let (now, waits) = (ui.now(), wait.0 > 0.0);
        let can = !done && !waits;
        let seen = ui.peek(id);
        // By the keyboard it is pressed without a pointer on it.
        let key = seen.clicked && seen.drag.is_none();
        let focused = seen.focused;
        let (build, behind) = (ui.version(), ui.is_behind());
        let held = ui.memory::<Held>(id);
        // While it was away nobody held it, whatever is down now: a build is one or two further on.
        if build - std::mem::replace(&mut held.there, build) > 2 {
            held.since = None;
        }
        // Pressed once more: so it was let go since, even if nobody saw it.
        if key && held.by_key {
            held.since = None;
        }
        let (before, mut out) = (held.since, Did::default());
        if can && held.since.is_none() && (key || seen.drag.is_some_and(|d| d.began)) {
            (held.since, held.by_key, out.began) = (Some(now), key, true);
        }
        let share = |t: f64| ((now - t) * 1000.0 / ms).clamp(0.0, 1.0) as f32;
        let on = if held.by_key { focused && !let_go } else { seen.drag.is_some_and(|d| !d.ended) };
        if let Some(t) = held.since.filter(|_| before.is_some()) {
            // First whether it still is held: after a long frame both can be so, let go and long enough, and
            // what comes after this press may still wait to be heard.
            if !on || !can {
                (held.since, held.left) = (None, (share(t), now));
            } else if share(t) >= 1.0 && !behind {
                (held.since, held.left, out.done) = (None, (0.0, now), true);
            }
        }
        let back = ((now - held.left.1) / 0.16).min(1.0) as f32;
        let (since, left) = (held.since, held.left.0);
        let full = since.map_or(left * (1.0 - Curve::OUT.at(back)), share);
        if since.is_some() || full > 0.0 || waits {
            ui.keep_animating();
        }
        let tone = match (done, waits, red) {
            (true, ..) => Tone::Paper,
            (_, true, _) => Tone::Plum,
            (_, _, true) => Tone::Red,
            _ => Tone::Yellow,
        };
        let cloth = if waits { Plate::OFF } else { Plate::of(tone) };
        let fill = match () {
            () if waits => ((wait.0 / wait.1.max(1.0)) as f32, PLUM_LIT),
            () if red => (full, INK.alpha(0.45)),
            () => (full, Color::hex(0xFFFAF0).alpha(0.72)),
        };
        let down = since.is_some();
        let sink = ui.animate(id.child("sink"), if down { 7.0 } else { 0.0 }, Motion::curve(120.0, Curve::OUT));
        let feel = Feel { hovered: seen.hovered && can, ring: ring(&seen), sink, lip: 7.0, fill };
        let el = row().id(id).min_height(72.0).expand(1.0).clickable().draggable().quiet_focus();
        if focused {
            place::here(place::Here { lip: 7.0 - sink, ..Default::default() });
        }
        if !done && ui.reaches(id) {
            place::content();
            place::control(id);
            if can && !red {
                place::main(id, true);
            }
        }
        el.show(ui, |ui| {
            ui.canvas(block().cover(), |p, size| plate(p, size, cloth, feel));
            let ink = if waits { kit::CREAM } else { cloth.3 };
            row().expand(1.0).center().gap(14.0).offset(0.0, sink).show(ui, |ui| words(ui, ink));
        });
        out
    }
}
