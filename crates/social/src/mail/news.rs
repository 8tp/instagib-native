//! What's new: the last big update as pictures, everything else as a line that opens. All of it comes
//! from `src/game/whats-new.ts`. `src/screens/live/News.tsx`, `mail.css`.

use std::collections::HashSet;

use aim_ui::prelude::*;
use ig_shell::Cx;
use ig_shell::kit::{self, CONTROL, CREAM, LABEL_L, ROUND, Room, slab, symbols};
use serde::{Deserialize, Serialize};

use crate::known::{Entry, Tile, known};
use crate::parts::{self, FEET};
use ig_shell::when;

/// Which version's page was opened last.
const KEPT: &str = "news";
const GAP: f32 = 14.0;
const NIGHT: Color = Color::hex(0x241630);

#[derive(Debug, Deserialize)]
struct Live {
    /// Only there when it is closed.
    hall: Option<bool>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Kept {
    version: String,
}

/// The update that is told with pictures, by its place in the list.
fn now() -> Option<(usize, &'static Entry)> {
    known().news.iter().enumerate().find(|(_, v)| !v.tiles.is_empty())
}

#[derive(Default)]
pub struct News {
    /// What was written down, once it was read.
    kept: Option<String>,
    /// The lines that are open.
    open: HashSet<String>,
    /// This one was just opened: its lines have to come into view.
    show: Option<Id>,
}

impl News {
    /// Nobody has opened this version's page yet.
    pub fn due(&mut self, cx: &Cx) -> bool {
        let kept = self.kept.get_or_insert_with(|| cx.keep.read::<Kept>(KEPT).version);
        now().is_some_and(|(_, v)| v.id != *kept)
    }

    pub fn seen(&mut self, cx: &Cx) {
        if let Some((_, v)) = now().filter(|_| self.due(cx)) {
            cx.keep.write(KEPT, &Kept { version: v.id.clone() });
            self.kept = Some(v.id.clone());
        }
    }

    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, at: Room, top: f32) {
        let Some((nth, v)) = now() else { return };
        let hall = cx.desk.get::<Live>("/live").now.is_none_or(|l| l.hall != Some(false));
        let told = |words: &str| hall || !known().about_the_hall(words);
        let wide = at.w - 2.0 * at.edge;
        let id = Id::global(("people-scroll", "news"));
        if let Some(r) = self.show.take().and_then(|id| ui.rect_of(id)) {
            let s = ui.scroll_state(id);
            let y = r.y - top + 8.0 + s.offset.y;
            ui.scroll_to_show(id, rect(0.0, y, r.w, r.h), 44.0);
        }
        let el = col().inset(at.edge - 16.0, top - 8.0, at.edge - 24.0, 0.0).pads(16.0, 8.0, 24.0, 44.0);
        parts::scroller(ui, "news", el, |ui| {
            row().gap(20.0).align(Align::End).rigid().show(ui, |ui| {
                let (title, style) = kit::name_big(&v.title, 52.0);
                kit::on_picture(&title, style).show(ui);
                let (id, style) = kit::name_big(&v.id, 31.0);
                let faint = CREAM.alpha(0.8);
                row().pads(0.0, 0.0, 0.0, 4.0).show(ui, |ui| _ = kit::on_picture(&id, style).color(faint).show(ui));
            });
            let tiles: Vec<&Tile> = v.tiles.iter().filter(|t| told(&t.name)).collect();
            self::tiles(ui, &tiles, wide);
            if let Some(also) = v.also.as_deref() {
                row().pads(0.0, 16.0, 0.0, 0.0).rigid().show(ui, |ui| {
                    kit::on_picture(also, TextStyle { line_height: 1.3, ..CONTROL }).max_lines(4).show(ui);
                });
            }
            col().width(669.0).rigid().gap(GAP).pads(0.0, 26.0, 0.0, 0.0).show(ui, |ui| {
                self.more(ui, "Also changed", None, v.changed.iter().chain(&v.fixed));
                for (_, v) in known().news.iter().enumerate().filter(|(i, _)| *i != nth) {
                    let added = v.added.iter().filter(|l| told(l));
                    let title = format!("{}  {}", v.id, v.title);
                    self.more(ui, &title, Some(&v.date), added.chain(&v.changed).chain(&v.fixed));
                }
            });
        });
    }

