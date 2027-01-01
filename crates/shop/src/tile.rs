//! A thing standing on its slab: plum, paper once it is chosen, its rarity on the lip. The tiles of
//! `src/screens/locker.css`, in the same measures.

use aim_ui::prelude::*;
use ig_items::Slot;
use ig_shell::kit::{self, Symbol, Tone, symbols};
use ig_shell::{names, portrait};

use crate::known::{Size, color, known, size_of};
use crate::thing::{Kind, Thing};

pub const PLUM_HOVER: Color = Color::hex(0x5F447A);
pub const PLUM_LIP: Color = Color::hex(0x23142F);
const PAPER_HOVER: Color = Color::hex(0xFFFAF0);
const PAPER_LIP: Color = Color::hex(0xC3A184);
const LIP: f32 = 6.0;
const ROUND: Corners = kit::ROUND;
/// Round below only.
const FOOT: Corners = {
    let Corners([.., r, l]) = ROUND;
    Corners([Corner::Square, Corner::Square, r, l])
};

/// What a tile's slab is made of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plate {
    pub face: Color,
    pub hover: Color,
    pub lip: Color,
    pub ink: Color,
}

impl Plate {
    pub fn plum() -> Plate {
        Plate { face: kit::cloth(Tone::Plum).face, hover: PLUM_HOVER, lip: PLUM_LIP, ink: kit::CREAM }
    }

    pub fn paper() -> Plate {
        let c = kit::cloth(Tone::Paper);
        Plate { face: c.face, hover: PAPER_HOVER, lip: PAPER_LIP, ink: c.ink }
    }

    /// Not ours yet: a darker one. The thing itself is never dimmed.
    pub fn locked() -> Plate {
        let plum = Plate::plum();
        let dark = |c: Color, to: u32| c.mix(Color::hex(to), 0.42);
        Plate { face: dark(plum.face, 0x170D20), lip: dark(plum.lip, 0x0D0713), ..plum }
    }

    /// In a colour of its own, with dark words on it.
    pub fn of(face: Color) -> Plate {
        let ink = kit::cloth(Tone::Paper).ink;
        Plate { face, hover: face.mix(Color::WHITE, 0.18), lip: face.mix(ink, 0.4), ink }
    }

    /// Face, lip and shadow behind what is built around it.
    #[track_caller]
    pub fn lay(self, ui: &mut Ui, feel: Feel) {
        let Feel { hovered, sink, lip, ring, fill } = feel;
        let face = if hovered { self.hover } else { self.face };
        ui.canvas(block().cover(), |p, size| {
            let r = size.to_rect();
            let up = 1.0 - sink / lip;
            let offset = vec2(0.0, 4.0 + lip + (6.0 - lip) * up);
            let shade = Shadow { offset, blur: 10.0 + 8.0 * up, spread: 0.0, color: Color::hex(0x1E0E2A).alpha(0.3) };
            p.shadow(r, ROUND, shade);
            // Only what can be seen of it, or it shines through the face where a long list fades out.
            // Not cut with a clip: what is cut does not fade.
            let hidden = 5.0;
            p.shape(rect(0.0, r.h - hidden, r.w, lip + hidden), FOOT, self.lip, None);
            let top = r.translate(vec2(0.0, sink));
            if fill < 1.0 {
                p.shape(top, ROUND, Plate::plum().face, None);
                let part = Rect { w: top.w * fill, ..top };
                p.clipped(part, Corners::SQUARE, |p| p.shape(top, ROUND, face, None));
            } else {
                p.shape(top, ROUND, face, None);
            }
            if ring {
                let edge = Border { width: 4.0, color: kit::CREAM };
                p.shape(top.inset(-9.0), Corners::round(14.0), Fill::None, Some(edge));
            }
        });
    }
}

/// How a slab stands just now.
#[derive(Clone, Copy)]
pub struct Feel {
    pub hovered: bool,
    /// How far it is pressed down, of `lip`.
    pub sink: f32,
    pub lip: f32,
    /// The keyboard is on it.
    pub ring: bool,
    /// How much of it has its colour yet, from the left: 1 is all of it.
    pub fill: f32,
}

