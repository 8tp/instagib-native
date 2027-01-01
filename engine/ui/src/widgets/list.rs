//! Lists and tables. Only the rows in view are built, so ten thousand cost as much as thirty.

use super::text::line;
use crate::color::Color;
use crate::draw::Shadow;
use crate::geom::rect;
use crate::input::{Cue, NamedKey};
use crate::theme;
use crate::ui::Ui;
use crate::ui::id::Id;
use crate::ui::layout::{Layoutable, Len, Track};
use crate::ui::node::{El, Widget, block, col, row};
use std::panic::Location;

/// One column of a table. Tracks must be `Px` or `Fr`, so all rows line up.
#[derive(Clone, Copy, Debug)]
pub struct Column {
    label: &'static str,
    track: Track,
    right: bool,
}

pub const fn column(label: &'static str, track: Track) -> Column {
    Column {
        label,
        track,
        right: false,
    }
}

impl Column {
    /// For numbers: the head stands on the right.
    pub const fn right(mut self) -> Column {
        self.right = true;
        self
    }
}

pub struct List<'a> {
    el: El,
    count: usize,
    row_h: f32,
    gap: f32,
    pad: f32,
    columns: &'a [Column],
    labels: Option<&'a [&'a str]>,
    selected: Option<&'a mut Option<usize>>,
    cursor: Option<usize>,
    reveal: bool,
    own: Option<usize>,
    edge: Option<&'a dyn Fn(usize) -> Color>,
    fill: Color,
    fade: f32,
    heads: &'a [usize],
    head_h: f32,
    to_read: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ListResponse {
    pub clicked: Option<usize>,
    /// Double-clicked, or Enter on the selected row.
    pub activated: Option<usize>,
    /// The selection moved to this row.
    pub selected: Option<usize>,
    pub hovered: Option<usize>,
}

/// A list of `count` rows, each `row_h` tall. `show` gets a closure that builds one row.
pub fn list<'a>(count: usize, row_h: f32) -> List<'a> {
    List {
        el: col(),
        count,
        row_h,
        gap: 0.0,
        pad: 12.0,
        columns: &[],
        labels: None,
        selected: None,
        cursor: None,
        reveal: false,
        own: None,
        edge: None,
        fill: Color::TRANSPARENT,
        fade: 0.0,
        heads: &[],
        head_h: 0.0,
        to_read: false,
    }
}

/// A list with a head and lined-up cells: the n-th child of a row stands in the n-th column.
pub fn table<'a>(columns: &'a [Column], count: usize, row_h: f32) -> List<'a> {
    List {
        columns,
        ..list(count, row_h)
    }
}

impl Widget for List<'_> {
    fn el_mut(&mut self) -> &mut El {
        &mut self.el
    }
}

