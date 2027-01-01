//! Drawing a part of the screen larger or smaller with sharp text: every length and font
//! size inside is multiplied before layout.

use super::Ui;
use super::layout::{BoxStyle, Columns, Len, Measure, Track};
use super::node::{Content, El};
use crate::draw::{Border, Shadow};
use crate::geom::{Corner, Corners};
use crate::text::TextStyle;

impl Ui {
    /// Builds `f` at `k` times its size: the player card on the profile, in the editor, as an
    /// image. Meant for things to look at; sliders and fields belong at normal size.
    pub fn zoomed(&mut self, k: f32, f: impl FnOnce(&mut Ui)) {
        let outer = self.zoom;
        self.zoom = outer * k.clamp(0.05, 20.0);
        f(self);
        self.zoom = outer;
    }

    pub(crate) fn zoom_text(&self, s: TextStyle) -> TextStyle {
        TextStyle {
            size: s.size * self.zoom,
            ..s
        }
    }
}

fn len(l: Len, k: f32) -> Len {
    if let Len::Px(v) = l {
        Len::Px(v * k)
    } else {
        l
    }
}

fn border(b: Border, k: f32) -> Border {
    Border {
        width: b.width * k,
        ..b
    }
}

fn shadow(s: Shadow, k: f32) -> Shadow {
    Shadow {
        offset: s.offset * k,
        blur: s.blur * k,
        spread: s.spread * k,
        ..s
    }
}

fn corners(c: Corners, k: f32) -> Corners {
    Corners(c.0.map(|c| match c {
        Corner::Square => c,
        Corner::Round(r) => Corner::Round(r * k),
        Corner::Cut(w) => Corner::Cut(w * k),
    }))
}

fn columns(c: Columns, k: f32) -> Columns {
    let track = |t| {
        if let Track::Px(v) = t {
            Track::Px(v * k)
        } else {
            t
        }
    };
    match c {
        Columns::None => c,
        Columns::Tracks(t, n) => Columns::Tracks(t.map(track), n),
        Columns::Fill(w) => Columns::Fill(w * k),
    }
}

fn box_style(s: &mut BoxStyle, k: f32) {
    for l in s
        .size
        .iter_mut()
        .chain(&mut s.min)
        .chain(&mut s.max)
        .chain(&mut s.margin)
        .chain(&mut s.inset)
    {
        *l = len(*l, k);
    }
    s.basis = len(s.basis, k);
    s.pad = s.pad.map(|v| v * k);
    s.gap = s.gap.map(|v| v * k);
    s.columns = columns(s.columns, k);
}

/// Text and numbers were already shaped at their zoomed size when they get here.
pub(super) fn apply(el: &mut El, k: f32) {
    box_style(&mut el.style, k);
    el.deco.corners = corners(el.deco.corners, k);
    el.deco.border = el.deco.border.map(|b| border(b, k));
    el.deco.shadow = el.deco.shadow.map(|s| shadow(s, k));
    el.deco.edges = el.deco.edges.map(|e| e.map(|b| border(b, k)));
    el.fx.offset = el.fx.offset * k;
    el.fx.fade = el.fx.fade.map(|v| v * k);
    match &mut el.content {
        Content::Text { shadow: s, .. } | Content::Number { shadow: s, .. } => {
            *s = s.map(|s| s.map(|s| shadow(s, k)))
        }
        Content::Image { corners: c, .. } | Content::Texture { corners: c, .. } => {
            *c = corners(*c, k)
        }
        _ => {}
    }
    if let (Measure::Fixed(size), false) = (
        &mut el.measure,
        matches!(el.content, Content::Number { .. }),
    ) {
        *size = *size * k;
    }
}
