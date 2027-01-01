//! Lines, bars and heatmaps. Data in, one canvas out.

use crate::color::Color;
use crate::draw::{Border, Fill, Ink, Painter, Path};
use crate::geom::{Corners, Rect, Vec2, rect, vec2};
use crate::theme;
use crate::ui::Ui;
use crate::ui::node::{El, Widget};
use crate::ui::respond::Response;
use std::panic::Location;

/// The numbers that stand for the bottom and top of a chart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    pub low: f32,
    pub high: f32,
}

impl Range {
    pub const fn new(low: f32, high: f32) -> Range {
        Range { low, high }
    }
    /// From the smallest to the largest value, with a little air around them.
    pub fn around(values: impl IntoIterator<Item = f32>) -> Range {
        let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
        for v in values.into_iter().filter(|v| v.is_finite()) {
            (low, high) = (low.min(v), high.max(v));
        }
        if low > high {
            return Range::new(0.0, 1.0);
        }
        let air = ((high - low) * 0.08).max(high.abs() * 0.01).max(1e-3);
        Range::new(low - air, high + air)
    }
    fn part(self, v: f32) -> f32 {
        (v - self.low) / (self.high - self.low).max(1e-9)
    }
}

/// One line of a chart. A `NAN` leaves a gap.
#[derive(Clone, Copy, Debug)]
pub struct Series<'a> {
    pub values: &'a [f32],
    pub color: Color,
    pub width: f32,
    /// Fades from this alpha under the line to nothing at the bottom.
    pub area: f32,
    /// Holds each value until the next one: counts per report.
    pub steps: bool,
}

impl<'a> Series<'a> {
    pub fn new(values: &'a [f32], color: Color) -> Series<'a> {
        Series {
            values,
            color,
            width: 2.0,
            area: 0.0,
            steps: false,
        }
    }
    pub fn width(self, width: f32) -> Series<'a> {
        Series { width, ..self }
    }
    pub fn steps(self) -> Series<'a> {
        Series {
            steps: true,
            ..self
        }
    }
    pub fn area(self, alpha: f32) -> Series<'a> {
        Series {
            area: alpha,
            ..self
        }
    }
}

/// Lines over evenly spaced samples. The nearest sample to the pointer is returned, and
/// marked on every line.
#[track_caller]
pub fn line_chart(
    ui: &mut Ui,
    el: El,
    series: &[Series],
    range: Range,
    guides: usize,
) -> (Response, Option<usize>) {
    let id = el.resolve_id(ui, Location::caller());
    let count = series.iter().map(|s| s.values.len()).max().unwrap_or(0);
    let at = ui
        .pointer_in(id)
        .map(|p| (p.x * (count.max(1) - 1) as f32).round() as usize);
    let r = ui.canvas(el.id(id).hoverable(), |p, size| {
        draw_guides(p, size, guides);
        if let Some(i) = at {
            let x = i as f32 / (count.max(2) - 1) as f32 * size.x;
            p.fill(rect(x - 0.5, 0.0, 1.0, size.y), theme::seam_strong());
        }
        for s in series {
            draw_series(p, size, s, range);
            if let Some(v) = at.and_then(|i| s.values.get(i)).filter(|v| v.is_finite()) {
                let c = point(size, s.values.len(), at.unwrap_or(0), range.part(*v));
                p.fill(rect(c.x - 4.0, c.y - 4.0, 8.0, 8.0), theme::plate_solid());
                p.fill(rect(c.x - 3.0, c.y - 3.0, 6.0, 6.0), s.color);
            }
        }
    });
    (r, at)
}

fn draw_guides(p: &mut Painter, size: Vec2, guides: usize) {
    for i in 0..guides {
        let y = i as f32 / (guides.max(2) - 1) as f32 * (size.y - 1.0);
        p.fill(rect(0.0, y, size.x, 1.0), theme::seam());
    }
}

fn point(size: Vec2, count: usize, i: usize, part: f32) -> Vec2 {
    vec2(
        i as f32 / (count.max(2) - 1) as f32 * size.x,
        (1.0 - part) * size.y,
    )
}