/// The form of a tile: how high the thing on it stands, and how high the whole is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Form {
    pub wide: f32,
    pub art: f32,
    pub high: f32,
    /// The least a slab is high.
    pub slab: f32,
    /// Left, over, right of and under what stands on it.
    pub pads: [f32; 4],
    /// The most a thing may take.
    pub most: (f32, f32),
    /// How large what stands on it is drawn, of its size elsewhere. `pads` and `most` are as there.
    pub scale: f32,
}

const STAND: Form = Form {
    wide: 184.0,
    art: 100.0,
    high: 214.0,
    slab: 44.0,
    pads: [12.0, 12.0, 12.0, 9.0],
    most: (176.0, 98.0),
    scale: 1.0,
};

impl Form {
    pub const STAND: Form = STAND;
    pub const TALL: Form = Form { art: 218.0, high: 342.0, most: (184.0, 210.0), ..STAND };
    pub const BUST: Form =
        Form { art: 84.0, high: 156.0, slab: 40.0, pads: [12.0, 10.0, 12.0, 9.0], most: (150.0, 84.0), ..STAND };
    /// A piece of a card, and the same in the locker.
    pub const SHEET: Form = Form { art: 88.0, high: 172.0, most: (150.0, 76.0), ..STAND };
    pub const PIECE: Form = Form { most: (184.0, 66.0), ..Form::SHEET };
    /// Words only.
    pub const FLAT: Form = Form { art: 0.0, high: 104.0, slab: 80.0, ..STAND };
    /// A slab in the colour itself.
    pub const PAINT: Form =
        Form { wide: 119.0, art: 0.0, high: 78.0, slab: 64.0, pads: [10.0, 12.0, 8.0, 9.0], ..STAND };
    /// One thing in a row of its own.
    pub const WIDE: Form = Form { wide: 772.0, art: 0.0, high: 80.0, slab: 58.0, pads: [0.0; 4], ..STAND };
    /// On the Top Shelf, and a gun there.
    pub const SHELF: Form = Form { art: 112.0, high: 238.0, ..STAND };
    pub const LONG: Form = Form { wide: 380.0, art: 142.0, high: 268.0, most: (380.0, 150.0), ..STAND };

    pub fn for_slot(slot: Option<Slot>) -> Form {
        if flat(slot) { Form::SHEET } else { Form::STAND }
    }

    /// The same at a smaller scale, and so wide. Its words stay as large as they are.
    pub fn small(self, scale: f32, wide: f32) -> Form {
        Form { wide, scale, art: self.art * scale, high: self.high * scale, slab: self.slab * scale, ..self }
    }

    /// The box for what stands on it, before it is drawn smaller.
    fn whole(self) -> Form {
        Form { wide: self.wide / self.scale, art: self.art / self.scale, ..self }
    }
}

/// Words, a card or a badge, and not a thing one could hold.
pub fn flat(slot: Option<Slot>) -> bool {
    use Slot::*;
    matches!(slot, None | Some(Card | CardBorder | CardFx | Emblem | NameFont | NameColor | Title))
}

/// What stands for a thing until its picture is there, or when it has none.
pub fn stand_in(slot: Option<Slot>) -> Symbol {
    use Slot::*;
    match slot {
        Some(Hat) => symbols::HAT,
        Some(Face) => symbols::FACE,
        Some(Back) => symbols::WINGS,
        Some(Finish) => symbols::GUN,
        Some(Beam) => symbols::BEAM,
        Some(Finisher) => symbols::FINISHER,
        Some(Spawn) => symbols::SPAWN,
        Some(Emote) => symbols::TAUNT,
        Some(Intro) => symbols::INTRO,
        Some(Parting) => symbols::PARTING,
        Some(Slot::Car) => symbols::CAR,
        Some(Body | Dye) => symbols::ROBOT,
        Some(Card | CardBorder | CardFx | Emblem) | None => symbols::CARD,
        _ => symbols::CRATE,
    }
}

