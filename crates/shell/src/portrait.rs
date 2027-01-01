//! Small pictures of robots and things as somebody really has them: heads in a list, a bust beside a
//! name, the best three on their blocks, a gun with its marks. A page asks for one by a name, as for
//! the flat pictures of `assets/pictures`, and that name says all there is to draw. Until the game has
//! drawn it, its plain stand-in is there; nobody waits for one (`src/screens/pictures.ts`).

use std::cell::RefCell;
use std::collections::HashMap;

use aim_ui::prelude::*;
use ig_items::{Loadout, Look, Slot};
use serde::{Deserialize, Serialize};

/// How the name of one begins that is drawn and not read.
const MADE: &str = "made:";

/// Somebody, as far as it is seen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Person {
    pub looks: Loadout,
    /// Their own colour, where no dye covers it.
    pub color: u32,
    /// Where the spots of their dye lie, 0 to 9972.
    pub spots: u32,
}

/// `PictureSpec` of the web game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Portrait {
    /// A head, from a little to its side, with nothing on its back.
    Head(Person),
    /// Head and shoulders, cut off straight.
    Bust(Person),
    /// All of them with their gun: `taunt` and how many seconds into it, how far they are turned, and
    /// the pixels of the whole square.
    Robot { who: Person, taunt: Option<(String, f32)>, turn: f32, px: u32 },
    /// The best three on their blocks; `beat`: so many seconds further on in what they do there.
    Podium { three: [Option<Person>; 3], beat: f32 },
    /// One thing alone. `color`: of whoever has it. `on`: the gun whose marks these are.
    Item { slot: Slot, look: Look, color: u32, on: Option<String> },
}

/// What the game knows of one it has drawn.
#[derive(Clone)]
pub struct Drawn {
    /// Cut to what there is to be seen.
    pub picture: ImageData,
    /// How much of the whole frame that is, 0 to 1.
    pub size: [f32; 2],
    /// Of a podium: where the highest point of each is, in widths of the picture from its left and its
    /// lower edge.
    pub tops: [[f32; 2]; 3],
}

#[derive(Clone, Copy, Debug)]
struct About {
    size: [f32; 2],
    /// How wide it is for a height of 1.
    wide: f32,
    tops: [[f32; 2]; 3],
}

thread_local! {
    /// The pages and what they are drawn with are all on one thread.
    static ABOUT: RefCell<HashMap<String, About>> = RefCell::default();
}

const fn worn_by(slot: Slot) -> bool {
    matches!(slot, Slot::Hat | Slot::Face | Slot::Back | Slot::Dye | Slot::Finish | Slot::Body | Slot::Mark)
}

fn hash(name: &str, start: u32) -> u32 {
    // The server calls its bots "BOT Vex". No person's name has a space in it.
    let name = name.strip_prefix("BOT ").unwrap_or(name);
    name.encode_utf16().fold(start, |h, c| (h ^ u32::from(c)).wrapping_mul(16_777_619))
}

fn color(hex: &str) -> Option<u32> {
    u32::from_str_radix(hex.strip_prefix('#')?, 16).ok()
}

/// The ten colours that are free, in the order names are given them.
fn free() -> &'static [u32] {
    static ALL: std::sync::OnceLock<Vec<u32>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        #[derive(Deserialize)]
        struct Shop {
            skins: Vec<String>,
        }
        // It is part of the program, and a test reads it.
        let shop: Shop = ig_items::all().part("shop").expect("content.json is what the exporter writes");
        shop.skins.iter().filter_map(|hex| color(hex)).collect()
    })
}

/// The colour of a dye, if it is this: one that is free has just that, of the others it is the first of
/// several.
fn dyed(look: &Look) -> Option<u32> {
    let of = &ig_items::item(&look.id)?.look;
    color(of.get("hex").or(of.get("a"))?.as_str()?)
}

impl Person {
    pub fn of(name: &str, looks: &Loadout) -> Person {
        let own = free()[hash(name, 2_166_136_261) as usize % free().len()];
        let who = Person::with(own, looks.clone());
        // Everybody has the spots of such a dye somewhere else.
        let spots = if who.looks.get(Slot::Dye).is_some() { hash(name, 84_696_351) % 9973 } else { 0 };
        Person { spots, ..who }
    }

    /// `own`: the colour there is without a dye.
    fn with(own: u32, looks: Loadout) -> Person {
        let mut seen = Loadout::default();
        for (slot, look) in looks.iter().filter(|(slot, _)| worn_by(*slot)) {
            if look.id != ig_items::all().slot(slot).bare {
                seen.set(slot, Some(look.clone()));
            }
        }
        // A free colour is no dye.
        let chosen = seen.get(Slot::Dye).and_then(dyed).filter(|c| free().contains(c));
        if chosen.is_some() {
            seen.set(Slot::Dye, None);
        }
        Person { looks: seen, color: chosen.unwrap_or(own), spots: 0 }
    }