    fn more<'a>(&mut self, ui: &mut Ui, title: &str, date: Option<&str>, lines: impl Iterator<Item = &'a String>) {
        let id = Id::global(("news-more", title));
        let open = self.open.contains(title);
        let day = date.map(when::day_of);
        col().id(id).show(ui, |ui| {
            let one = slab(title).key(title).sym(if open { symbols::DOWN } else { symbols::NEXT }).small();
            let one = day.iter().fold(one, |one, day| one.count(day));
            let r = one.show(ui);
            if r.clicked {
                if open {
                    self.open.remove(title);
                } else {
                    self.open.insert(title.to_owned());
                    self.show = Some(id);
                }
                ui.again();
            }
            if open {
                col().gap(7.0).pads(40.0, 16.0, 16.0, 8.0).show(ui, |ui| {
                    for l in lines {
                        text(l, TextStyle { line_height: 1.3, ..CONTROL }).color(CREAM).show(ui);
                    }
                });
            }
        });
    }
}

/// Column, row, and how many of each. The first one is shown big, the last one fills its row.
fn places(n: usize) -> (usize, Vec<[usize; 4]>) {
    let columns = if n == 3 { 3 } else { 5 };
    let mut out = vec![[0, 0, 2, 2]];
    let mut at = (2, 0);
    for i in 1..n {
        if at.0 == columns {
            // Beside the big one there are two rows.
            at = (if at.1 == 0 { 2 } else { 0 }, at.1 + 1);
        }
        let wide = if i + 1 == n { columns - at.0 } else { 1 };
        out.push([at.0, at.1, wide, 1]);
        at.0 += wide;
    }
    (columns, out)
}

fn tiles(ui: &mut Ui, all: &[&Tile], wide: f32) {
    let (columns, places) = places(all.len());
    let high = if columns == 3 { 212.0 } else { 138.0 };
    let one = (wide - GAP * (columns - 1) as f32) / columns as f32;
    let rows = places.iter().map(|p| p[1] + p[3]).max().unwrap_or(0) as f32;
    block().size(wide, rows * (high + GAP) - GAP).rigid().margin_top(16.0).show(ui, |ui| {
        for (i, (t, [x, y, w, h])) in all.iter().zip(places).enumerate() {
            let span = |n: usize, one: f32| n as f32 * (one + GAP) - GAP;
            let at = rect(x as f32 * (one + GAP), y as f32 * (high + GAP), span(w, one), span(h, high));
            tile(ui, t, at, i == 0);
        }
    });
}

fn tile(ui: &mut Ui, t: &Tile, at: Rect, first: bool) {
    let el = block().key(&t.name).at(at.x, at.y).size(at.w, at.h).corners(ROUND).fill(kit::cloth(kit::Tone::Plum).face);
    el.show(ui, |ui| {
        // A picture that is cut shows more of its upper half.
        super::letter::filling(ui, block().cover(), t.picture(), ROUND, if at.w > at.h * 2.0 { 0.26 } else { 0.5 });
        let (over, side, foot) = if first { (80.0, 24.0, 20.0) } else { (46.0, 16.0, 13.0) };
        let (name, line_) = if first { (52.0, LABEL_L) } else { (30.0, CONTROL) };
        let text = name + 3.0 + line_.size * 1.15;
        ui.canvas(block().inset(0.0, Len::Auto, 0.0, 0.0).height(over + text + foot), |p, size| {
            p.gradient(size.to_rect(), FEET, 180.0, &[(0.0, NIGHT.alpha(0.0)), (1.0, NIGHT.alpha(0.86))]);
        });
        col().inset(side, Len::Auto, side, foot).gap(3.0).show(ui, |ui| {
            let (words, style) = kit::name_big(&t.name, name);
            kit::on_picture(&words, TextStyle { line_height: 1.0, ..style }).show(ui);
            kit::on_picture(&t.line, TextStyle { line_height: 1.15, ..line_ }).max_lines(2).show(ui);
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pictures_fill_their_rows() {
        assert_eq!(places(3), (3, vec![[0, 0, 2, 2], [2, 0, 1, 1], [2, 1, 1, 1]]));
        for n in [3, 11, 12, 13, 14, 15, 16, 17] {
            let (columns, all) = places(n);
            let rows = all.iter().map(|p| p[1] + p[3]).max().unwrap();
            let covered: usize = all.iter().map(|p| p[2] * p[3]).sum();
            assert_eq!((all.len(), covered), (n, columns * rows), "{n}");
        }
    }
}
