//! The pictures a change is seen in: the crosshair on real pieces of maps, other players as they will look,
//! and the live one, a street drawn with the settings as they are. That one is drawn by the game where it
//! can, and until then there is a photograph. `settings-live.tsx` and `settings-parts.tsx`.

use aim_ui::prelude::*;

use super::color::paint_of;
use super::picks::hit_mark;
use super::{Act, Book, Want, chip};
use crate::hud::crosshair;
use crate::kit::{self, symbols};
use crate::settings::{Crosshair, Settings};

/// How long a hit is shown, and where it stands still: `s-hit`, 340 ms.
const HIT: f32 = 0.34;

/// Shown over a picture that is so much smaller than a screen, a crosshair is smaller too, but never hard to
/// see.
fn small(ui: &Ui, wide: f32) -> f32 {
    (wide / ui.window().x.max(1.0)).max(0.5)
}

/// Round the crosshair when a shot hits: in from outside, a moment there, and off.
pub fn hit_now(p: &mut Painter, middle: Vec2, scale: f32, since: f32, s: &Settings) {
    let t = since / HIT;
    if !(0.0..1.0).contains(&t) {
        return;
    }
    let (big, there) = match () {
        () if t < 0.15 => (1.5 - 0.5 * t / 0.15, 1.0),
        () if t < 0.6 => (1.0, 1.0),
        () => (1.0 + 0.2 * (t - 0.6) / 0.4, 1.0 - (t - 0.6) / 0.4),
    };
    // The same as in a match: 3.48 times what the crosshair needs, 23 at least.
    let size = 3.48 * 23.0 * scale * big;
    p.faded(there, |p| hit_mark(p, middle, size, s.hit.mark, paint_of(&s.hit.color)));
}

/// A crosshair of another size than it has.
pub fn aim(p: &mut Painter, middle: Vec2, k: f32, look: &Crosshair) {
    let at = Affine::translate(middle.x, middle.y) * Affine::scale(k, k);
    p.transformed(at, |p| crosshair(p, Vec2::ZERO, look));
}

const PLACES: [(&str, &str); 3] = [("Street", "settings/aim"), ("Bright", "lounge"), ("Dark", "causeway")];
const ZOOMS: [(&str, f32); 3] = [("1x", 1.0), ("2x", 2.0), ("4x", 4.0)];

#[derive(Default)]
struct Aiming {
    place: usize,
    zoom: usize,
    /// When it was hit, and with what: another marker shows itself.
    hit: Option<f64>,
    was: Option<(crate::settings::looks::HitMark, String)>,
}

/// Real pieces of maps, one mid, one bright, one dark, to see the crosshair on. Pressed, it shows and sounds a
/// hit; so does another marker.
pub fn crosshair_picture(ui: &mut Ui, book: &mut Book, s: &Settings) {
    let id = ui.id("aim");
    let mut a = std::mem::take(ui.memory::<Aiming>(id));
    let look = (s.hit.mark, s.hit.color.clone());
    if a.was.as_ref().is_some_and(|w| *w != look) {
        a.hit = Some(ui.now());
    }
    a.was = Some(look);
    let el = block().id(id.child("box")).height(282.0).round(5.0).clip().margin_top(8.0);
    el.show(ui, |ui| {
        kit::image(ui, block().cover(), PLACES[a.place].1);
        let r = block().cover().clickable_only().cursor(Cursor::Hand).leaf(ui);
        if r.clicked {
            a.hit = Some(ui.now());
            book.wants.push(Want::Ring(s.sound.hit, s.sound.kill));
        }
        let since = a.hit.map_or(9.0, |at| (ui.now() - at) as f32);
        ui.canvas(block().cover().inert(), |p, size| {
            let middle = size.to_rect().center().round();
            aim(p, middle, ZOOMS[a.zoom].1, &s.crosshair);
            hit_now(p, middle, ZOOMS[a.zoom].1, since, s);
        });
        if since < HIT {
            ui.keep_animating();
        }
        let foot = row().inset(12.0, Len::Auto, 12.0, 14.0);
        foot.show(ui, |ui| {
            if chip(ui, symbols::NEXT, PLACES[a.place].0) {
                a.place = (a.place + 1) % PLACES.len();
            }
            spring(ui);
            if chip(ui, symbols::SEARCH, ZOOMS[a.zoom].0) {
                a.zoom = (a.zoom + 1) % ZOOMS.len();
            }
        });
    });
    *ui.memory::<Aiming>(id) = a;
}