/// How large a whole frame of the studio is on the page.
fn frame(slot: Option<Slot>) -> (f32, f32) {
    match slot {
        Some(Slot::Face) => (290.0, 290.0),
        Some(Slot::Finish | Slot::Beam) => (196.0, 98.0),
        Some(Slot::Finisher | Slot::Spawn | Slot::Emote) => (187.0, 150.0),
        Some(Slot::Body) => (327.0, 327.0),
        Some(Slot::Dye) => (192.0, 115.0),
        Some(Slot::Intro | Slot::Parting) => (174.0, 98.0),
        Some(Slot::Car) => (186.0, 116.0),
        _ => (170.0, 170.0),
    }
}

/// How the square picture of a thing is laid so that the thing in it is `w` by `h` at most, as large
/// as the web game has it, and stands on `foot`, in the middle around `x`.
pub fn laid(size: Size, (w, h): (f32, f32), x: f32, foot: f32) -> Rect {
    let Size(_, part, wide) = size;
    // How high and wide the thing is, in the web game's own picture of it ...
    let high = h.min(w / wide);
    // ... and in the square one, where nothing is less than seven tenths high.
    let inside = part.max(0.7).min(1.0 / wide);
    let side = high / inside;
    rect(x - side / 2.0, foot - (side + high) / 2.0, side, side)
}

/// The same for its place on a tile.
fn on_tile(slot: Option<Slot>, size: Size, most: (f32, f32)) -> (f32, f32) {
    let (fw, fh) = frame(slot);
    let (w, h) = (size.0 * fw, size.1 * fh);
    let k = 1.0_f32.min(most.0 / w).min(most.1 / h);
    (w * k, h * k)
}

/// The picture of a thing in a box this large, standing on its floor. Its symbol while there is none.
pub fn art(ui: &mut Ui, el: El, t: &Thing, form: &Form, you: &str) {
    let slot = t.slot();
    if !flat(slot) {
        ui.canvas(el, |p, room| {
            let id = p.res.images.get(&t.picture);
            let middle = room.x / 2.0;
            if p.res.images.state(id) != ImageState::Ready {
                let at = rect(middle - 26.0, room.y - 66.0, 52.0, 52.0);
                p.faded(0.35, |p| p.icon(stand_in(slot).0[0], at, kit::CREAM));
                return;
            }
            // One that was drawn for us is cut to the thing itself.
            let part = portrait::part(&t.picture);
            if part.is_none() && portrait::flat(&t.picture).starts_with("career/") {
                let (w, h) = p.res.images.size(id);
                let wide = 205.0 * w as f32 / h.max(1) as f32;
                return p.image(id, rect(middle - 0.62 * wide, room.y - 205.0, wide, 205.0), Corners::SQUARE, 1.0);
            }
            if matches!(slot, Some(Slot::Intro | Slot::Parting)) {
                let (w, h) = frame(slot);
                let k = 1.0_f32.min(form.most.0 / w);
                let (w, h) = (w * k, h * k);
                return p.image(id, rect(middle - w / 2.0, room.y - h, w, h), ROUND, 1.0);
            }
            let size = part.map(|[w, h, wide]| Size(w, h, wide)).or_else(|| size_of(&t.id));
            let size = size.unwrap_or(Size(1.0, 1.0, 1.0));
            // Guns on the Top Shelf are as high as they can be.
            let fits = if form.most == Form::LONG.most { form.most } else { on_tile(slot, size, form.most) };
            let at = match part {
                Some(_) => {
                    let high = fits.1.min(fits.0 / size.2);
                    rect(middle - high * size.2 / 2.0, room.y - high, high * size.2, high)
                }
                None => laid(size, fits, middle, room.y),
            };
            p.image(id, at, Corners::SQUARE, 1.0);
        });
        return;
    }
    match t.kind {
        Kind::Slot(Slot::NameFont | Slot::NameColor | Slot::Title) | Kind::Stat => {
            el.show(ui, |ui| {
                row().cover().justify(Justify::Center).align(Align::End).show(ui, |ui| {
                    let own = matches!(t.slot(), Some(Slot::NameFont | Slot::NameColor)) && !you.is_empty();
                    let style = kit::words(if form.wide < 110.0 { 22.0 } else { 28.0 });
                    let said = if own { you } else { &t.name };
                    let font = names::font(&t.id).filter(|_| own);
                    let words = kit::on_picture(said, names::style(&mut ui.res.text, said, font, style));
                    words.color(t.color.unwrap_or(kit::CREAM)).show(ui);
                });
            });
        }
        Kind::Pin => {
            let id = crate::medals::badge(ui, &t.id, t.own);
            let (w, h) = (66.0 / crate::medals::HIGH, 66.0);
            ui.canvas(el, |p, room| {
                p.image(id, rect((room.x - w) / 2.0, room.y - h - 10.0, w, h), Corners::SQUARE, 1.0);
            });
        }
        Kind::Slot(Slot::Emblem) => {
            ui.canvas(el, |p, room| {
                let id = p.res.images.get(&t.picture);
                let side = form.most.1;
                let foot = room.y - (76.0_f32.min(room.y) - side);
                p.image(id, rect((room.x - side) / 2.0, foot - side, side, side), Corners::SQUARE, 1.0);
            });
        }
        Kind::Slot(_) => {
            let w = form.most.0;
            let at = ((form.wide - w) / 2.0, form.art - w * 148.0 / 340.0);
            el.show(ui, |ui| {
                let piece = block().at(at.0, at.1).size(w, w * 148.0 / 340.0);
                crate::face::sheet(ui, piece, &t.picture);
            });
        }
    }
}