    /// The colour one sees, dye and all.
    fn shown(&self) -> u32 {
        self.looks.get(Slot::Dye).and_then(dyed).unwrap_or(self.color)
    }

    /// Without what is not seen there.
    fn but(mut self, hidden: &[Slot]) -> Person {
        hidden.iter().for_each(|slot| self.looks.set(*slot, None));
        self
    }

    fn plain(&self) -> bool {
        self.looks.iter().next().is_none()
    }
}

impl Portrait {
    /// What the pages ask for it by. `flat`: the picture that stands there until then.
    fn called(&self, flat: &str) -> String {
        // Nothing of it can fail: it is words and numbers.
        format!("{MADE}{flat}|{}", serde_json::to_string(self).unwrap_or_default())
    }

    pub(crate) fn is(name: &str) -> bool {
        name.starts_with(MADE)
    }

    /// Of a name that [`Pictures`](crate::pictures::Pictures) is asked for: the stand-in, and what is to be
    /// drawn. None: it is a file.
    pub fn read(name: &str) -> Option<(&str, Portrait)> {
        let (flat, what) = name.strip_prefix(MADE)?.split_once('|')?;
        Some((flat, serde_json::from_str(what).ok()?))
    }
}

/// Somebody's head, for [`standing`]. A plain robot has one that is there at once.
pub fn head(name: &str, looks: &Loadout) -> String {
    of_head(Person::of(name, looks))
}

/// The same in a team match, where everybody wears the colour of their team.
pub fn head_in(team: u32, name: &str, looks: &Loadout) -> String {
    of_head(Person { color: team, spots: 0, ..Person::of(name, looks).but(&[Slot::Dye]) })
}

fn of_head(who: Person) -> String {
    let who = who.but(&[Slot::Back, Slot::Finish, Slot::Mark]);
    let flat = format!("head-{:06x}", who.color);
    if who.plain() { flat } else { Portrait::Head(who).called(&flat) }
}

pub fn bust(name: &str, looks: &Loadout) -> String {
    let who = Person::of(name, looks).but(&[Slot::Back, Slot::Finish, Slot::Mark]);
    let flat = format!("career/bust-{:06x}", who.color);
    if who.plain() { flat } else { Portrait::Bust(who).called(&flat) }
}

/// All of somebody with their gun. `flat`: a plain one in the same place, of which there is one in each
/// colour. `taunt`: and how many seconds into it. `px`: of the whole square.
pub fn robot(name: &str, looks: &Loadout, flat: &str, taunt: Option<(&str, f32)>, turn: f32, px: u32) -> String {
    let who = Person::of(name, looks);
    let flat = format!("{flat}-{:06x}", who.color);
    let taunt = taunt.map(|(id, at)| (id.to_owned(), at));
    if who.plain() { flat } else { Portrait::Robot { who, taunt, turn, px }.called(&flat) }
}

/// A thing as `you` would have it on: spawns, taunts and cars take one's colour, marks are on one's own
/// gun, and a dye or a robot is seen as it is on us. Of everything else there is a file, unless there is
/// something special about this copy that can be seen. Nobody: a thing for its own sake.
pub fn item(slot: Slot, look: &Look, you: Option<&Person>) -> String {
    let flat = format!("items/{}", look.id);
    let special = look.effect.is_some() || look.tint.is_some();
    let what = match (slot, you) {
        (Slot::Hat | Slot::Face | Slot::Back, _) if special => {
            Portrait::Item { slot, look: look.clone(), color: free()[0], on: None }
        }
        (Slot::Body, Some(you)) => {
            let bare = look.id == ig_items::all().slot(slot).bare;
            let mut who = you.clone().but(&[Slot::Hat, Slot::Face, Slot::Back, Slot::Mark]);
            who.looks.set(slot, (!bare).then(|| look.clone()));
            // Of the one everybody has there is no picture among those of the things.
            let flat = if bare { format!("career/them-{:06x}", who.color) } else { flat };
            if bare && who.plain() {
                return flat;
            }
            return Portrait::Robot { who, taunt: None, turn: -0.5, px: 460 }.called(&flat);
        }
        (Slot::Dye, Some(you)) => {
            let mut looks = Loadout::default();
            looks.set(Slot::Body, you.looks.get(Slot::Body).cloned());
            looks.set(slot, Some(look.clone()));
            Portrait::Bust(Person { spots: you.spots, ..Person::with(you.color, looks) })
        }
        (Slot::Spawn | Slot::Emote | Slot::Car, Some(you)) => {
            Portrait::Item { slot, look: look.clone(), color: you.shown(), on: None }
        }
        (Slot::Mark, Some(you)) => {
            let on = you.looks.id(Slot::Finish);
            let on = (on != ig_items::all().slot(Slot::Finish).bare).then(|| on.to_owned());
            Portrait::Item { slot, look: look.clone(), color: you.shown(), on }
        }
        _ => return flat,
    };
    what.called(&flat)
}

