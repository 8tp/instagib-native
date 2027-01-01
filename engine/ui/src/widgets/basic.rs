//! Small fixed parts: plates, seams, icons, key caps, tags and pictures.

use super::text::{Number, line, number, text};
use crate::color::Color;
use crate::draw::{Icon, ImageState, TextureId};
use crate::geom::{Corners, vec2};
use crate::icons::{self, Tier};
use crate::pad::{self, Sign};
use crate::theme;
use crate::ui::Ui;
use crate::ui::layout::{Layoutable, Measure};
use crate::ui::node::{Content, El, Widget, block, col, row};
use crate::ui::respond::Response;
use std::borrow::Cow;
use std::panic::Location;

/// The only panel: a dark sheet over the blurred range with one light edge.
pub fn plate() -> El {
    let fill = theme::plate();
    let el = if fill.a < 1.0 && theme::blur() > 0.0 {
        col().glass()
    } else {
        col()
    };
    el.fill(fill)
        .cut(theme::cut_plate())
        .edge_top(theme::line(), theme::plate_edge())
        .pad(18.0)
        .block_pointer()
}

/// A hairline between groups inside a plate.
#[track_caller]
pub fn seam(ui: &mut Ui) {
    block()
        .height(theme::line())
        .rigid()
        .fill(theme::seam())
        .leaf(ui);
}

/// Takes up the free room between its neighbours.
#[track_caller]
pub fn spring(ui: &mut Ui) {
    block().grow(1.0).leaf(ui);
}

/// An icon in a square box.
pub struct IconBox {
    el: El,
    icon: Icon,
    color: Color,
}

pub fn icon(icon: Icon, size: f32) -> IconBox {
    IconBox {
        el: block().size(size, size).rigid(),
        icon,
        color: theme::fg(),
    }
}

pub fn tier_badge(tier: Tier, size: f32) -> IconBox {
    icon(tier.badge(), size).color(tier.color())
}

impl Widget for IconBox {
    fn el_mut(&mut self) -> &mut El {
        &mut self.el
    }
}

impl IconBox {
    pub fn color(mut self, c: Color) -> IconBox {
        self.color = c;
        self
    }
    #[track_caller]
    pub fn show(self, ui: &mut Ui) -> Response {
        self.el
            .content(Content::Icon(self.icon, self.color), Measure::None)
            .open(ui, Location::caller())
            .1
    }
}

/// A real key, drawn as its cap, or a button of the gamepad by its name in [`crate::pad`]. Only
/// where pressing it does something.
#[track_caller]
pub fn keycap(ui: &mut Ui, label: &str) {
    keycap_on(ui, label, theme::keycap(), theme::fg());
}

#[track_caller]
pub(super) fn keycap_on(ui: &mut Ui, label: &str, fill: Color, ink: Color) {
    row()
        .height(22.0)
        .min_width(24.0)
        .pad_x(6.0)
        .center()
        .rigid()
        .fill(fill)
        .show(ui, |ui| {
            let words = match pad::sign(label, ui.pad().unwrap_or_default()) {
                Some(Sign::Letters(words)) => words.into(),
                Some(sign) => {
                    ui.canvas(block().size(12.0, 12.0), |p, size| {
                        sign.draw(p, size.to_rect(), 1.8, ink)
                    });
                    return;
                }
                None if label.bytes().any(|b| b.is_ascii_lowercase()) => {
                    Cow::from(label.to_uppercase())
                }
                None => label.into(),
            };
            text(&words, theme::KEYCAP_TEXT).color(ink).show(ui);
        });
}

/// A key and what it does, for the status line.
#[track_caller]
pub fn key_hint(ui: &mut Ui, key: &str, does: &str) {
    row().gap(8.0).rigid().show(ui, |ui| {
        keycap(ui, key);
        line(does, theme::LABEL.size(13.5))
            .color(theme::fg_dim())
            .show(ui);
    });
}

/// The white "You" plate beside the player's own name.
#[track_caller]
pub fn you_tag(ui: &mut Ui, word: &str) {
    row()
        .height(18.0)
        .pad_x(6.0)
        .center()
        .rigid()
        .fill(theme::signal())
        .show(ui, |ui| {
            text(word, theme::LABEL_BOLD.size(12.0))
                .color(theme::on_signal())
                .show(ui);
        });
}