/// How a tile looks just now.
#[derive(Clone, Copy)]
pub struct Looks<'a> {
    /// The player's name, which a colour or a font for names is shown with.
    pub you: &'a str,
    pub form: Form,
    pub plate: Plate,
    /// It is the chosen one: its name may take more than one line, and it covers what is below it.
    pub open: bool,
    /// Its words stand in the middle.
    pub center: bool,
    /// [`Feel::fill`].
    pub fill: f32,
}

impl<'a> Looks<'a> {
    /// As on the market: plum, or paper when it is chosen.
    pub fn plain(t: &Thing, form: Form, open: bool, you: &'a str) -> Looks<'a> {
        let mut plate = if open { Plate::paper() } else { Plate::plum() };
        plate.lip = known().lip(t.tier).unwrap_or(plate.lip);
        Looks { you, form, plate, open, center: false, fill: 1.0 }
    }
}

/// A slab with something on it, at this place: `art` above it, `body` on it.
pub fn stage(
    ui: &mut Ui,
    (id, at): (Id, Vec2),
    looks: &Looks,
    art: impl FnOnce(&mut Ui, El),
    body: impl FnOnce(&mut Ui, Plate),
) -> Response {
    let Looks { form, plate, center, fill, .. } = *looks;
    let lip = LIP * form.scale;
    let seen = ui.peek(id);
    let down = seen.pressed;
    let sink = ui.animate(id.child("sink"), f32::from(u8::from(down)) * lip, Motion::curve(100.0, Curve::OUT));
    let give = Motion::curve(if down { 80.0 } else { 160.0 }, Curve::Bezier(0.3, 1.5, 0.5, 1.0));
    let squash = ui.animate_move(id.child("squash"), f32::from(u8::from(down)), give);
    let el = col().id(id).at(at.x, at.y).width(form.wide).pads(0.0, form.art, 0.0, lip).clickable().quiet_focus();
    el.show(ui, |ui| {
        if form.art > 0.0 {
            // It stands on the slab, however large it is drawn.
            let (k, Form { wide, art: high, .. }) = (form.scale, form.whole());
            let stage = block().at((form.wide - wide) / 2.0, form.art - high).size(wide, high).pivot(0.5, 1.0);
            art(ui, stage.scale_xy(k * (1.0 + 0.06 * squash), k * (1.0 - 0.12 * squash)));
        }
        col().min_height(form.slab).show(ui, |ui| {
            plate.lay(ui, Feel { hovered: seen.hovered, sink, lip, ring: seen.focus_visible, fill });
            let side = if center { Align::Center } else { Align::Stretch };
            let [l, t, r, b] = form.pads.map(|pad| pad * form.scale);
            col().pads(l, t, r, b).offset(0.0, sink).expand(1.0).align(side).show(ui, |ui| body(ui, plate));
        });
    })
}

/// The name of a thing on its slab: in one line, or in full once it is open.
pub fn name(ui: &mut Ui, t: &Thing, open: bool, ink: Color) {
    if open {
        let style = TextStyle { line_height: 1.2, ..kit::LABEL };
        text(&t.name, style).color(ink).margin_top(-2.1).margin_bottom(-2.1).show(ui);
    } else {
        line(&t.name, TextStyle { line_height: 1.0, ..kit::LABEL }).color(ink).show(ui);
    }
}

/// The same with its picture and its name.
pub fn tile(ui: &mut Ui, id: Id, at: Vec2, t: &Thing, looks: Looks, body: impl FnOnce(&mut Ui, Plate)) -> Response {
    let picture = |ui: &mut Ui, el: El| art(ui, el, t, &looks.form.whole(), looks.you);
    stage(ui, (id, at), &looks, picture, |ui, plate| {
        name(ui, t, looks.open, plate.ink);
        body(ui, plate);
    })
}

/// A tile of the market and its like: what is special about the copy, then the rest.
pub fn ware(ui: &mut Ui, (id, at): (Id, Vec2), t: &Thing, looks: Looks, more: impl FnOnce(&mut Ui, Plate)) -> Response {
    tile(ui, id, at, t, looks, |ui, plate| {
        if let Some(words) = &t.note {
            note_words(ui, words, plate.ink);
        }
        more(ui, plate);
    })
}

/// A line under the name.
pub fn note(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    row().min_height(18.0).margin_top(5.0).gap(6.0).show(ui, body);
}

/// Words in it.
pub fn note_words(ui: &mut Ui, words: &str, ink: Color) {
    note(ui, |ui| _ = line(words, NOTE).color(ink).show(ui));
}

pub const NOTE: TextStyle = TextStyle { line_height: 1.0, ..kit::TEXT };

/// The player's own colour as a slab with dark words on it: a dark one is made lighter until the
/// words can be read. `slabColor` of `src/screens/look.ts`.
pub fn slab_color(hex: &str) -> Color {
    let mut c = color(hex);
    let ink = light(kit::cloth(Tone::Paper).ink) + 0.05;
    for _ in 0..20 {
        if (light(c) + 0.05) / ink >= 4.8 {
            break;
        }
        c = c.mix(Color::WHITE, 0.1);
    }
    c
}

/// How light a colour is to the eye.
fn light(c: Color) -> f32 {
    let f = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thing_stands_on_its_slab_as_large_as_in_the_web_game() {
        // A hat that fills half of the studio's frame is 85 high: no more than 98.
        let size = Size(0.6, 0.5, 1.2);
        let fits = on_tile(Some(Slot::Hat), size, STAND.most);
        assert!((fits.0 - 102.0).abs() < 1e-3 && (fits.1 - 85.0).abs() < 1e-3);
        let at = laid(size, fits, 92.0, 100.0);
        // In its square it is 0.7 high, with the same margin above and below.
        let side = 85.0 / 0.7;
        assert!((at.w - side).abs() < 1e-3, "{at:?}");
        let foot = at.y + at.h - 0.15 * side;
        assert!((foot - 100.0).abs() < 1e-3, "{foot}");
        assert!((at.x + at.w / 2.0 - 92.0).abs() < 1e-3);
    }

    #[test]
    fn words_can_be_read_on_a_dark_colour() {
        assert_eq!(slab_color("#a4dd2b").to_hex(), 0xA4DD2B);
        assert!(light(slab_color("#101060")) > 0.1);
    }
}
