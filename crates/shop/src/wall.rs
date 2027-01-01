//! Tiles on a wall that is longer than the window: only those in view are built, and the chosen one
//! last, because it covers what is below it.

use aim_ui::prelude::*;

/// Where each tile is, and how large the whole is.
#[derive(Clone, Debug, Default)]
pub struct Laid {
    pub spots: Vec<Rect>,
    pub size: Vec2,
}

impl Laid {
    /// In rows of so many, each as high as its highest tile, and the tiles as wide as `w` with `gap`
    /// between them.
    pub fn rows(columns: usize, w: f32, gap: f32, heights: impl IntoIterator<Item = f32>) -> Laid {
        let heights: Vec<f32> = heights.into_iter().collect();
        let (mut spots, mut y) = (Vec::with_capacity(heights.len()), 0.0);
        for row in heights.chunks(columns) {
            let high = row.iter().copied().fold(0.0, f32::max);
            spots.extend(row.iter().enumerate().map(|(i, h)| rect(i as f32 * (w + gap), y, w, *h)));
            y += high;
        }
        Laid { spots, size: vec2(columns as f32 * (w + gap) - gap, y) }
    }

    /// Another wall under this one. It may reach into it a little.
    pub fn add(&mut self, under: Laid, gap: f32) {
        let y = if self.spots.is_empty() { 0.0 } else { self.size.y + gap };
        self.spots.extend(under.spots.into_iter().map(|r| r.translate(vec2(0.0, y))));
        self.size = vec2(self.size.x.max(under.size.x), y + under.size.y);
    }

    /// Four to a row, as in the locker and on the market.
    pub fn four(heights: impl IntoIterator<Item = f32>) -> Laid {
        Laid::rows(4, 184.0, 11.9, heights)
    }
}

/// The wall itself, in something that scrolls (`scroll`) and has it `top` under its beginning.
/// `open`: the chosen one, and the id of its tile.
pub struct Wall<'a> {
    pub scroll: Id,
    pub top: f32,
    pub laid: &'a Laid,
    pub open: Option<(usize, Id)>,
}

impl Wall<'_> {
    pub fn show(&self, ui: &mut Ui, build: impl FnMut(&mut Ui, usize, Vec2)) {
        self.with(ui, |_| false, build);
    }

    /// `over`: several are chosen, and each may reach into what is below it.
    pub fn with(&self, ui: &mut Ui, over: impl Fn(usize) -> bool, mut build: impl FnMut(&mut Ui, usize, Vec2)) {
        let s = ui.scroll_state(self.scroll);
        let high = if s.view.y > 0.0 { s.view.y } else { ui.window().y };
        // A row more at both ends, so that the keys find the next one.
        let (from, to) = (s.offset.y - self.top - 240.0, s.offset.y - self.top + high + 240.0);
        let (spots, mut size) = (&self.laid.spots, self.laid.size);
        let open = self.open.filter(|(i, _)| *i < spots.len());
        if let Some((i, id)) = open {
            let tall = ui.rect_of(id).map_or(0.0, |r| r.h);
            size.y = size.y.max(spots[i].y + tall);
        }
        block().size(size.x, size.y).rigid().show(ui, |ui| {
            for late in [false, true] {
                for (i, at) in spots.iter().enumerate() {
                    let here = at.y + at.h > from && at.y < to;
                    if here && over(i) == late && open.is_none_or(|(o, _)| o != i) {
                        build(ui, i, at.origin());
                    }
                }
            }
            if let Some((i, _)) = open {
                build(ui, i, spots[i].origin());
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_is_as_high_as_its_highest() {
        // Four pieces of a card, then one more next to a hat.
        let laid = Laid::four([172.0, 172.0, 172.0, 172.0, 172.0, 214.0, 214.0]);
        assert!((laid.size.x - 771.7).abs() < 1e-3);
        assert_eq!(laid.size.y, 172.0 + 214.0);
        assert!((laid.spots[6].x - 2.0 * 195.9).abs() < 1e-3);
        assert_eq!((laid.spots[5].y, laid.spots[4].h), (172.0, 172.0));
    }
}
