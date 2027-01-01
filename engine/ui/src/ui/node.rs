//! What a node looks like and how it reacts. `El` collects it, `Ui` stores it.

use super::Ui;
use super::id::Id;
use super::layout::{Align, BoxStyle, Columns, Flow, Justify, Layoutable, Measure, Track};
use super::respond::Response;
use crate::color::Color;
use crate::draw::{Border, Fill, Icon, ImageId, Shadow, TextureId};
use crate::geom::{Corners, Vec2, vec2};
use crate::input::Cursor;
use crate::motion::{Motion, Transition};
use crate::text::{TextId, TextStyle};
use crate::theme;
use std::hash::Hash;
use std::panic::Location;

/// A fill this solid is a ground of its own, whatever is behind the box.
const COVERS: f32 = 0.5;

/// The painted box of a node.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Deco {
    pub fill: Fill,
    pub corners: Corners,
    pub border: Option<Border>,
    pub shadow: Option<Shadow>,
    /// Bars inside the box: left, top, right, bottom.
    pub edges: [Option<Border>; 4],
    /// Shows the blurred backdrop under the fill.
    pub glass: bool,
}

impl Deco {
    const PLAIN: Deco = Deco {
        fill: Fill::None,
        corners: Corners::SQUARE,
        border: None,
        shadow: None,
        edges: [None; 4],
        glass: false,
    };
}

/// Everything that moves, clips or fades a node and its children.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fx {
    pub opacity: f32,
    pub offset: Vec2,
    pub scale: Vec2,
    /// Radians, clockwise.
    pub rotate: f32,
    /// The fixed point, as a fraction of the box.
    pub pivot: Vec2,
    pub clip: bool,
    /// Soft clip edges in logical pixels: left, top, right, bottom.
    pub fade: [f32; 4],
    pub layer: bool,
    pub scroll: [bool; 2],
    pub enter: Option<Transition>,
    pub exit: Option<Transition>,
    pub glide: Option<(Id, Motion)>,
}

impl Fx {
    const PLAIN: Fx = Fx {
        opacity: 1.0,
        offset: Vec2::ZERO,
        scale: vec2(1.0, 1.0),
        rotate: 0.0,
        pivot: vec2(0.5, 0.5),
        clip: false,
        fade: [0.0; 4],
        layer: false,
        scroll: [false; 2],
        enter: None,
        exit: None,
        glide: None,
    };
}

/// How the pointer and the keyboard see a node.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Flags {
    pub hover: bool,
    pub click: bool,
    pub focus: bool,
    /// Keeps the pointer from reaching what is behind.
    pub block: bool,
    /// Takes typed keys: screen shortcuts stay quiet while it has the focus.
    pub typing: bool,
    pub drag: bool,
    /// The widget draws its own focus mark.
    pub quiet_focus: bool,
    pub inner_ring: bool,
    /// Enter is the page's, also while this has the focus.
    pub leaves_enter: bool,
    /// Tab and the arrows pass it by; the pointer does not.
    pub passed_by: bool,
    /// Neither it nor its children react to anything.
    pub inert: bool,
}

impl Flags {
    pub fn any(self) -> bool {
        self != Flags::default()
    }
}

/// Up to two behind a word: the one added first lies lowest.
pub(crate) type Shadows = [Option<Shadow>; 2];

