//! The fonts that names can be written in: `src/ui/name-font.ts` and `PlayerName.tsx`. A name in its own
//! font is never wider than in the usual one, and its row stays as high as it was.

use std::sync::OnceLock;

use aim_ui::color::Color;
use aim_ui::text::{Face, TextEngine, TextStyle};
use ig_items::{Loadout, Slot};

/// One of them.
#[derive(Debug, PartialEq, serde::Deserialize)]
pub struct NameFont {
    pub id: String,
    face: String,
    /// How large it is drawn beside the usual one, so that no name is higher than another.
    tall: f32,
    /// For `Face::Own`: letters it lacks come from the usual one.
    #[serde(skip)]
    family: String,
}

impl NameFont {
    /// How large a name is drawn in it, 1 as in the usual one. `usual` and `own` are how wide the name is
    /// in both at the same size.
    fn fit(&self, usual: f32, own: f32) -> f32 {
        if usual > 0.0 && own > 0.0 { self.tall.min(usual / own) } else { self.tall }
    }

    /// What `usual` becomes for this name.
    pub fn style(&'static self, text: &mut TextEngine, name: &str, usual: TextStyle) -> TextStyle {
        let own = TextStyle { face: Face::Own(&self.family), tracking: 0.0, ..usual };
        let mut wide = |style| {
            let id = text.shape(&[(name, style)]);
            text.measure(id, f32::INFINITY, 0).x
        };
        let fit = self.fit(wide(usual), wide(own)).max(0.1);
        let size = quarters(usual.size * fit);
        TextStyle { size, line_height: usual.line_height * usual.size / size.max(0.25), ..own }
    }
}

/// The height of letters in whole quarters of a pixel. What comes nearer is another size in every frame, and
/// would be shaped, cut and kept anew each time.
pub fn quarters(size: f32) -> f32 {
    (size * 4.0).floor() / 4.0
}

fn all() -> &'static [NameFont] {
    static ALL: OnceLock<Vec<NameFont>> = OnceLock::new();
    ALL.get_or_init(|| {
        let text = include_str!("../../../assets/looks/names.json");
        // It is part of the program, and a test reads it.
        let mut all: Vec<NameFont> = serde_json::from_str(text).expect("the exporter writes it");
        for f in &mut all {
            f.family = format!("name {}, Sofia Sans Condensed", f.face);
        }
        all
    })
}

/// By its id, as "font.pixel". None: the usual one.
pub fn font(id: &str) -> Option<&'static NameFont> {
    all().iter().find(|f| f.id == id)
}

/// The colour of somebody's name, if they have one of their own.
pub fn color_of(looks: &Loadout) -> Option<Color> {
    let item = ig_items::item(&looks.get(Slot::NameColor)?.id).filter(|i| i.slot == Slot::NameColor && !i.free)?;
    Color::parse(item.look.get("color")?.as_str()?)
}

/// The one somebody has on.
pub fn font_of(looks: &Loadout) -> Option<&'static NameFont> {
    font(&looks.get(Slot::NameFont)?.id)
}

/// `usual`, or what it becomes for this name in this font.
pub fn style(text: &mut TextEngine, name: &str, font: Option<&'static NameFont>, usual: TextStyle) -> TextStyle {
    font.map_or(usual, |f| f.style(text, name, usual))
}

/// Reads the fonts, once and before the first name is written. One that is missing is written in the usual
/// font.
pub fn bring(text: &mut TextEngine) {
    for f in all() {
        if let Ok(file) = crate::files::read(&format!("fonts/names/{}.ttf", f.face)) {
            // They are needed as long as the program runs.
            text.add_font(&format!("name {}", f.face), file.leak());
        }
    }
}

#[cfg(test)]
mod tests {
    use aim_ui::{Options, Ui};

    use super::*;
    use crate::kit;

    #[test]
    fn a_name_in_its_own_font_is_no_wider_and_no_higher() {
        let mut ui = Ui::new(Options { system_fonts: false });
        let text = &mut ui.res.text;
        bring(text);
        for f in all() {
            for name in ["Kettle", "xX_Sniper_Xx", "iii", "WWWWWWWW"] {
                let usual = kit::words(40.0);
                let own = f.style(text, name, usual);
                let (a, b) = (text.shape(&[(name, usual)]), text.shape(&[(name, own)]));
                let (a, b) = (text.measure(a, f32::INFINITY, 0), text.measure(b, f32::INFINITY, 0));
                assert!(b.x <= a.x + 0.5 && (b.y - a.y).abs() < 1.0, "{name} in {}: {b:?}, {a:?}", f.id);
            }
        }
        // Every one that can be owned is here, with its file.
        for f in all() {
            assert!(crate::files::read(&format!("fonts/names/{}.ttf", f.face)).is_ok(), "{}", f.id);
        }
        assert!(
            all().len() >= 9
                && ig_items::all().in_slot(Slot::NameFont).filter(|i| !i.free).all(|i| font(&i.id).is_some())
        );
    }
}