/// What has to happen in the picture for a change to be seen.
#[derive(Default)]
struct Seen(Option<[u64; 5]>);

fn acts(s: &Settings) -> [u64; 5] {
    let sum = |all: &[f64]| all.iter().fold(0u64, |n, v| n.rotate_left(13) ^ v.to_bits());
    let yes = |b: bool| f64::from(u8::from(b));
    [
        sum(&[s.zoom_fov]),
        sum(&[s.gun.motion]),
        sum(&[s.beam.width, s.beam.glow, s.beam.time, yes(s.beam.push)]),
        sum(&[yes(s.picture.less_shots)]),
        sum(&[yes(s.picture.less_kills)]),
    ]
}

/// The street with the settings as they are, 16 by 9. The same on three pages.
pub fn street(ui: &mut Ui, book: &mut Book, s: &Settings) {
    let id = Id::global("live street");
    let now = acts(s);
    if let Some(was) = ui.memory::<Seen>(id).0.replace(now) {
        let all = [Act::Zoom, Act::Walk, Act::Shot, Act::Other, Act::Kill];
        let played = all.into_iter().enumerate().find(|(i, _)| was[*i] != now[*i]);
        book.wants.extend(played.map(|(_, act)| Want::Play(act)));
    }
    let r = ui.rect_of(id);
    let wide = r.map_or(500.0, |r| r.w);
    book.wants.extend(r.map(Want::Street));
    let live = book.around.street;
    block().id(id).height(wide * 9.0 / 16.0).round(5.0).clip().inert().show(ui, |ui| {
        match live {
            Some(id) => _ = texture(ui, block().cover(), id),
            None => kit::image(ui, block().cover(), "settings/aim"),
        }
        let k = small(ui, wide);
        ui.canvas(block().cover(), |p, size| aim(p, size.to_rect().center().round(), k, &s.crosshair));
    });
}

/// Another player as they will look in a match: their colour and outline, in 516 by 210.
pub fn enemy(ui: &mut Ui, s: &Settings) {
    thread_local! {
        static BODY: Path = Path::svg(include_str!("robot.path"));
    }
    let o = &s.others;
    // The picture is 115 by 283, and the path goes round it in a height of 1000.
    let (w, h) = (174.3 * 115.0 / 283.0, 174.3);
    let shape = move |p: &mut Painter, size: Vec2, ink: Ink, color: Color| {
        let at = Affine::translate((size.x - w) / 2.0, size.y * 0.12) * Affine::scale(h / 1000.0, h / 1000.0);
        p.transformed(at, |p| BODY.with(|body| p.path(body, Vec2::ZERO, ink, color)));
    };
    let el = block().height(210.0).round(5.0).clip().margin_top(4.0).margin_bottom(8.0).inert();
    el.show(ui, |ui| {
        kit::image(ui, block().cover(), "settings/aim");
        if o.outline {
            let wide = o.outline_width as f32 * 2.0 * 1000.0 / h;
            let ink = paint_of(&o.outline_color);
            ui.canvas(block().cover(), |p, size| shape(p, size, Ink::RoundStroke(wide), ink));
        }
        row().cover().justify(Justify::Center).show(ui, |ui| {
            kit::image(ui, block().margin_top(210.0 * 0.12).size(w, h), "settings/robot");
        });
        if o.bright {
            let ink = paint_of(&o.color).alpha(0.72);
            ui.canvas(block().cover(), |p, size| shape(p, size, Ink::Fill, ink));
        }
    });
}