/// A place on the board: a metal plate for the first three, a plain number after that.
#[track_caller]
pub fn place(ui: &mut Ui, n: u32) {
    let metal = match n {
        1 => theme::GOLD,
        2 => theme::SILVER,
        3 => theme::BRONZE,
        _ => {
            number(n, theme::CELL).color(theme::fg_dim()).show(ui);
            return;
        }
    };
    let cut = Corners::cut_tl(theme::cut_place());
    row()
        .height(26.0)
        .width(26.0)
        .center()
        .rigid()
        .fill(metal)
        .corners(cut)
        .show(ui, |ui| {
            number(n, theme::number(18.0))
                .color(theme::ON_METAL)
                .show(ui);
        });
}

/// A name's first letter on a cut plate.
#[track_caller]
pub fn avatar(ui: &mut Ui, name: &str, size: f32) {
    let corners = Corners::cut_tl(theme::cut_avatar() * size / 34.0);
    row()
        .size(size, size)
        .center()
        .rigid()
        .fill(theme::raise_3())
        .corners(corners)
        .show(ui, |ui| {
            let end = name.chars().next().map_or(0, char::len_utf8);
            text(&name[..end], theme::HEADING.size(size * 0.44)).show(ui);
        });
}

/// A labelled value: the number on top, what it is below.
pub fn stat<T: std::fmt::Display>(ui: &mut Ui, value: Number<T>, label: &str) {
    col().gap(6.0).show(ui, |ui| {
        value.show(ui);
        line(label, theme::LABEL).color(theme::fg_faint()).show(ui);
    });
}

/// A picture by key. The app loads what `ui.res.images.take_wanted()` lists.
pub struct Picture<'a> {
    el: El,
    key: &'a str,
}

pub fn picture(key: &str) -> Picture<'_> {
    Picture {
        el: block().fill(theme::row()),
        key,
    }
}

impl Widget for Picture<'_> {
    fn el_mut(&mut self) -> &mut El {
        &mut self.el
    }
}

impl Picture<'_> {
    /// Shows a plain block while it loads and, when that failed, a way to try again.
    #[track_caller]
    pub fn show(self, ui: &mut Ui) -> Response {
        let place = Location::caller();
        let image = ui.res.images.get(self.key);
        let state = ui.res.images.state(image);
        let id = self.el.resolve_id(ui, place);
        let shown = ui.animate(
            id.child("loaded"),
            f32::from(state == ImageState::Ready),
            theme::PANEL,
        );
        let mut el = self.el.id(id);
        if state == ImageState::Failed {
            el = el.clickable_only();
        }
        let corners = el.deco.corners;
        let (index, r) = el.open(ui, place);
        if r.clicked {
            ui.res.images.retry(self.key);
        }
        ui.enter(index);
        if state == ImageState::Failed {
            row().cover().center().show(ui, |ui| {
                let color = if r.hovered {
                    theme::fg()
                } else {
                    theme::fg_faint()
                };
                icon(icons::REFRESH, 20.0).color(color).show(ui);
            });
        } else if shown > 0.0 {
            let content = Content::Image { id: image, corners };
            block()
                .cover()
                .opacity(shown)
                .content(content, Measure::None)
                .open(ui, place);
        }
        ui.leave();
        r
    }
}

/// A live texture registered with `Renderer::add_texture`.
#[track_caller]
pub fn texture(ui: &mut Ui, el: El, id: TextureId) -> Response {
    let corners = el.deco.corners;
    el.content(Content::Texture { id, corners }, Measure::None)
        .open(ui, Location::caller())
        .1
}

/// A 2 px bar running along the bottom edge while something loads.
pub(super) fn sweep_line(ui: &mut Ui, color: Color) {
    let id = ui.id("sweep");
    let phase = if ui.reduced_motion() {
        0.35
    } else {
        ((ui.now() / 0.9) % 1.0) as f32
    };
    ui.keep_animating();
    let el = block()
        .id(id)
        .inset(0.0, crate::ui::layout::Len::Auto, 0.0, 0.0)
        .height(2.0);
    ui.canvas(el, |p, size| {
        let w = size.x * 0.35;
        let x = phase * (size.x + w) - w;
        let (from, to) = (x.max(0.0), (x + w).min(size.x));
        p.fill(
            crate::geom::Rect::from_edges(from, 0.0, to.max(from), size.y),
            color,
        );
    });
}