pub(crate) fn add_shadow(to: &mut Shadows, s: Shadow) {
    to[usize::from(to[0].is_some())] = Some(s);
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Content {
    #[default]
    None,
    /// Colours are a range of the frame's colour list, one per span.
    Text {
        id: TextId,
        align: f32,
        max_lines: u16,
        colors: (u32, u32),
        shadow: Shadows,
    },
    /// The digits are a range of the frame's character buffer.
    Number {
        chars: (u32, u32),
        style: TextStyle,
        color: Color,
        align: f32,
        shadow: Shadows,
    },
    Icon(Icon, Color),
    Image {
        id: ImageId,
        corners: Corners,
    },
    Texture {
        id: TextureId,
        corners: Corners,
    },
    /// A drawing recorded while the view ran.
    Canvas(u32),
}

pub(crate) struct Node {
    pub id: Id,
    pub deco: Option<u32>,
    pub fx: Option<u32>,
    pub content: Content,
    pub flags: Flags,
    pub cursor: Cursor,
    /// Its place is remembered: it was given an id, so someone may ask for it.
    pub named: bool,
}

/// A box under construction. Make one with `row()`, `col()`, `grid()` or `block()`.
pub struct El {
    pub(crate) style: BoxStyle,
    pub(crate) deco: Deco,
    pub(crate) fx: Fx,
    pub(crate) content: Content,
    pub(crate) measure: Measure,
    pub(crate) flags: Flags,
    pub(crate) cursor: Cursor,
    hover_fill: Option<Color>,
    press_fill: Option<Color>,
    key: Option<Key>,
}

/// A key is relative to the parent, an id stands on its own.
#[derive(Clone, Copy)]
enum Key {
    Relative(u64),
    Absolute(Id),
}

/// Anything that ends up as one box: `El` itself and every widget. Brings the layout
/// methods, `key`, `id`, and `with` for everything else a box can do.
pub trait Widget: Sized {
    #[doc(hidden)]
    fn el_mut(&mut self) -> &mut El;

    /// Changes the box around the widget: `text("Hi", BODY).with(|e| e.opacity(0.5))`.
    fn with(mut self, f: impl FnOnce(El) -> El) -> Self {
        let e = self.el_mut();
        *e = f(std::mem::replace(e, block()));
        self
    }
    /// Keeps state apart for nodes made in a loop. Unique among the parent's children.
    fn key(mut self, key: impl Hash) -> Self {
        self.el_mut().key = Some(Key::Relative(Id(1).child(key).0));
        self
    }
    /// Uses an id from `Ui::id`, to read its state before building it.
    fn id(mut self, id: Id) -> Self {
        self.el_mut().key = Some(Key::Absolute(id));
        self
    }
}

impl Widget for El {
    fn el_mut(&mut self) -> &mut El {
        self
    }
}

impl<T: Widget> Layoutable for T {
    fn box_mut(&mut self) -> &mut BoxStyle {
        &mut self.el_mut().style
    }
}

fn el(style: BoxStyle) -> El {
    El {
        style,
        deco: Deco::PLAIN,
        fx: Fx::PLAIN,
        content: Content::None,
        measure: Measure::None,
        flags: Flags::default(),
        cursor: Cursor::Arrow,
        hover_fill: None,
        press_fill: None,
        key: None,
    }
}

/// Children side by side, centred on the cross axis.
pub fn row() -> El {
    el(BoxStyle {
        flow: Flow::Row,
        align: Align::Center,
        ..BoxStyle::default()
    })
}
/// Children below each other, stretched to the full width.
pub fn col() -> El {
    el(BoxStyle {
        flow: Flow::Column,
        ..BoxStyle::default()
    })
}
/// Children in the given columns.
pub fn grid(columns: &[Track]) -> El {
    el(BoxStyle {
        flow: Flow::Grid,
        columns: Columns::new(columns),
        ..BoxStyle::default()
    })
}
/// As many equal columns as fit, each at least `min` wide.
pub fn grid_fill(min: f32) -> El {
    el(BoxStyle {
        flow: Flow::Grid,
        columns: Columns::Fill(min),
        ..BoxStyle::default()
    })
}
/// A plain box, usually without children.
pub fn block() -> El {
    el(BoxStyle::default())
}

impl El {
    // --- arrangement of the children

    pub fn gap(mut self, v: f32) -> El {
        self.style.gap = [v, v];
        self
    }
    pub fn gaps(mut self, x: f32, y: f32) -> El {
        self.style.gap = [x, y];
        self
    }
    pub fn pad(mut self, v: f32) -> El {
        self.style.pad = [v; 4];
        self
    }
    pub fn pad_x(mut self, v: f32) -> El {
        (self.style.pad[0], self.style.pad[2]) = (v, v);
        self
    }
    pub fn pad_y(mut self, v: f32) -> El {
        (self.style.pad[1], self.style.pad[3]) = (v, v);
        self
    }
    /// Left, top, right, bottom.
    pub fn pads(mut self, l: f32, t: f32, r: f32, b: f32) -> El {
        self.style.pad = [l, t, r, b];
        self
    }
    /// Cross-axis alignment of the children.
    pub fn align(mut self, a: Align) -> El {
        self.style.align = a;
        self
    }
    pub fn justify(mut self, j: Justify) -> El {
        self.style.justify = j;
        self
    }
    pub fn center(self) -> El {
        self.align(Align::Center).justify(Justify::Center)
    }
    /// Gives the children of a row these widths, one after the other. The same tracks line up
    /// from row to row as long as none of them is `Auto`.
    pub fn columns(mut self, tracks: &[Track]) -> El {
        self.style.columns = Columns::new(tracks);
        self
    }
    pub fn wrap(mut self) -> El {
        self.style.wrap = true;
        self
    }

    // --- looks

    pub fn fill(mut self, f: impl Into<Fill>) -> El {
        self.deco.fill = f.into();
        self
    }
    pub fn corners(mut self, c: Corners) -> El {
        self.deco.corners = c;
        self
    }
    /// The panel cut: top left and bottom right, `w` wide and twice as tall.
    pub fn cut(self, w: f32) -> El {
        self.corners(Corners::cut(w))
    }
    pub fn round(self, r: f32) -> El {
        self.corners(Corners::round(r))
    }
    pub fn border(mut self, width: f32, color: Color) -> El {
        self.deco.border = Some(Border { width, color });
        self
    }
    pub fn shadow(mut self, s: Shadow) -> El {
        self.deco.shadow = Some(s);
        self
    }
    /// A bar inside the left edge: your row, an unread row.
    pub fn bar_left(mut self, width: f32, color: Color) -> El {
        self.deco.edges[0] = Some(Border { width, color });
        self
    }
    pub fn edge_top(mut self, width: f32, color: Color) -> El {
        self.deco.edges[1] = Some(Border { width, color });
        self
    }
    pub fn edge_bottom(mut self, width: f32, color: Color) -> El {
        self.deco.edges[3] = Some(Border { width, color });
        self
    }
    /// Shows the blurred scene through the fill, when the app supplies one.
    pub fn glass(mut self) -> El {
        self.deco.glass = true;
        self
    }
    pub fn opacity(mut self, v: f32) -> El {
        self.fx.opacity = v;
        self
    }
    /// Blends the node and its children as one picture. Costs a texture; use it when
    /// overlapping children show through each other during a fade.
    pub fn layer(mut self) -> El {
        self.fx.layer = true;
        self
    }
    /// Moves the drawing (and its hit area) without touching the layout.
    pub fn offset(mut self, x: f32, y: f32) -> El {
        self.fx.offset = vec2(x, y);
        self
    }
    pub fn scale(mut self, s: f32) -> El {
        self.fx.scale = vec2(s, s);
        self
    }
    pub fn scale_xy(mut self, x: f32, y: f32) -> El {
        self.fx.scale = vec2(x, y);
        self
    }
    /// Clockwise, in degrees.
    pub fn rotate(mut self, degrees: f32) -> El {
        self.fx.rotate = degrees.to_radians();
        self
    }
    /// The point that stays put when scaling and rotating, as a fraction of the box.
    pub fn pivot(mut self, x: f32, y: f32) -> El {
        self.fx.pivot = vec2(x, y);
        self
    }
    /// Cuts the children off at this box and its corner shapes.
    pub fn clip(mut self) -> El {
        self.fx.clip = true;
        self.style.contain = [true; 2];
        self
    }
    /// Clips with soft edges: left, top, right, bottom.
    pub fn fade_edges(mut self, l: f32, t: f32, r: f32, b: f32) -> El {
        self.fx.fade = [l, t, r, b];
        self.clip()
    }

    // --- motion

    pub fn enter(mut self, t: Transition) -> El {
        self.fx.enter = Some(t);
        self
    }
    /// Plays when the node is no longer built. Its last picture is kept until then.
    pub fn exit(mut self, t: Transition) -> El {
        self.fx.exit = Some(t);
        self
    }
    /// Glides to a new place when the layout moves it.
    pub fn glide(mut self, motion: Motion) -> El {
        self.fx.glide = Some((Id(0), motion));
        self
    }
    /// Glides from wherever another node with the same key was drawn in the last frame.
    pub fn shared(mut self, key: impl Hash, motion: Motion) -> El {
        self.fx.glide = Some((Id::global(key).child("shared"), motion));
        self
    }

    // --- behaviour

    pub fn hoverable(mut self) -> El {
        self.flags.hover = true;
        self
    }
    /// Reacts to clicks but never takes the keyboard: rows inside a list that has it.
    pub fn clickable_only(mut self) -> El {
        self.flags = Flags {
            hover: true,
            click: true,
            ..self.flags
        };
        self.cursor = Cursor::Hand;
        self
    }
    /// Reacts to clicks, and to Enter, Space and the gamepad when focused.
    pub fn clickable(mut self) -> El {
        self.flags = Flags {
            hover: true,
            click: true,
            focus: true,
            ..self.flags
        };
        self.cursor = Cursor::Hand;
        self
    }
    pub fn draggable(mut self) -> El {
        self.flags = Flags {
            hover: true,
            drag: true,
            ..self.flags
        };
        self
    }
    pub fn focusable(mut self) -> El {
        self.flags.focus = true;
        self
    }
    /// Tab and the arrows go past it: the page itself gives it the keyboard.
    pub fn passed_by(mut self) -> El {
        self.flags.passed_by = true;
        self
    }
    pub fn no_focus(mut self) -> El {
        self.flags.focus = false;
        self
    }
    /// A text field: the focus belongs here and screen shortcuts wait.
    pub fn typing(mut self) -> El {
        self.flags = Flags {
            hover: true,
            focus: true,
            typing: true,
            drag: true,
            ..self.flags
        };
        self
    }
    /// Space presses it and Enter does not: the page has a use for that, such as one button for a
    /// whole list of ticks. A gamepad still presses it.
    pub fn leaves_enter(mut self) -> El {
        self.flags.leaves_enter = true;
        self
    }
    /// The focus ring goes inside the box: rows that touch, and white fills.
    pub fn inner_ring(mut self) -> El {
        self.flags.inner_ring = true;
        self
    }
    /// Draws no focus ring; the widget shows focus itself.
    pub fn quiet_focus(mut self) -> El {
        self.flags.quiet_focus = true;
        self
    }
    /// Stops the pointer from reaching what is behind this box.
    pub fn block_pointer(mut self) -> El {
        self.flags.block = true;
        self
    }
    /// Keeps the pointer from this box and everything in it: a disabled group. It goes to what
    /// lies beneath, so a panel with such a group in it needs a [`El::block_pointer`] of its own.
    pub fn inert(mut self) -> El {
        self.flags.inert = true;
        self
    }
    pub fn cursor(mut self, c: Cursor) -> El {
        self.cursor = c;
        self
    }
    /// Fades to this fill under the pointer.
    pub fn hover_fill(mut self, c: Color) -> El {
        self.hover_fill = Some(c);
        self.flags.hover = true;
        self
    }
    pub fn press_fill(mut self, c: Color) -> El {
        self.press_fill = Some(c);
        self
    }
    /// A scrolling column. The scroll bar and focus-follows-scroll come with it.
    pub fn scroll_y(mut self) -> El {
        self.fx.scroll[1] = true;
        self.flags.hover = true;
        self.clip()
    }
    pub fn scroll_x(mut self) -> El {
        self.fx.scroll[0] = true;
        self.flags.hover = true;
        self.clip()
    }

    // --- building

    /// Adds the box and, inside it, whatever `children` builds.
    #[track_caller]
    pub fn show<R>(self, ui: &mut Ui, children: impl FnOnce(&mut Ui) -> R) -> Response {
        let covers = matches!(self.deco.fill, Fill::Solid(c) if c.a >= COVERS);
        let (index, response) = self.open(ui, Location::caller());
        ui.enter(index);
        let before = ui.stand(ui.on_room && !covers);
        children(ui);
        ui.stand(before);
        ui.leave();
        response
    }

    /// Adds the box without children.
    #[track_caller]
    pub fn leaf(self, ui: &mut Ui) -> Response {
        self.open(ui, Location::caller()).1
    }

    pub(crate) fn content(mut self, content: Content, measure: Measure) -> El {
        self.content = content;
        self.measure = measure;
        self
    }

    pub fn resolve_id(&self, ui: &mut Ui, place: &'static Location<'static>) -> Id {
        match self.key {
            Some(Key::Absolute(id)) => id,
            Some(Key::Relative(k)) => ui.parent_id().child(k),
            None => ui.auto_id(place),
        }
    }

    pub(crate) fn open(
        mut self,
        ui: &mut Ui,
        place: &'static Location<'static>,
    ) -> (u32, Response) {
        let id = self.resolve_id(ui, place);
        self.flags = ui.borrow_focus(id, self.flags);
        let response = ui.respond(id, self.flags);
        if self.hover_fill.is_some() || self.press_fill.is_some() {
            self.deco.fill = Fill::Solid(self.reactive_fill(ui, &response));
        }
        if let Some((key @ Id(0), _)) = &mut self.fx.glide {
            *key = id;
        }
        if ui.zoom != 1.0 {
            super::zoom::apply(&mut self, ui.zoom);
        }
        let index = ui.add_node(id, self);
        (index, response)
    }

    fn reactive_fill(&self, ui: &mut Ui, r: &Response) -> Color {
        let base = match self.deco.fill {
            Fill::Solid(c) => c,
            // A fill that appears on hover fades in from its own colour, not from black.
            _ => self
                .hover_fill
                .or(self.press_fill)
                .unwrap_or_default()
                .alpha(0.0),
        };
        let target = match (r.pressed, r.hovered) {
            (true, _) => self.press_fill.or(self.hover_fill).unwrap_or(base),
            (_, true) => self.hover_fill.unwrap_or(base),
            _ => base,
        };
        // A press answers in the same frame; only hovering fades.
        let motion = if r.pressed {
            Motion::Snap
        } else {
            theme::HOVER
        };
        ui.animate_color(r.id.child("fill"), target, motion)
    }

    pub(crate) fn is_named(&self) -> bool {
        matches!(self.key, Some(Key::Absolute(_)))
    }
    pub(crate) fn plain_deco(&self) -> bool {
        self.deco == Deco::PLAIN
    }
    pub(crate) fn plain_fx(&self) -> bool {
        self.fx == Fx::PLAIN
    }
}