/// The podium with nobody on it.
pub const BLOCKS: &str = "career/podium";

/// The best three on their blocks, `beat` seconds further on in what they do there. The blocks alone stand
/// there until then.
pub fn podium<'a>(three: impl IntoIterator<Item = (&'a str, &'a Loadout)>, beat: f32) -> String {
    let mut all = three.into_iter().map(|(name, looks)| Person::of(name, looks));
    Portrait::Podium { three: std::array::from_fn(|_| all.next()), beat }.called(BLOCKS)
}

/// How high the picture of this name is beside the plain one of its kind, whose height a page is laid out
/// for: more than 1 with a hat. 1 until it has been drawn.
pub fn tall(name: &str) -> f32 {
    let Some((_, what)) = name.strip_prefix(MADE).and_then(|n| n.split_once('|')) else { return 1.0 };
    let plain = match what {
        _ if what.starts_with("{\"Head") => HEAD,
        _ if what.starts_with("{\"Bust") => BUST,
        _ if what.starts_with("{\"Robot") => ROBOT,
        _ => return 1.0,
    };
    ABOUT.with_borrow(|all| all.get(name).map_or(1.0, |a| a.size[1] / plain))
}

/// A picture standing on the floor of a box. `high`: that of a plain robot; with a hat it is higher.
#[track_caller]
pub fn standing(ui: &mut Ui, el: El, picture: &str, high: f32) {
    ui.canvas(el, |p, size| {
        let id = p.res.images.get(picture);
        if p.res.images.state(id) != ImageState::Ready {
            return;
        }
        let (w, h) = p.res.images.size(id);
        let high = high * tall(picture);
        let wide = high * w as f32 / h.max(1) as f32;
        p.image(id, rect((size.x - wide) / 2.0, size.y - high, wide, high), Corners::SQUARE, 1.0);
    });
}

/// How much of its frame is drawn on, sideways and upwards, and how wide the picture is for a height of 1:
/// unlike a file it has no air around it. None: it is not there yet, or it is a file.
pub fn part(name: &str) -> Option<[f32; 3]> {
    ABOUT.with_borrow(|all| all.get(name).map(|a| [a.size[0], a.size[1], a.wide]))
}

/// The file that is there until then, or the name itself when it is one.
pub fn flat(name: &str) -> &str {
    name.strip_prefix(MADE).and_then(|n| n.split_once('|')).map_or(name, |n| n.0)
}

/// Over the heads of a podium.
pub fn tops(name: &str) -> Option<[[f32; 2]; 3]> {
    ABOUT.with_borrow(|all| all.get(name).map(|a| a.tops))
}

/// How much of the frame's height a plain robot takes. A test of the program draws them and compares.
pub const HEAD: f32 = 163.0 / 280.0;
pub const BUST: f32 = 192.0 / 252.0;
pub const ROBOT: f32 = 563.0 / 900.0;

