//! What one `Ui` has shaped and drawn, for another to have ready before it is asked for. A page
//! that opens for the first time shapes a hundred strings and draws as many letters and icons,
//! which takes longer than a frame. Piece by piece beforehand nobody notices.

use parley::FontData;

use super::{Glyphs, Key};
use crate::draw::atlas::Atlas;
use crate::draw::vector::{IconAt, PathAt};
use crate::geom::Vec2;
use crate::text::{Lang, StyleBits, TextEngine, TextStyle};
use crate::ui::Ui;
use crate::ui::id::Id;

struct Line {
    text: String,
    /// Where each piece ends.
    spans: Vec<(u32, TextStyle)>,
    lang: Lang,
    /// Widths it was broken for, and the most lines.
    wraps: Vec<(f32, u16)>,
}

/// Strings, letters and icons, without anything of the `Ui` they come from.
#[derive(Default)]
pub struct Drawn {
    scale: f32,
    /// Of drawings and scroll boxes.
    sizes: Vec<(Id, Vec2)>,
    /// Fonts that were brought along. They come first, for the strings that are set in them.
    families: Vec<(String, &'static [u8])>,
    baselines: Vec<(StyleBits, f32)>,
    lines: Vec<Line>,
    numbers: Vec<(TextStyle, char)>,
    fonts: Vec<(FontData, Vec<i16>)>,
    glyphs: Vec<Key>,
    icons: Vec<IconAt>,
    paths: Vec<PathAt>,
}

impl Drawn {
    /// How many pieces there are for `make_ready`, but for what goes over all at once.
    pub fn len(&self) -> usize {
        self.families.len()
            + self.lines.len()
            + self.numbers.len()
            + self.glyphs.len()
            + self.icons.len()
            + self.paths.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0 && self.sizes.is_empty() && self.baselines.is_empty()
    }
}

impl Ui {
    /// Everything this one has at hand.
    pub fn drawn(&self) -> Drawn {
        let text = &self.res.text;
        let font = |i: &super::Instance| (i.font.clone(), i.coords.clone());
        Drawn {
            scale: self.scale(),
            sizes: self.sizes.iter().map(|(id, size)| (*id, *size)).collect(),
            families: text.added.clone(),
            baselines: text
                .struts
                .iter()
                .map(|(style, down)| (*style, *down))
                .collect(),
            lines: text.lines(),
            numbers: text.number_letters(self.scale()),
            fonts: text.glyphs.instances.iter().map(font).collect(),
            glyphs: text
                .glyphs
                .glyphs
                .iter()
                .filter(|g| g.slot.is_some() || g.empty)
                .map(|g| g.key)
                .collect(),
            icons: self.res.vectors.drawn.clone(),
            paths: self.res.vectors.paths.clone(),
        }
    }

    /// Makes one more piece ready and takes it off the list. False when none is left, or when
    /// they are for another scale.
    pub fn make_ready(&mut self, from: &mut Drawn) -> bool {
        if from.scale != self.scale() {
            return false;
        }
        let res = &mut self.res;
        if !from.sizes.is_empty() {
            self.sizes.extend(from.sizes.drain(..));
        } else if !from.baselines.is_empty() {
            res.text.struts.extend(from.baselines.drain(..));
        } else if let Some((family, file)) = from.families.pop() {
            res.text.add_font(&family, file);
        } else if let Some(line) = from.lines.pop() {
            res.text.ready(&line, from.scale);
        } else if let Some((style, letter)) = from.numbers.pop() {
            let face = res.text.number_face(style, from.scale);
            res.text.digit(face, letter);
        } else if let Some(key) = from.glyphs.pop() {
            let (font, coords) = &from.fonts[key.instance as usize];
            res.text
                .glyphs
                .ready(font, coords, key, &mut res.masks, &mut res.colors);
        } else if let Some(icon) = from.icons.pop() {
            res.vectors.ready(icon, &mut res.masks);
        } else if let Some(path) = from.paths.pop() {
            res.vectors.path_ready(path, &mut res.masks);
        } else {
            return false;
        }
        true
    }
}

impl TextEngine {
    fn lines(&self) -> Vec<Line> {
        let live = self.entries.iter().filter(|e| e.live);
        live.map(|e| Line {
            text: e.text.clone(),
            spans: e.spans.clone(),
            lang: e.lang,
            wraps: e
                .wraps
                .iter()
                .map(|w| (f32::from_bits(w.key.0), w.key.1))
                .collect(),
        })
        .collect()
    }

