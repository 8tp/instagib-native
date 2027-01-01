//! The camera on the street, and what it sees of it: `Rig` of `src/juice/stage/street.ts` with the
//! shots of `src/screens/case/stage.ts`. Everything on the page of the cases has its place in the
//! web game's own scene, in metres, and is put on the page from here.

use std::collections::HashMap;
use std::sync::OnceLock;

use aim_ui::draw::ImageId;
use aim_ui::prelude::*;
use serde::Deserialize;

use super::spring::Spring;

pub type V3 = [f32; 3];

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn times(a: V3, k: f32) -> V3 {
    a.map(|x| x * k)
}

pub fn mix(a: V3, b: V3, k: f32) -> V3 {
    add(times(a, 1.0 - k), times(b, k))
}

/// Where the robot stands, and the case.
pub const ROBOT: V3 = [1.05, 0.0, 16.9];
pub const AT: V3 = [2.85, 0.0, 17.6];

/// From where to where, and how wide it is open.
pub type Shot = [f32; 7];
pub const WAIT: Shot = [1.4, 1.35, 22.4, 1.55, 1.12, 17.0, 34.0];
/// The ring: all of it, and then closer to the mark, over the robot's head.
pub const TURNS: Shot = [1.05, 1.28, 23.5, 1.05, 1.66, 17.0, 35.0];
pub const LEAN: Shot = [1.05, 1.42, 22.7, 1.05, 2.03, 17.0, 30.0];
pub const BREATH: Shot = [1.05, 1.5, 22.4, 1.05, 2.13, 17.0, 25.0];
/// The thing over the robot, and further back for what is big. `SIDE`: with it beside the robot.
pub const CLOSE: Shot = [1.05, 1.5, 23.0, 1.05, 1.84, 17.0, 34.0];
pub const BIGGEST: Shot = [1.05, 1.42, 23.3, 1.05, 1.86, 17.0, 35.0];
pub const SIDE: Shot = [1.4, 1.46, 22.1, 1.4, 1.16, 17.0, 33.0];
/// "Open all": the ring with the shelf under it, and the shelf.
pub const GATHER: Shot = [1.05, 1.55, 24.6, 1.05, 1.32, 17.5, 34.0];
pub const SHELF: Shot = [1.05, 1.62, 23.5, 1.05, 0.98, 17.5, 33.0];

pub struct Eye {
    s: [Spring; 7],
    /// A push towards what it looks at, that settles.
    push: Spring,
    view: View,
}

impl Default for Eye {
    fn default() -> Eye {
        let s = WAIT.map(|x| Spring::new(x, 0.88, 0.95));
        Eye { s, push: Spring::new(0.0, 3.6, 0.5), view: View::of(WAIT, 0.0, vec2(1440.0, 810.0)) }
    }
}

impl Eye {
    pub fn to(&mut self, shot: Shot, hz: f32) {
        for (s, x) in self.s.iter_mut().zip(shot) {
            (s.to, s.hz) = (x, hz);
        }
    }

    /// Where it was going, at once.
    pub fn end(&mut self) {
        self.s.iter_mut().for_each(Spring::end);
        self.push.snap(0.0);
    }

    /// Metres a second towards what it looks at.
    pub fn nudge(&mut self, v: f32) {
        self.push.v += v;
    }

    pub fn step(&mut self, dt: f32, window: Vec2) -> View {
        let shot = self.s.each_mut().map(|s| s.step(dt));
        self.view = View::of(shot, self.push.step(dt), window);
        self.view
    }

    pub fn view(&self) -> View {
        self.view
    }
}

/// What a camera sees, on a page of this size.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub pos: V3,
    /// To the right, up, and ahead.
    axes: [V3; 3],
    /// Logical pixels for a metre that is a metre away.
    focal: f32,
    pub window: Vec2,
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl View {
    pub fn of(s: Shot, push: f32, window: Vec2) -> View {
        let pos = [s[0], s[1], s[2]];
        let to = add([s[3], s[4], s[5]], times(pos, -1.0));
        let ahead = times(to, 1.0 / dot(to, to).sqrt().max(1e-6));
        let flat = ahead[0].hypot(ahead[2]).max(1e-6);
        let right = [-ahead[2] / flat, 0.0, ahead[0] / flat];
        let up = [-right[2] * ahead[1], flat, right[0] * ahead[1]];
        // Narrow windows keep the width in frame instead of the height.
        let aspect = window.x / window.y.max(1.0);
        let open = (s[6].to_radians() / 2.0).tan() * if aspect >= 1.6 { 1.0 } else { (1.6 / aspect).min(2.4) };
        View { pos: add(pos, times(ahead, push)), axes: [right, up, ahead], focal: window.y / 2.0 / open, window }
    }

    /// How far in front of the camera it is.
    pub fn deep(&self, p: V3) -> f32 {
        dot(add(p, times(self.pos, -1.0)), self.axes[2])
    }

    /// Where it is on the page, and how many pixels a metre has there.
    pub fn on(&self, p: V3) -> (Vec2, f32) {
        let d = add(p, times(self.pos, -1.0));
        let metre = self.focal / dot(d, self.axes[2]).max(0.1);
        let at = vec2(dot(d, self.axes[0]), -dot(d, self.axes[1])) * metre;
        (self.window * 0.5 + at, metre)
    }
}

// --- the pictures of it: `tools/street.mjs`

