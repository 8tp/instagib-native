//! Badges and emblems of a player's card, as `tools/medals.mjs` made them: a badge is a picture like any
//! other, an emblem is only how much of each texel it covers, for every card has it in another colour.

use std::collections::HashMap;
use std::sync::OnceLock;

use aim_ui::draw::ImageId;
use aim_ui::prelude::*;

const ALL: &[u8] = include_bytes!("../pictures/emblems.bin");
/// How many texels wide and high an emblem is.
const SIDE: u32 = 72;
/// How high a badge is for its width.
pub const HIGH: f32 = 45.0 / 42.0;

fn piece(id: &str) -> Option<&'static [u8]> {
    static WHERE: OnceLock<HashMap<String, (usize, usize)>> = OnceLock::new();
    // It is part of the program, and a test reads it.
    let all =
        WHERE.get_or_init(|| serde_json::from_str(include_str!("../pictures/emblems.json")).expect("a test reads it"));
    let (at, len) = *all.get(id)?;
    ALL.get(at..at + len)
}

/// Kept for as long as it is shown, so that its name is put together once.
#[derive(Default)]
struct Found(Option<ImageId>);

/// An achievement's badge; a shadow of it while it is not earned.
fn named(feat: &str, earned: bool) -> String {
    format!("medal/{feat}{}", if earned { "" } else { "-off" })
}

pub fn badge(ui: &mut Ui, feat: &str, earned: bool) -> ImageId {
    let id = Id::global(("badge", feat, earned));
    if let Some(found) = ui.memory::<Found>(id).0 {
        return found;
    }
    let found = ui.res.images.get(&named(feat, earned));
    ui.memory::<Found>(id).0 = Some(found);
    found
}

/// An emblem in the colour of the card it is on.
pub fn emblem(ui: &mut Ui, id: &str, color: Color) -> ImageId {
    let hex = color.to_hex();
    let kept = Id::global(("emblem", id, hex));
    if let Some(found) = ui.memory::<Found>(kept).0 {
        return found;
    }
    let name = format!("emblem:{id}:{hex:06x}");
    let images = &mut ui.res.images;
    let found = images.get(&name);
    if images.state(found) == ImageState::Loading {
        let [_, r, g, b] = hex.to_be_bytes();
        let texels = piece(id).map(|all| all.iter().flat_map(|a| [r, g, b, *a]).collect());
        images.set(&name, texels.map(|texels| ImageData::from_rgba(SIDE, SIDE, texels)));
    }
    ui.memory::<Found>(kept).0 = Some(found);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_badge_and_emblem_is_there() {
        #[derive(serde::Deserialize)]
        struct Feats {
            all: Vec<Feat>,
        }
        #[derive(serde::Deserialize)]
        struct Feat {
            id: String,
        }
        let feats: Feats = ig_items::all().part("feats").unwrap();
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/pictures");
        for name in feats.all.iter().flat_map(|f| [true, false].map(|on| named(&f.id, on))) {
            let bytes = std::fs::read(assets.join(format!("{name}.webp"))).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(ImageData::decode(&bytes).unwrap().size().0, 126, "{name}");
        }
        for item in ig_items::all().in_slot(ig_items::Slot::Emblem).filter(|i| !i.free) {
            assert_eq!(piece(&item.id).map(<[u8]>::len), Some((SIDE * SIDE) as usize), "{}", item.id);
        }
    }
}
