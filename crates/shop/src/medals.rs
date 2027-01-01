//! Badges and emblems of a player's card, from `pictures/medals.bin` (`tools/medals.mjs`).

use std::collections::HashMap;
use std::sync::OnceLock;

use aim_ui::draw::ImageId;
use aim_ui::prelude::*;

const ALL: &[u8] = include_bytes!("../pictures/medals.bin");
/// How many texels wide and high an emblem is.
const SIDE: u32 = 72;
/// How high a badge is for its width.
pub const HIGH: f32 = 45.0 / 42.0;

fn piece(id: &str) -> Option<&'static [u8]> {
    static WHERE: OnceLock<HashMap<String, (usize, usize)>> = OnceLock::new();
    // It is part of the program, and a test reads it.
    let all =
        WHERE.get_or_init(|| serde_json::from_str(include_str!("../pictures/medals.json")).expect("a test reads it"));
    let (at, len) = *all.get(id)?;
    ALL.get(at..at + len)
}

/// Kept for as long as it is shown, so that its name is put together once.
#[derive(Default)]
struct Found(Option<ImageId>);

fn find(ui: &mut Ui, id: Id, name: impl FnOnce() -> String, make: impl FnOnce() -> Option<ImageData>) -> ImageId {
    if let Some(found) = ui.memory::<Found>(id).0 {
        return found;
    }
    let name = name();
    let images = &mut ui.res.images;
    let found = images.get(&name);
    if images.state(found) == ImageState::Loading {
        images.set(&name, make());
    }
    ui.memory::<Found>(id).0 = Some(found);
    found
}

/// An achievement's badge; a shadow of it while it is not earned.
pub fn badge(ui: &mut Ui, feat: &str, earned: bool) -> ImageId {
    let name = || if earned { feat.to_owned() } else { format!("{feat}/off") };
    find(
        ui,
        Id::global(("badge", feat, earned)),
        || format!("badge:{}", name()),
        || ImageData::decode(piece(&name())?).ok(),
    )
}

/// An emblem in the colour of the card it is on.
pub fn emblem(ui: &mut Ui, id: &str, color: Color) -> ImageId {
    let hex = color.to_hex();
    let make = || {
        let [_, r, g, b] = hex.to_be_bytes();
        let texels = piece(id)?.iter().flat_map(|a| [r, g, b, *a]).collect();
        Some(ImageData::from_rgba(SIDE, SIDE, texels))
    };
    find(ui, Id::global(("emblem", id, hex)), || format!("emblem:{id}:{hex:06x}"), make)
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
        for id in feats.all.iter().flat_map(|f| [f.id.clone(), format!("{}/off", f.id)]) {
            let data = piece(&id).and_then(|bytes| ImageData::decode(bytes).ok()).unwrap_or_else(|| panic!("{id}"));
            assert_eq!(data.size().0, 126, "{id}");
        }
        for item in ig_items::all().in_slot(ig_items::Slot::Emblem).filter(|i| !i.free) {
            assert_eq!(piece(&item.id).map(<[u8]>::len), Some((SIDE * SIDE) as usize), "{}", item.id);
        }
    }
}