/// It is there from now on, or (None) no more.
pub(crate) fn tell(name: &str, drawn: Option<&Drawn>) {
    ABOUT.with_borrow_mut(|all| match drawn {
        Some(d) => {
            let (w, h) = d.picture.size();
            let wide = w as f32 / h.max(1) as f32;
            all.insert(name.into(), About { size: d.size, wide, tops: d.tops });
        }
        None => {
            all.remove(name);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn worn(text: &str) -> Loadout {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn a_plain_head_is_a_file_and_every_other_says_all_there_is_to_draw() {
        assert_eq!(free().len(), 10);
        for name in ["Juniper", "BOT Vex"] {
            let plain = head(name, &worn(r#"{ "back": { "d": "back.cape" }, "hat": { "d": "hat.none" } }"#));
            assert!(crate::files::read(&format!("pictures/{plain}.webp")).is_ok(), "{plain}");
            assert!(crate::files::read(&format!("pictures/{}.webp", bust(name, &Loadout::default()))).is_ok());
        }
        assert_eq!(head("Juniper", &worn(r#"{ "dye": { "d": "skin.sky" } }"#)), "head-27b8ff");
        let text = r##"{ "hat": { "d": "hat.crown", "e": "fx.halo", "t": "#ff0000" }, "face": { "d": "face.visor" },
            "body": { "d": "body.chunk" }, "dye": { "d": "dye.gold" }, "beam": { "d": "rail.red" } }"##;
        let (one, same) = (head("Juniper", &worn(text)), head("Juniper", &worn(text)));
        assert_eq!(one, same, "whatever order a table has its things in");
        let (flat, Portrait::Head(who)) = Portrait::read(&one).unwrap() else { panic!("{one}") };
        assert!(flat.starts_with("head-") && who.looks.iter().count() == 4 && who.looks.get(Slot::Beam).is_none());
        assert_eq!(who.looks.get(Slot::Hat).unwrap().effect.as_deref(), Some("fx.halo"));
        assert_eq!(Portrait::Head(who).called(flat), one);
        assert!(Portrait::read("head-27b8ff").is_none());
    }

    #[test]
    fn a_hat_makes_it_taller() {
        let name = head("Juniper", &worn(r#"{ "hat": { "d": "hat.crown" } }"#));
        assert_eq!((tall(&name), part(&name)), (1.0, None));
        let picture = ImageData::from_rgba(1, 1, vec![255; 4]);
        tell(&name, Some(&Drawn { picture, size: [0.9, HEAD * 1.5], tops: Default::default() }));
        assert!((tall(&name) - 1.5).abs() < 1e-5);
        for name in [bust("Juniper", &worn(r#"{ "hat": { "d": "hat.crown" } }"#)), {
            robot("Juniper", &worn(r#"{ "back": { "d": "back.cape" } }"#), "career/them", None, -0.5, 900)
        }] {
            let picture = ImageData::from_rgba(1, 1, vec![255; 4]);
            tell(&name, Some(&Drawn { picture, size: [0.9, 0.9], tops: Default::default() }));
            assert!(tall(&name) > 1.1, "{name}");
        }
        assert_eq!(part(&name), Some([0.9, HEAD * 1.5, 1.0]));
        tell(&name, None);
        assert_eq!(tall(&name), 1.0);
    }

    #[test]
    fn a_thing_is_as_it_would_be_on_us() {
        let you = Person::of("Juniper", &worn(r#"{ "hat": { "d": "hat.crown" }, "finish": { "d": "gun.gold" } }"#));
        let of = |slot: Slot, text: &str| item(slot, &serde_json::from_str(text).unwrap(), Some(&you));
        assert_eq!(of(Slot::Hat, r#"{ "d": "hat.cap" }"#), "items/hat.cap");
        let hat = of(Slot::Hat, r#"{ "d": "hat.cap", "e": "fx.halo" }"#);
        assert_eq!(flat(&hat), "items/hat.cap");
        assert!(matches!(Portrait::read(&hat), Some((_, Portrait::Item { slot: Slot::Hat, .. }))));
        let golden = Person::of("Juniper", &worn(r#"{ "dye": { "d": "dye.gold" } }"#));
        let wave = item(Slot::Emote, &serde_json::from_str(r#"{ "d": "emote.wave" }"#).unwrap(), Some(&golden));
        let Some((_, Portrait::Item { color, .. })) = Portrait::read(&wave) else { panic!("{wave}") };
        assert_eq!(color, 0x00FF_C94A, "what a dye is first of all");
        let body = of(Slot::Body, &format!(r#"{{ "d": "{}" }}"#, ig_items::all().slot(Slot::Body).bare));
        let Some((_, Portrait::Robot { who, .. })) = Portrait::read(&body) else { panic!("{body}") };
        assert_eq!(who.looks.iter().map(|(slot, _)| slot).collect::<Vec<_>>(), [Slot::Finish]);
        assert!(crate::files::read(&format!("pictures/{}.webp", flat(&body))).is_ok());
        let Some((_, Portrait::Bust(who))) = Portrait::read(&of(Slot::Dye, r#"{ "d": "skin.sky" }"#)) else { panic!() };
        assert!(who.plain() && who.color == 0x0027_B8FF);
        let Some((_, Portrait::Item { on, .. })) = Portrait::read(&of(Slot::Mark, r#"{ "d": "mark.coil", "r": 2 }"#))
        else {
            panic!()
        };
        assert_eq!(on.as_deref(), Some("gun.gold"));
        assert_eq!(item(Slot::Emote, &Look { id: "emote.wave".into(), ..Look::default() }, None), "items/emote.wave");
    }
}