/// Row-shaped blocks for a list that has nothing to show yet.
pub fn loading_rows(ui: &mut Ui, count: usize, height: f32, gap: f32) {
    col().gap(gap).show(ui, |ui| {
        for i in 0..count {
            // Fades towards the end: there may be fewer rows than blocks.
            let left = 1.0 - i as f32 / count as f32;
            block()
                .key(i)
                .height(height)
                .fill(theme::row().fade(left))
                .leaf(ui);
        }
    });
}

/// A sentence in place of a list, with an optional word to press.
#[track_caller]
pub fn note(ui: &mut Ui, sentence: &str, action: Option<&str>) -> bool {
    let mut pressed = false;
    row().gap(14.0).pads(12.0, 12.0, 12.0, 12.0).show(ui, |ui| {
        text(sentence, theme::BODY)
            .color(theme::fg_faint())
            .show(ui);
        if let Some(word) = action {
            pressed = super::button::button(word).quiet().show(ui).clicked;
        }
    });
    pressed
}

/// Bars for a few recent samples, the newest in white.
#[track_caller]
pub fn ticks(ui: &mut Ui, samples: &[f32], height: f32) {
    let width = samples.len() as f32 * 4.0 - 2.0;
    let top = samples.iter().copied().fold(1e-6f32, f32::max);
    ui.canvas(block().size(width.max(0.0), height).rigid(), |p, size| {
        for (i, v) in samples.iter().enumerate() {
            let h = (v / top * size.y).max(1.0);
            let color = if i + 1 == samples.len() {
                theme::signal()
            } else {
                theme::fg_faint()
            };
            p.fill(crate::geom::rect(i as f32 * 4.0, size.y - h, 2.0, h), color);
        }
    });
}

/// How far along something is: a 2 px line by default.
#[track_caller]
pub fn progress(ui: &mut Ui, el: El, value: f32) -> Response {
    progress_gain(ui, el, value, value)
}

/// Progress with the part just gained in white and what was there before in grey.
#[track_caller]
pub fn progress_gain(ui: &mut Ui, el: El, before: f32, now: f32) -> Response {
    let id = el.resolve_id(ui, Location::caller());
    let shown = ui.animate_move(id.child("value"), now.clamp(0.0, 1.0), theme::PANEL);
    let height = if el.style.size[1] == crate::ui::layout::Len::Auto {
        2.0.into()
    } else {
        el.style.size[1]
    };
    ui.canvas(el.id(id).height(height), |p, size| {
        p.fill(vec2(size.x, size.y).to_rect(), theme::ink_400());
        let old = before.clamp(0.0, 1.0).min(shown);
        let old_color = if before < now {
            theme::fg_dim()
        } else {
            theme::signal()
        };
        p.fill(vec2(size.x * old, size.y).to_rect(), old_color);
        p.fill(
            crate::geom::rect(size.x * old, 0.0, size.x * (shown - old), size.y),
            theme::signal(),
        );
    })
}

/// Where a score stands on the ladder: one segment per tier, filled up to the score.
/// `starts` holds the score each tier starts at, rising.
#[track_caller]
pub fn rank_bar(ui: &mut Ui, el: El, starts: &[(Tier, f32)], score: f32) -> Response {
    let el = el.height(26.0);
    ui.canvas(el, |p, size| {
        let n = starts.len().max(1) as f32;
        let gap = 3.0;
        let w = (size.x - gap * (n - 1.0)) / n;
        for (i, (tier, start)) in starts.iter().enumerate() {
            let x = i as f32 * (w + gap);
            // The last tier has no end: it counts as full once reached.
            let end = starts.get(i + 1).map_or(*start, |s| s.1);
            let part = if score < *start {
                0.0
            } else {
                ((score - start) / (end - start).max(1e-6)).min(1.0)
            };
            p.fill(crate::geom::rect(x, 0.0, w, 4.0), theme::ink_400());
            p.fill(crate::geom::rect(x, 0.0, w * part, 4.0), tier.color());
            let ink = if score >= *start {
                tier.color()
            } else {
                theme::fg_off()
            };
            p.icon(tier.badge(), crate::geom::rect(x, 10.0, 16.0, 16.0), ink);
        }
    })
}
