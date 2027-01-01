//! Small pictures of robots and things as somebody really has them: heads in a list, a bust beside a
//! name, the best three on their blocks, a gun with its marks. A page asks for one by a name, as for
//! the flat pictures of `assets/pictures`, and that name says all there is to draw. Until the game has
//! drawn it, its plain stand-in is there; nobody waits for one (`src/screens/pictures.ts`).

use std::cell::RefCell;
use std::collections::HashMap;

use aim_ui::prelude::ImageData;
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

impl Person {
    pub fn of(name: &str, looks: &Loadout) -> Person {
        let mut seen = Loadout::default();
        for (slot, look) in looks.iter().filter(|(slot, _)| worn_by(*slot)) {
            if look.id != ig_items::all().slot(slot).bare {
                seen.set(slot, Some(look.clone()));
            }
        }
        // A free colour is no dye.
        let dye = seen.get(Slot::Dye).and_then(|d| color(ig_items::item(&d.id)?.look.get("hex")?.as_str()?));
        let chosen = dye.filter(|c| free().contains(c));
        if chosen.is_some() {
            seen.set(Slot::Dye, None);
        }
        let own = free()[hash(name, 2_166_136_261) as usize % free().len()];
        let spots = if seen.get(Slot::Dye).is_some() { hash(name, 84_696_351) % 9973 } else { 0 };
        Person { looks: seen, color: chosen.unwrap_or(own), spots }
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

/// Somebody's head, for [`crate::kit::image`]. A plain robot has one that is there at once.
pub fn head(name: &str, looks: &Loadout) -> String {
    let who = Person::of(name, looks).but(&[Slot::Back, Slot::Finish, Slot::Mark]);
    let flat = format!("head-{:06x}", who.color);
    if who.plain() { flat } else { Portrait::Head(who).called(&flat) }
}

pub fn bust(name: &str, looks: &Loadout) -> String {
    let who = Person::of(name, looks).but(&[Slot::Back, Slot::Finish, Slot::Mark]);
    let flat = format!("career/bust-{:06x}", who.color);
    if who.plain() { flat } else { Portrait::Bust(who).called(&flat) }
}

/// How high the picture of this name is beside the plain one of its kind, whose height a page is laid out
/// for: more than 1 with a hat. 1 until it has been drawn.
pub fn tall(name: &str) -> f32 {
    let plain = match Portrait::read(name) {
        Some((_, Portrait::Head(_))) => HEAD,
        Some((_, Portrait::Bust(_))) => BUST,
        _ => return 1.0,
    };
    ABOUT.with_borrow(|all| all.get(name).map_or(1.0, |a| a.size[1] / plain))
}

/// How much of its frame is drawn on, sideways and upwards. None: it is not there yet.
pub fn size(name: &str) -> Option<[f32; 2]> {
    ABOUT.with_borrow(|all| all.get(name).map(|a| a.size))
}

/// Over the heads of a podium.
pub fn tops(name: &str) -> Option<[[f32; 2]; 3]> {
    ABOUT.with_borrow(|all| all.get(name).map(|a| a.tops))
}

/// How much of the frame's height the head and the bust of a plain robot take. A test of the program
/// draws both and compares.
pub const HEAD: f32 = 163.0 / 280.0;
pub const BUST: f32 = 192.0 / 252.0;

/// It is there from now on, or (None) no more.
pub(crate) fn tell(name: &str, drawn: Option<&Drawn>) {
    ABOUT.with_borrow_mut(|all| match drawn {
        Some(d) => _ = all.insert(name.into(), About { size: d.size, tops: d.tops }),
        None => _ = all.remove(name),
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
        assert_eq!((tall(&name), size(&name)), (1.0, None));
        let picture = ImageData::from_rgba(1, 1, vec![255; 4]);
        tell(&name, Some(&Drawn { picture, size: [0.9, HEAD * 1.5], tops: Default::default() }));
        assert!((tall(&name) - 1.5).abs() < 1e-5);
        tell(&name, None);
        assert_eq!(tall(&name), 1.0);
    }
}
