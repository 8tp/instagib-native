//! Words and numbers.

use crate::color::Color;
use crate::draw::Shadow;
use crate::geom::{Corners, Vec2, vec2};
use crate::motion::Motion;
use crate::text::TextStyle;
use crate::theme;
use crate::ui::Ui;
use crate::ui::layout::{Layoutable, Measure};
use crate::ui::node::{Content, El, Shadows, Widget, add_shadow, block};
use crate::ui::respond::Response;
use std::fmt::{Display, Write};
use std::panic::Location;

/// A string in one style. It wraps at the width it is given.
pub struct Text<'a> {
    el: El,
    s: &'a str,
    style: TextStyle,
    color: Color,
    align: f32,
    max_lines: u16,
    shadow: Shadows,
}

pub fn text(s: &str, style: TextStyle) -> Text<'_> {
    Text {
        el: block(),
        s,
        style,
        color: theme::fg(),
        align: 0.0,
        max_lines: 0,
        shadow: [None; 2],
    }
}

/// One line that ends in an ellipsis when it does not fit: names in rows and cells.
pub fn line(s: &str, style: TextStyle) -> Text<'_> {
    text(s, style).max_lines(1)
}

impl Widget for Text<'_> {
    fn el_mut(&mut self) -> &mut El {
        &mut self.el
    }
}

impl Text<'_> {
    pub fn color(mut self, c: Color) -> Self {
        self.color = c;
        self
    }
    pub fn center(mut self) -> Self {
        self.align = 0.5;
        self
    }
    pub fn right(mut self) -> Self {
        self.align = 1.0;
        self
    }
    /// Cuts the text with an ellipsis after this many lines.
    pub fn max_lines(mut self, n: u16) -> Self {
        self.max_lines = n;
        self
    }
    /// A soft shadow, to stay readable over the range. A second one goes on top of it.
    pub fn shadow(mut self, s: Shadow) -> Self {
        add_shadow(&mut self.shadow, s);
        self
    }
    #[track_caller]
    pub fn show(self, ui: &mut Ui) -> Response {
        let id = ui.shape_one(self.s, ui.zoom_text(self.style));
        let colors = ui.add_colors([self.color]);
        let Text {
            align,
            max_lines,
            shadow,
            ..
        } = self;
        let content = Content::Text {
            id,
            align,
            max_lines,
            colors,
            shadow,
        };
        let measure = Measure::Text {
            id,
            max_lines,
            cut: max_lines == 1,
        };
        self.el
            .content(content, measure)
            .open(ui, Location::caller())
            .1
    }
}

/// `line` filled with a gradient, like CSS `background-clip: text`. `degrees` as in CSS.
#[track_caller]
pub fn gradient_line(
    ui: &mut Ui,
    mut el: El,
    s: &str,
    style: TextStyle,
    degrees: f32,
    stops: &[(f32, Color)],
) -> Response {
    let id = ui.shape_one(s, ui.zoom_text(style));
    el.measure = Measure::Text {
        id,
        max_lines: 1,
        cut: true,
    };
    // A canvas draws at the zoom, so it takes the words at their own size.
    let id = ui.shape_one(s, style);
    ui.canvas(el, |p, size| {
        p.gradient_text(id, Vec2::ZERO, size.x, size.to_rect(), degrees, stops)
    })
}

/// Pieces of one line or paragraph with their own style and colour, wrapped together.
pub struct Spans<'a> {
    el: El,
    parts: &'a [(&'a str, TextStyle, Color)],
    max_lines: u16,
    align: f32,
    shadow: Shadows,
}

/// `spans(&[("+14 ", CELL, HOT), ("on your best", LABEL, FG_DIM)])`, at most eight pieces.
pub fn spans<'a>(parts: &'a [(&'a str, TextStyle, Color)]) -> Spans<'a> {
    Spans {
        el: block(),
        parts,
        max_lines: 0,
        align: 0.0,
        shadow: [None; 2],
    }
}

impl Widget for Spans<'_> {
    fn el_mut(&mut self) -> &mut El {
        &mut self.el
    }
}

impl Spans<'_> {
    pub fn max_lines(mut self, n: u16) -> Self {
        self.max_lines = n;
        self
    }
    pub fn right(mut self) -> Self {
        self.align = 1.0;
        self
    }
    /// As of a [`Text`].
    pub fn shadow(mut self, s: Shadow) -> Self {
        add_shadow(&mut self.shadow, s);
        self
    }
    #[track_caller]
    pub fn show(self, ui: &mut Ui) -> Response {
        debug_assert!(self.parts.len() <= 8, "at most eight spans");
        let n = self.parts.len().min(8);
        let mut pieces = [("", theme::BODY); 8];
        for (to, from) in pieces.iter_mut().zip(self.parts) {
            *to = (from.0, ui.zoom_text(from.1));
        }
        let id = ui.res.text.shape(&pieces[..n]);
        let colors = ui.add_colors(self.parts.iter().map(|p| p.2));
        let Spans {
            align,
            max_lines,
            shadow,
            ..
        } = self;
        let content = Content::Text {
            id,
            align,
            max_lines,
            colors,
            shadow,
        };
        let measure = Measure::Text {
            id,
            max_lines,
            cut: max_lines == 1,
        };
        self.el
            .content(content, measure)
            .open(ui, Location::caller())
            .1
    }
}