impl<'a> List<'a> {
    /// Rows can be chosen with the pointer, the arrows, Page Up and Down, Home and End.
    pub fn select(mut self, selected: &'a mut Option<usize>) -> Self {
        self.selected = Some(selected);
        self
    }
    /// Highlights a row that something else controls; `reveal` scrolls it into view.
    pub fn cursor(mut self, at: usize, reveal: bool) -> Self {
        (self.cursor, self.reveal) = (Some(at), reveal);
        self
    }
    /// The player's own row: marked, and kept at the edge while it is scrolled away.
    pub fn own(mut self, at: Option<usize>) -> Self {
        self.own = at;
        self
    }
    /// The colour of the bar at each row's left edge.
    pub fn edge(mut self, f: &'a dyn Fn(usize) -> Color) -> Self {
        self.edge = Some(f);
        self
    }
    /// Rows with their own fill and a gap, for the boards.
    pub fn board(mut self) -> Self {
        (self.fill, self.gap) = (theme::row(), 2.0);
        self
    }
    /// Softens the end of the list over this height while there is more below.
    pub fn fade(mut self, height: f32) -> Self {
        self.fade = height;
        self
    }
    /// Column heads in the player's language, in place of the ones in the columns.
    pub fn labels(mut self, labels: &'a [&'a str]) -> Self {
        self.labels = Some(labels);
        self
    }

    /// Rows that are only headings, in rising order, and how tall they are. They cannot be
    /// chosen.
    pub fn headings(mut self, rows: &'a [usize], height: f32) -> Self {
        (self.heads, self.head_h) = (rows, height);
        self
    }

    /// Rows of text: nothing lights up under the pointer.
    pub fn to_read(mut self) -> Self {
        (self.to_read, self.pad) = (true, 0.0);
        self
    }

    fn pitch(&self) -> f32 {
        self.row_h + self.gap
    }
    fn is_heading(&self, i: usize) -> bool {
        self.heads.binary_search(&i).is_ok()
    }
    /// Where a row starts, in pixels from the top.
    fn top(&self, i: usize) -> f32 {
        let heads = self.heads.partition_point(|h| *h < i);
        i as f32 * self.pitch() - heads as f32 * (self.row_h - self.head_h)
    }
    /// The first row that ends below `y`.
    fn row_at(&self, y: f32) -> usize {
        let (mut lo, mut hi) = (0, self.count);
        while lo < hi {
            let mid = (lo + hi) / 2;
            if self.top(mid + 1) <= y {
                lo = mid + 1
            } else {
                hi = mid
            }
        }
        lo
    }
    /// The next row in a direction that can be chosen.
    fn beside(&self, from: usize, down: bool) -> Option<usize> {
        let next = |i: usize| {
            if down {
                Some(i + 1).filter(|i| *i < self.count)
            } else {
                i.checked_sub(1)
            }
        };
        let mut at = next(from)?;
        while self.is_heading(at) {
            at = next(at)?;
        }
        Some(at)
    }
    fn tracks(&self) -> ([Track; 8], usize) {
        let mut t = [Track::Auto; 8];
        for (to, c) in t.iter_mut().zip(self.columns) {
            *to = c.track;
        }
        (t, self.columns.len().min(8))
    }

    #[track_caller]
    pub fn show(mut self, ui: &mut Ui, mut build: impl FnMut(&mut Ui, usize)) -> ListResponse {
        let el = std::mem::replace(&mut self.el, block());
        let id = el.resolve_id(ui, Location::caller());
        let body = id.child("body");
        let mut out = ListResponse::default();
        self.keys(ui, id, body, &mut out);
        let (first, end) = self.visible(ui, body);
        let mut el = el.id(id);
        // It scrolls, so it gives way instead of pushing its parent open.
        if el.style.min[1] == Len::Auto {
            el = el.min_height(0.0);
        }
        if self.selected.is_some() {
            el = el.focusable().hoverable().quiet_focus();
        }
        el.show(ui, |ui| {
            self.head(ui);
            let scroll = block().id(body).expand(1.0).min_height(0.0).scroll_y();
            let scroll = if self.fade > 0.0 {
                scroll.fade_edges(0.0, 0.0, 0.0, self.fade)
            } else {
                scroll
            };
            scroll.show(ui, |ui| {
                block()
                    .height((self.top(self.count) - self.gap).max(0.0))
                    .width(1.0)
                    .rigid()
                    .leaf(ui);
                for i in first..end {
                    let at = row().inset(0.0, self.top(i), 0.0, Len::Auto).key(i);
                    if self.is_heading(i) {
                        at.height(self.head_h)
                            .pad_x(self.pad)
                            .show(ui, |ui| build(ui, i));
                        continue;
                    }
                    if self.to_read {
                        at.height(self.row_h).show(ui, |ui| build(ui, i));
                        continue;
                    }
                    self.row(ui, at, id, i, &mut out, &mut build);
                }
            });
            self.sticky(ui, id, body, &mut out, &mut build);
        });
        if let (Some(i), Some(s)) = (out.clicked, self.selected.as_deref_mut())
            && *s != Some(i)
        {
            (*s, out.selected) = (Some(i), Some(i));
            ui.cue(Cue::Select);
        }
        out
    }

    fn keys(&mut self, ui: &mut Ui, id: Id, body: Id, out: &mut ListResponse) {
        let mut reveal = self.cursor.filter(|_| self.reveal);
        let page = (ui.scroll_state(body).view.y / self.pitch())
            .floor()
            .max(1.0) as usize;
        if ui.focus == Some(id)
            && self.count > 0
            && let Some(now) = self.selected.as_deref().copied()
        {
            let last = self.count - 1;
            let from = now.unwrap_or(0).min(last);
            let settle = |i: usize| {
                if self.is_heading(i) {
                    self.beside(i, true).or(self.beside(i, false))
                } else {
                    Some(i)
                }
            };
            let mut to = now;
            ui.take_key(|k| {
                let next = match () {
                    () if k.is(NamedKey::ArrowDown) && now.is_none() => settle(0),
                    () if k.is(NamedKey::ArrowDown) => self.beside(from, true),
                    () if k.is(NamedKey::ArrowUp) => self.beside(from, false),
                    () if k.is(NamedKey::PageDown) => settle((from + page).min(last)),
                    () if k.is(NamedKey::PageUp) => settle(from.saturating_sub(page)),
                    () if k.is(NamedKey::Home) => settle(0),
                    () if k.is(NamedKey::End) => settle(last),
                    () if k.is(NamedKey::Enter) && now.is_some() => {
                        out.activated = now;
                        return true;
                    }
                    () => return false,
                };
                // At an end the key is left for the focus to move on.
                to = next.or(now);
                next.is_some()
            });
            if to != now {
                (out.selected, reveal) = (to, to);
                ui.cue(Cue::Move);
                if let Some(s) = self.selected.as_deref_mut() {
                    *s = to;
                }
            }
        }
        if let Some(i) = reveal {
            let r = rect(0.0, self.top(i), 1.0, self.row_h);
            ui.scroll_to_show(body, r, self.row_h * 0.5);
        }
    }

    /// The rows to build: those in view, and one more at each end.
    fn visible(&self, ui: &mut Ui, body: Id) -> (usize, usize) {
        let s = ui.advance_scroll(body);
        let view = if s.view.y > 0.0 {
            s.view.y
        } else {
            ui.window().y
        };
        // Drawn small, more of them fit.
        let k = ui.zoom;
        let first = self.row_at(s.offset.y / k);
        let end = self.row_at((s.offset.y + view) / k) + 2;
        (first.saturating_sub(1), end.min(self.count))
    }

    fn head(&self, ui: &mut Ui) {
        if self.columns.is_empty() {
            return;
        }
        let (tracks, n) = self.tracks();
        let el = row()
            .columns(&tracks[..n])
            .height(26.0)
            .rigid()
            .pad_x(self.pad)
            .edge_bottom(theme::line(), theme::seam());
        el.show(ui, |ui| {
            for (i, c) in self.columns.iter().enumerate() {
                let label = self
                    .labels
                    .and_then(|l| l.get(i))
                    .copied()
                    .unwrap_or(c.label);
                let t = line(label, theme::HEAD).color(theme::fg_faint());
                if c.right { t.right() } else { t }.show(ui);
            }
        });
    }

    fn row(
        &self,
        ui: &mut Ui,
        el: El,
        list: Id,
        i: usize,
        out: &mut ListResponse,
        build: &mut impl FnMut(&mut Ui, usize),
    ) {
        let own = self.own == Some(i);
        let on =
            own || self.selected.as_deref().copied().flatten() == Some(i) || self.cursor == Some(i);
        let fill = if on { theme::row_on() } else { self.fill };
        let hover = if on {
            theme::row_on()
        } else {
            theme::row_hover()
        };
        let (tracks, n) = self.tracks();
        let mut el = el
            .height(self.row_h)
            .pad_x(self.pad)
            .fill(fill)
            .hover_fill(hover);
        el = el.press_fill(theme::row_pressed()).clickable_only();
        el = if n > 0 {
            el.columns(&tracks[..n])
        } else {
            el.gap(10.0)
        };
        if on {
            el = el.bar_left(theme::YOU_BAR, theme::signal());
        } else if let Some(color) = self.edge {
            el = el.bar_left(theme::YOU_BAR, color(i));
        }
        let ring = on && !own && ui.focus == Some(list) && ui.focus_ring;
        let r = el.show(ui, |ui| {
            build(ui, i);
            if ring {
                block().cover().border(2.0, theme::signal()).leaf(ui);
            }
        });
        if r.hovered {
            out.hovered = Some(i);
        }
        if r.clicked {
            out.clicked = Some(i);
        }
        if r.double_clicked {
            out.activated = Some(i);
        }
    }

    /// The own row once more, at the edge it was scrolled past.
    fn sticky(
        &self,
        ui: &mut Ui,
        list: Id,
        body: Id,
        out: &mut ListResponse,
        build: &mut impl FnMut(&mut Ui, usize),
    ) {
        let s = ui.scroll_state(body);
        let Some(i) = self.own.filter(|i| *i < self.count && s.view.y > 0.0) else {
            return;
        };
        let top = self.top(i);
        let above = top < s.offset.y;
        if !above && top + self.row_h <= s.offset.y + s.view.y {
            return;
        }
        let head = if self.columns.is_empty() { 0.0 } else { 26.0 };
        let el = if above {
            block().inset(0.0, head, 0.0, Len::Auto)
        } else {
            block().inset(0.0, Len::Auto, 0.0, 0.0)
        };
        // Other rows pass underneath, so this one needs a ground of its own.
        let shade = if above {
            Shadow::drop(8.0, 16.0, 0.5)
        } else {
            Shadow::drop(-8.0, 16.0, 0.5)
        };
        el.fill(theme::plate_solid()).shadow(shade).show(ui, |ui| {
            self.row(ui, row().expand(1.0), list, i, out, build);
        });
        if out.clicked == Some(i) {
            ui.scroll_to_show(
                body,
                rect(0.0, top, 1.0, self.row_h),
                s.view.y * 0.5 - self.row_h,
            );
        }
    }
}