    fn ready(&mut self, line: &Line, scale: f32) {
        let mut start = 0;
        let piece = |(end, style): &(u32, TextStyle)| {
            let from = std::mem::replace(&mut start, *end as usize);
            (&line.text[from..*end as usize], *style)
        };
        let spans: Vec<(&str, TextStyle)> = line.spans.iter().map(piece).collect();
        let usual = std::mem::replace(&mut self.lang, line.lang);
        let id = self.shape(&spans);
        for (width, max_lines) in &line.wraps {
            let wrap = self.wrap_index(id, *width, *max_lines);
            self.placed(id, wrap, scale);
        }
        self.lang = usual;
    }
}

impl Glyphs {
    fn ready(
        &mut self,
        font: &FontData,
        coords: &[i16],
        key: Key,
        masks: &mut Atlas,
        colors: &mut Atlas,
    ) {
        let instance = self.instance(font, coords);
        let glyph = self.find(Key { instance, ..key });
        self.quad(glyph, masks, colors);
    }
}

#[cfg(test)]
mod tests {
    use crate::prelude::*;
    use crate::ui::Options;

    fn page(ui: &mut Ui) {
        col().width(300.0).show(ui, |ui| {
            text("Leaderboard", theme::HEADING).show(ui);
            text(
                "A longer line that does not fit into three hundred pixels",
                theme::BODY,
            )
            .show(ui);
            line(
                "One that is cut off because it is much too long for it",
                theme::BODY,
            )
            .show(ui);
            number("12,345 cm", theme::NUM_S).show(ui);
            icon(crate::icons::EYE, 18.0).show(ui);
        });
    }

    fn fresh() -> Ui {
        let mut ui = Ui::new(Options {
            system_fonts: false,
        });
        ui.set_window(800, 600, 1.25);
        ui
    }

    #[test]
    fn a_page_that_was_made_ready_shapes_and_draws_nothing() {
        let mut twin = fresh();
        twin.frame(1.0, page);
        let mut drawn = twin.drawn();
        assert!(drawn.len() > 40, "{}", drawn.len());

        let mut ui = fresh();
        ui.frame(1.0, |_| {});
        while ui.make_ready(&mut drawn) {}
        let before = (ui.stats(), ui.res.vectors.rasterised);
        ui.invalidate();
        ui.frame(2.0, page);
        let after = (ui.stats(), ui.res.vectors.rasterised);
        assert_eq!(after.0.shaped, before.0.shaped);
        assert_eq!(after.0.rasterised, before.0.rasterised, "no letter");
        assert_eq!(after.1, before.1, "no icon");
    }

    /// What the app does not bring along comes from a file of the system, if it has one.
    #[test]
    fn letters_of_the_systems_fonts_are_ready_as_well() {
        let page = |ui: &mut Ui| _ = text("한국어 ไทย ハルカ Привет", theme::BODY).show(ui);
        let fresh = || {
            let mut ui = Ui::new(Options { system_fonts: true });
            ui.set_window(800, 600, 1.0);
            ui
        };
        let (mut twin, mut ui) = (fresh(), fresh());
        twin.frame(1.0, page);
        let mut drawn = twin.drawn();
        while ui.make_ready(&mut drawn) {}
        let before = ui.stats();
        ui.frame(2.0, page);
        let after = ui.stats();
        assert_eq!(
            (after.shaped, after.rasterised),
            (before.shaped, before.rasterised)
        );
    }

    #[test]
    fn another_scale_is_another_matter() {
        let mut twin = fresh();
        twin.frame(1.0, page);
        let mut drawn = twin.drawn();
        let mut ui = fresh();
        ui.set_window(800, 600, 1.0);
        assert!(!ui.make_ready(&mut drawn) && !drawn.is_empty());
    }
}