/// A value that changes all the time. Its digits are prepared once per style: showing another
/// number shapes nothing, rasterises nothing and allocates nothing.
pub struct Number<T> {
    el: El,
    value: T,
    style: TextStyle,
    color: Color,
    align: f32,
    shadow: Shadows,
    room: Option<&'static str>,
}

/// `number(format_args!("{:.1}", seconds), NUM_L)`. Use a tabular style.
pub fn number<T: Display>(value: T, style: TextStyle) -> Number<T> {
    Number {
        el: block(),
        value,
        style,
        color: theme::fg(),
        align: 0.0,
        shadow: [None; 2],
        room: None,
    }
}

impl<T> Widget for Number<T> {
    fn el_mut(&mut self) -> &mut El {
        &mut self.el
    }
}

impl<T: Display> Number<T> {
    pub fn color(mut self, c: Color) -> Self {
        self.color = c;
        self
    }
    pub fn center(mut self) -> Self {
        self.align = 0.5;
        self
    }
    pub fn right(mut self) -> Self {
        self.align = 1.0;
        self
    }
    pub fn shadow(mut self, s: Shadow) -> Self {
        add_shadow(&mut self.shadow, s);
        self
    }
    /// Keeps at least the width of `widest`, such as `"00.0"`, so nothing beside it moves
    /// and the layout holds while the value changes.
    pub fn room_for(mut self, widest: &'static str) -> Self {
        self.room = Some(widest);
        self
    }
    #[track_caller]
    pub fn show(self, ui: &mut Ui) -> Response {
        let chars = ui.add_chars(|s| {
            // Writing to a string only fails when the value's own `Display` does.
            let _ = write!(s, "{}", self.value);
        });
        let Number {
            style,
            color,
            align,
            shadow,
            ..
        } = self;
        let style = ui.zoom_text(style);
        let room = self.room.map_or(0.0, |r| ui.number_width(r, style));
        let width = ui.chars_width(chars, style).max(room);
        let size = vec2(width, style.size * style.line_height);
        let content = Content::Number {
            chars,
            style,
            color,
            align,
            shadow,
        };
        self.el
            .content(content, Measure::Fixed(size))
            .open(ui, Location::caller())
            .1
    }
}

/// A number whose digits roll up from zero, each a little after the one before it.
pub struct Roll<'a> {
    el: El,
    value: &'a str,
    style: TextStyle,
    color: Color,
    motion: Motion,
}

/// Start it again by giving it another `key`.
pub fn roll(value: &str, style: TextStyle) -> Roll<'_> {
    Roll {
        el: block(),
        value,
        style,
        color: theme::fg(),
        motion: theme::DIGIT_ROLL,
    }
}

impl Widget for Roll<'_> {
    fn el_mut(&mut self) -> &mut El {
        &mut self.el
    }
}

impl Roll<'_> {
    pub fn color(mut self, c: Color) -> Self {
        self.color = c;
        self
    }
    pub fn motion(mut self, m: Motion) -> Self {
        self.motion = m;
        self
    }
    #[track_caller]
    pub fn show(self, ui: &mut Ui) -> Response {
        let Roll {
            mut el,
            value,
            style,
            color,
            motion,
        } = self;
        let id = el.resolve_id(ui, Location::caller());
        let line = style.size * style.line_height;
        let mut turns = [0.0f32; 16];
        for (i, (turn, ch)) in turns.iter_mut().zip(value.chars()).enumerate() {
            let digit = ch.to_digit(10).unwrap_or(0) as f32;
            let slot = id.child(i);
            if !ui.has_animation(slot) && !ui.reduced_motion() {
                ui.restart(slot, 0.0);
            }
            *turn = ui.animate_move(
                slot,
                digit,
                motion.delay(i as f32 * theme::DIGIT_STAGGER_MS),
            );
        }
        let size = vec2(ui.number_width(value, style), line);
        el = el.id(id).size(size.x, size.y);
        ui.canvas(el, |p, size| {
            // Room for the tops of digits that swing past their place.
            let window = crate::geom::rect(0.0, -line * 0.04, size.x, line * 1.08);
            p.clipped(window, Corners::SQUARE, |p| {
                let mut x = 0.0;
                for (ch, turn) in value.chars().zip(turns) {
                    x += draw_reel(p, ch, turn, x, style, color);
                }
            });
        })
    }
}

/// One column of digits standing at `turn`. Returns its width.
fn draw_reel(
    p: &mut crate::draw::Painter,
    ch: char,
    turn: f32,
    x: f32,
    style: TextStyle,
    color: Color,
) -> f32 {
    let mut buf = [0u8; 4];
    if !ch.is_ascii_digit() {
        return p.number(ch.encode_utf8(&mut buf), style, vec2(x, 0.0), color);
    }
    let line = style.size * style.line_height;
    let mut width = 0.0;
    let first = turn.floor();
    for n in [first, first + 1.0] {
        let digit = char::from(b'0' + (n as i32).rem_euclid(10) as u8);
        width = p.number(
            digit.encode_utf8(&mut buf),
            style,
            vec2(x, (n - turn) * line),
            color,
        );
    }
    width
}
