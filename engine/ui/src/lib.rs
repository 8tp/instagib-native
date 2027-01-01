//! The UI toolkit: text, layout, widgets and motion, drawn into a render pass someone else
//! opened. See docs/UI.md for the guide.

pub mod color;
pub mod draw;
pub mod geom;
pub mod gpu;
pub mod headless;
pub mod icons;
pub mod input;
pub mod motion;
pub mod pad;
pub mod text;
pub mod theme;
pub mod ui;
pub mod widgets;

pub use gpu::Renderer;
pub use ui::{Options, Stats, Ui};

/// Everything a screen needs.
pub mod prelude {
    pub use crate::color::Color;
    pub use crate::draw::effects::{self, effect};
    pub use crate::draw::{
        Border, Fill, Icon, ImageData, ImageState, Ink, Painter, Path, Shadow, Stops, TextureId,
    };
    pub use crate::geom::{Affine, Corner, Corners, Rect, Vec2, rect, vec2};
    pub use crate::icons::{self, Tier};
    pub use crate::input::{Cue, Cursor, Event, NamedKey};
    pub use crate::motion::{Curve, Motion, Transition};
    pub use crate::text::{Face, Lang, TextStyle};
    pub use crate::theme;
    pub use crate::ui::id::Id;
    pub use crate::ui::layout::{Align, Justify, Layoutable, Len, Track, pct};
    pub use crate::ui::node::{El, Widget, block, col, grid, grid_fill, row};
    pub use crate::ui::respond::{Drag, Response, Shortcut};
    pub use crate::ui::{Level, Place, Side, Ui};
    pub use crate::widgets::*;
}

/// Compiles and runs the examples of the guide.
#[cfg(doctest)]
#[doc = include_str!("../../../docs/UI.md")]
struct Guide;