/// From where the picture of the street was taken.
#[derive(Deserialize)]
struct Photo {
    /// Degrees over the horizon, and how wide it is open.
    up: f32,
    fov: f32,
    w: f32,
    h: f32,
}

/// How a card of the ring looks in the light of the street.
#[derive(Clone, Deserialize)]
pub struct Board {
    pub board: String,
    pub rim: String,
    pub back: String,
}

#[derive(Deserialize)]
struct Street {
    street: Photo,
    boards: HashMap<String, Board>,
    feet: HashMap<ig_items::Tier, String>,
    /// What stands there: from its foot, in metres, and how large.
    #[serde(flatten)]
    things: HashMap<String, [f32; 4]>,
}

fn street() -> &'static Street {
    static ALL: OnceLock<Street> = OnceLock::new();
    // It is part of the program, and a test reads it.
    ALL.get_or_init(|| serde_json::from_str(include_str!("../../pictures/street.json")).expect("a test reads it"))
}

pub fn board(case: &str) -> Option<&'static Board> {
    street().boards.get(case)
}

/// The strip at the foot of a card.
pub fn foot(tier: ig_items::Tier) -> Color {
    street().feet.get(&tier).map_or(Color::WHITE, |c| crate::known::color(c))
}

macro_rules! pictures {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../pictures/street/", $name, ".webp")))),*]
    };
}
#[rustfmt::skip]
const FILES: &[(&str, &[u8])] = pictures![
    "street", "case-hat", "case-weapon", "case-accessory", "case-taunt", "case-vault",
    "waits-ff6b4e", "waits-ffb21e", "waits-99df2c", "waits-1fd6a0", "waits-27b8ff",
    "waits-8791ff", "waits-c976ff", "waits-ff5fa5", "waits-e7cb34", "waits-ff6873",
    "aims-ff6b4e", "aims-ffb21e", "aims-99df2c", "aims-1fd6a0", "aims-27b8ff",
    "aims-8791ff", "aims-c976ff", "aims-ff5fa5", "aims-e7cb34", "aims-ff6873",
];

/// One of them, and where it stands.
#[derive(Clone, Copy)]
pub struct Standing {
    image: ImageId,
    at: [f32; 4],
}

/// The pictures this page shows, found once.
pub fn standing(ui: &mut Ui, name: &str) -> Option<Standing> {
    let (_, file) = FILES.iter().find(|(n, _)| *n == name)?;
    let key = format!("shop:street:{name}");
    let images = &mut ui.res.images;
    let image = images.get(&key);
    if images.state(image) == ImageState::Loading {
        images.set(&key, ImageData::decode(file).ok());
    }
    Some(Standing { image, at: street().things.get(name).copied().unwrap_or_default() })
}

impl Standing {
    /// Around its foot, with so many pixels to the metre.
    pub fn show_at(&self, p: &mut Painter, at: Vec2, metre: f32, opacity: f32) {
        let [x, y, w, h] = self.at.map(|v| v * metre);
        p.image(self.image, rect(at.x + x, at.y + y, w, h), Corners::SQUARE, opacity);
    }
}

/// The street itself: one picture, moved and made larger as the camera turns and opens. What is
/// near on it stands a little wrong then, and there is only road near.
pub fn backdrop(p: &mut Painter, view: &View, photo: Standing) {
    let from = &street().street;
    let [_, _, ahead] = view.axes;
    let (turn, up) = (ahead[0].atan2(-ahead[2]), ahead[1].asin());
    let window = view.window;
    let mid = window * 0.5 - vec2(turn.tan(), (from.up.to_radians() - up).tan()) * view.focal;
    let high = 2.0 * view.focal * (from.fov.to_radians() / 2.0).tan();
    // A very wide window sees more than the picture has.
    let wide = (high * from.w / from.h).max(2.0 * mid.x).max(2.0 * (window.x - mid.x));
    let high = wide * from.h / from.w;
    p.image(photo.image, rect(mid.x - wide / 2.0, mid.y - high / 2.0, wide, high), Corners::SQUARE, 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_belongs_to_each_case_and_colour() {
        for case in known_cases() {
            assert!(board(case).is_some(), "{case}");
        }
        for (name, file) in FILES {
            assert!(ImageData::decode(file).is_ok(), "{name}");
            assert!(*name == "street" || street().things.contains_key(*name), "{name}");
        }
        let names = ["tester", "pal", "rookie"];
        for hex in names.map(|n| crate::known::known().skin_hex(crate::known::known().skin(n))) {
            assert!(FILES.iter().any(|(n, _)| *n == format!("waits-{}", &hex[1..])), "{hex}");
        }
    }

    fn known_cases() -> impl Iterator<Item = &'static str> {
        crate::known::known().crates.keys().map(String::as_str)
    }

    #[test]
    fn the_robot_and_the_case_stand_where_the_web_game_has_them() {
        // Read off a picture of its page at 1440 by 810: the robot's feet, and where the case stands.
        let view = View::of(WAIT, 0.0, vec2(1440.0, 810.0));
        let (robot, _) = view.on(ROBOT);
        assert!((robot.x - 595.0).abs() < 12.0 && (robot.y - 675.0).abs() < 20.0, "{robot:?}");
        let (case, _) = view.on(AT);
        assert!((case.x - 1080.0).abs() < 15.0 && (case.y - 735.0).abs() < 25.0, "{case:?}");
    }
}