fn draw_series(p: &mut Painter, size: Vec2, s: &Series, range: Range) {
    let n = s.values.len();
    let gaps = s.values.split(|v| !v.is_finite());
    let mut start = 0;
    for run in gaps {
        let points = || {
            run.iter()
                .enumerate()
                .map(|(i, v)| point(size, n, start + i, range.part(*v)))
        };
        if run.len() > 1 {
            if s.area > 0.0 {
                let (x0, x1) = (
                    point(size, n, start, 0.0).x,
                    point(size, n, start + run.len() - 1, 0.0).x,
                );
                let floor = [vec2(x1, size.y), vec2(x0, size.y)];
                let area = Path::polygon(points().chain(floor));
                p.path(
                    &area,
                    Vec2::ZERO,
                    Ink::Fill,
                    Fill::vertical(s.color.alpha(s.area), s.color.alpha(0.0)),
                );
            }
            if s.steps {
                let next = points().skip(1).map(Some).chain([None]);
                let held = points()
                    .zip(next)
                    .flat_map(|(a, b)| [Some(a), b.map(|b| vec2(b.x, a.y))])
                    .flatten();
                p.path(
                    &Path::polyline(held),
                    Vec2::ZERO,
                    Ink::Stroke(s.width),
                    s.color,
                );
            } else {
                p.path(
                    &Path::polyline(points()),
                    Vec2::ZERO,
                    Ink::RoundStroke(s.width),
                    s.color,
                );
            }
        }
        start += run.len() + 1;
    }
}

/// Bars from the bottom, one per value. `mark` picks the one that counts; `line` draws a
/// dashed level across, such as an average or the old best. Returns the bar under the pointer.
#[track_caller]
pub fn bar_chart(
    ui: &mut Ui,
    el: El,
    values: &[f32],
    range: Range,
    mark: Option<(usize, Color)>,
    line: Option<f32>,
) -> Option<usize> {
    let id = el.resolve_id(ui, Location::caller());
    let n = values.len().max(1) as f32;
    let over = ui
        .pointer_in(id)
        .map(|p| ((p.x * n) as usize).min(values.len().saturating_sub(1)));
    ui.canvas(el.id(id).hoverable(), |p, size| {
        let pitch = size.x / n;
        let gap = (pitch * 0.25).clamp(1.0, 4.0);
        for (i, v) in values.iter().enumerate() {
            let h = (range.part(*v).clamp(0.0, 1.0) * size.y).max(1.0);
            let color = match mark {
                Some((at, c)) if at == i => c,
                _ if over == Some(i) => theme::fg_dim(),
                _ => theme::ink_500(),
            };
            let x = i as f32 * pitch;
            p.fill(
                Rect::from_edges(x, size.y - h, x + pitch - gap, size.y),
                color,
            );
        }
        if let Some(v) = line {
            dashes(p, (1.0 - range.part(v)) * size.y, size.x);
        }
    });
    over
}

fn dashes(p: &mut Painter, y: f32, width: f32) {
    let mut x = 0.0;
    while x < width {
        p.fill(rect(x, y, 3.0f32.min(width - x), 1.0), theme::fg_faint());
        x += 6.0;
    }
}

/// A grid of cells, darker to lighter with their value from 0 to 1. `NAN` leaves a cell empty.
/// Returns the cell under the pointer as column and row.
#[track_caller]
pub fn heatmap(
    ui: &mut Ui,
    el: El,
    columns: usize,
    values: &[f32],
    color: Color,
    gap: f32,
) -> Option<(usize, usize)> {
    let id = el.resolve_id(ui, Location::caller());
    let columns = columns.max(1);
    let rows = values.len().div_ceil(columns).max(1);
    let over = ui.pointer_in(id).map(|p| {
        (
            ((p.x * columns as f32) as usize).min(columns - 1),
            ((p.y * rows as f32) as usize).min(rows - 1),
        )
    });
    ui.canvas(el.id(id).hoverable(), |p, size| {
        let (w, h) = (
            (size.x + gap) / columns as f32,
            (size.y + gap) / rows as f32,
        );
        for (i, v) in values.iter().enumerate() {
            let (c, r) = (i % columns, i / columns);
            let cell = rect(c as f32 * w, r as f32 * h, w - gap, h - gap);
            let fill = if v.is_finite() {
                color.alpha(0.06 + 0.94 * v.clamp(0.0, 1.0))
            } else {
                theme::row()
            };
            p.fill(cell, fill);
            if over == Some((c, r)) {
                let edge = Border {
                    width: 1.0,
                    color: theme::signal(),
                };
                p.shape(cell, Corners::SQUARE, Fill::None, Some(edge));
            }
        }
    });
    over
}
