//! The design tokens, from design/tokens.json. The rules behind them are in design/spec.md.
//!
//! What a theme may change is a function here: `theme::fg()` is the text colour of the theme
//! in use. `Ui::set_theme` changes it, and every `Ui` draws with its own. What stays the same
//! in every theme is a constant.

use crate::color::Color;
use crate::draw::Shadow;
use crate::geom::vec2;
use crate::motion::{Curve, Motion};
use crate::text::{Face, TextStyle};
use std::cell::Cell;

/// Ink and accent at a share, as fills over a plate.
const fn ink(alpha: f32) -> Color {
    Color::hex(0xE8E8E8).alpha(alpha)
}

/// Makes the struct a theme is, its first values, and one function for each of them. The
/// functions read plain cells of this thread, so they cost about as much as a constant.
macro_rules! tokens {
    ($($(#[$doc:meta])* $name:ident: $type:ty = $value:expr;)*) => {
        /// Everything a theme decides for the menus.
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Theme {
            $($(#[$doc])* pub $name: $type,)*
        }

        impl Theme {
            /// The theme everybody starts with.
            pub const DOWN_RANGE: Theme = Theme { $($name: $value),* };

            /// Makes it the theme of this thread.
            pub(crate) fn wear(&self) {
                NOW.with(|now| { $(now.$name.set(self.$name);)* });
            }
        }

        struct Now { $($name: Cell<$type>),* }

        thread_local! {
            static NOW: Now = const { Now { $($name: Cell::new($value)),* } };
        }

        $($(#[$doc])* pub fn $name() -> $type { NOW.with(|now| now.$name.get()) })*
    };
}

tokens! {
    /// To read.
    fg: Color = Color::hex(0xE8E8E8);
    /// Second rank.
    fg_dim: Color = Color::hex(0xB0B0B0);
    /// Labels and column heads.
    fg_faint: Color = Color::hex(0x848484);
    /// The same two for words that stand on the room itself, without a panel under them.
    room_dim: Color = Color::hex(0xB0B0B0);
    room_faint: Color = Color::hex(0x8A8A8A);
    /// Disabled.
    fg_off: Color = Color::hex(0x5D5D5D);
    /// Solid steps from the plate towards the ink.
    ink_400: Color = Color::hex(0x3B3B3B);
    ink_500: Color = Color::hex(0x5D5D5D);
    ink_600: Color = Color::hex(0x848484);
    ink_800: Color = Color::hex(0xCFCFCF);

    /// You, your row, the primary action, the selected thing, focus.
    signal: Color = Color::hex(0xFFFFFF);
    signal_hover: Color = Color::hex(0xD6D6D6);
    signal_pressed: Color = Color::hex(0x9C9C9C);
    on_signal: Color = Color::hex(0x0A0A0A);
    /// A personal best and destructive actions, nothing else. As text and strokes.
    hot: Color = Color::hex(0xFF5A36);
    /// The podium as text and strokes. The plates are `GOLD`, `SILVER` and `BRONZE`.
    gold: Color = Color::hex(0xE9CF7A);
    /// The rank tiers, the lowest first.
    tiers: [Color; 8] = [
        Color::hex(0x848484),
        Color::hex(0xC98A5B),
        Color::hex(0xC9CDD2),
        Color::hex(0xE9CF7A),
        Color::hex(0x8CBFB6),
        Color::hex(0x8FAFD8),
        Color::hex(0xB39BD3),
        Color::hex(0xE8E8E8),
    ];

    /// The only panel: over the blurred range.
    plate: Color = Color::hex(0x0D0D0D).alpha(0.82);
    /// The same where nothing is blurred behind it.
    plate_no_blur: Color = Color::hex(0x0D0D0D).alpha(0.95);
    plate_solid: Color = Color::hex(0x101010);
    /// Panels above panels.
    raise_1: Color = Color::hex(0x1A1A1A);
    raise_2: Color = Color::hex(0x232323);
    raise_3: Color = Color::hex(0x2E2E2E);
    plate_edge: Color = ink(0.08);
    row: Color = ink(0.045);
    row_hover: Color = ink(0.085);
    row_on: Color = ink(0.13);
    row_pressed: Color = ink(0.17);
    field: Color = ink(0.06);
    field_focus: Color = ink(0.09);
    disabled: Color = ink(0.03);
    keycap: Color = ink(0.10);
    seam: Color = ink(0.09);
    seam_strong: Color = ink(0.20);
    /// How far the room behind a panel is blurred, in logical pixels; 0 is not at all.
    blur: f32 = 28.0;
    /// Behind text that has no plate, faded out.
    scrim: Color = Color::hex(0x030303);
    /// Over the room, where text without a plate could not be read on it. Mostly clear.
    wash: Color = Color::hex(0x0D0D0D).alpha(0.0);
    /// The panels are light and the ink is dark.
    light: bool = false;

    /// Seams and the edge of a plate.
    line: f32 = 1.0;
    /// Strokes of icons on their grid of 24.
    icon_stroke: f32 = 2.0;
    /// Cut widths; a cut is twice as tall as it is wide.
    cut_plate: f32 = 16.0;
    cut_panel: f32 = 14.0;
    cut_button: f32 = 10.0;
    cut_button_big: f32 = 13.0;
    cut_avatar: f32 = 7.0;
    cut_place: f32 = 6.0;
    row_h: f32 = 40.0;
    row_board_h: f32 = 44.0;
    /// A row of the settings.
    row_desk_h: f32 = 40.0;
    /// Multiplies the gaps between things.
    air: f32 = 1.0;
    /// The width of big numbers, in percent.
    number_width: f32 = 75.0;

    /// The run display.
    hud_ink: Color = Color::hex(0xFFFFFF);
    hud_opacity: f32 = 1.0;
    /// The share of the ink that what it says second has.
    hud_quiet: f32 = 0.72;
    /// The player picked the ink, so it stays whatever is behind it.
    hud_own: bool = false;
    /// The thin edge around its text.
    hud_edge: Shadow = Shadow { offset: vec2(0.0, 0.0), blur: 1.5, spread: 1.0, color: Color::BLACK.alpha(0.85) };
    /// How much of a letter's size its edge is at least, for a room that is not dark. 0 is the
    /// quiet edge of a dark one, the same on every size.
    hud_grows: f32 = 0.0;
    /// How much of the run display is left behind the pause.
    hud_paused: f32 = 0.38;
}

impl Theme {
    /// The two quiet inks, as they are on a panel or as they are on the bare room.
    pub(crate) fn wear_quiet(&self, on_room: bool) {
        let (dim, faint) = if on_room {
            (self.room_dim, self.room_faint)
        } else {
            (self.fg_dim, self.fg_faint)
        };
        NOW.with(|now| {
            now.fg_dim.set(dim);
            now.fg_faint.set(faint);
        });
    }
}

impl Default for Theme {
    fn default() -> Theme {
        Theme::DOWN_RANGE
    }
}

/// What the run display says second.
pub fn hud_dim() -> Color {
    hud_ink().fade(hud_quiet())
}

/// How wide the edge of small letters is in a room that is not dark, in pixels.
const LEAST_EDGE: f32 = 2.0;

/// The edge of the run display's letters of this size. It stays the same for a whole run, or its
/// letters would have to be made again.
pub fn hud_edge_at(size: f32) -> Shadow {
    let (edge, grows) = (hud_edge(), hud_grows());
    let least = if grows > 0.0 {
        (size * grows).max(LEAST_EDGE)
    } else {
        0.0
    };
    Shadow {
        blur: edge.blur.max(least),
        spread: edge.spread.max(least),
        ..edge
    }
}

/// The edge of a menu text of this size that is on the room itself, with no plate and no shade: the
/// darkness that the menus' ink is made for, close round the letters. None in a dark room.
pub fn room_edge(size: f32) -> Shadow {
    let wide = (size * 0.04).max(LEAST_EDGE);
    let color = scrim().alpha(if hud_grows() > 0.0 { 0.95 } else { 0.0 });
    Shadow {
        offset: vec2(0.0, 0.0),
        blur: wide,
        spread: wide,
        color,
    }
}

// The same in every theme: fills whose text sits on the fill itself.
pub const HOT: Color = Color::hex(0xFF5A36);
pub const ON_HOT: Color = Color::hex(0x140400);
pub const GOLD: Color = Color::hex(0xE9CF7A);
pub const SILVER: Color = Color::hex(0xC9CDD2);
pub const BRONZE: Color = Color::hex(0xC98A5B);
/// The two sides of a match between teams. Each has a mark of its own as well.
pub const RED_SIDE: Color = Color::hex(0xF0607D);
pub const BLUE_SIDE: Color = Color::hex(0x58A6F4);
/// The sensitivity finder: its two kinds of rounds, better and worse, and where flicks end that are
/// not clean. Each has a shape, a sign or a place of its own as well.
pub const FLICK: Color = Color::hex(0xB39BD3);
pub const TRACK: Color = Color::hex(0x2FD7BC);
pub const GAIN: Color = Color::hex(0x77DC98);
pub const LOSS: Color = Color::hex(0xFF7070);
pub const OVER: Color = Color::hex(0xFF8A1F);
pub const UNDER: Color = Color::hex(0x4DABF7);
pub const ON_METAL: Color = Color::hex(0x111111);
/// The two inks a room may ask for, and the edge of each. On every brightness one ink has 4.5:1.
pub const ROOM_LIGHT: Color = Color::WHITE;
pub const ROOM_DARK: Color = Color::hex(0x050505);
pub const EDGE_LIGHT: Color = Color::WHITE;
pub const EDGE_DARK: Color = Color::BLACK;
/// A badge that cannot be had yet is pressed into the page, in these greys.
pub const PRESSED: Color = Color::hex(0x313131);
pub const PRESSED_LIGHT: Color = Color::hex(0x3E3E3E);
pub const PRESSED_INK: Color = Color::hex(0x1A1A1A);

pub const S1: f32 = 4.0;
pub const S2: f32 = 8.0;
pub const S3: f32 = 12.0;
pub const S4: f32 = 16.0;
pub const S5: f32 = 24.0;
pub const S6: f32 = 32.0;
pub const S7: f32 = 48.0;
pub const S8: f32 = 64.0;
pub const S9: f32 = 96.0;

/// The player card is the same card in every theme.
pub const CUT_CARD: f32 = 22.0;

/// First place and your own row, pinned above and below a board.
pub const ROW_PINNED_H: f32 = 60.0;
pub const CONTROL_H: f32 = 44.0;
pub const BUTTON_BIG_H: f32 = 64.0;
pub const SEG_H: f32 = 36.0;
/// The same with the icon over the word.
pub const WIDE_H: f32 = 54.0;
/// The buttons of the top bar.
pub const NAV_H: f32 = 46.0;

/// How many device pixels make a logical one, from the window's height in device pixels and
/// the player's own setting. Give it to `Ui::set_window`.
pub fn ui_scale(window_height: u32, user_scale: f32) -> f32 {
    (window_height as f32 / 1080.0).clamp(0.8, 2.0) * user_scale
}

/// The white bar at the left edge of your row or the selected one.
pub const YOU_BAR: f32 = 3.0;

pub const HOVER: Motion = Motion::linear(80.0);
pub const FOCUS: Motion = Motion::glide(100.0);
/// A bar sliding from one word or row to the next.
pub const SLIDE: Motion = Motion::glide(120.0);
pub const PANEL: Motion = Motion::glide(160.0);
pub const DIGIT_MS: f32 = 420.0;
pub const DIGIT_STAGGER_MS: f32 = 50.0;
pub const DIGIT_ROLL: Motion = Motion::curve(DIGIT_MS, Curve::OVERSHOOT);

pub const DISPLAY_WEIGHT: f32 = 600.0;
const fn display(size: f32, line: f32) -> TextStyle {
    TextStyle {
        line_height: line / size,
        ..TextStyle::new(Face::Display, size, DISPLAY_WEIGHT)
    }
}
/// Stands for the width the theme gives its numbers; `TextStyle::resolved` puts it in.
pub(crate) const NUMBER_WIDTH: f32 = 0.0;
/// Scores, ranks and big stats at any size.
pub const fn number(size: f32) -> TextStyle {
    let base = TextStyle::new(Face::Display, size, DISPLAY_WEIGHT);
    TextStyle {
        width: NUMBER_WIDTH,
        line_height: 1.0,
        tabular: true,
        ..base
    }
}
const fn body(size: f32, line: f32, weight: f32) -> TextStyle {
    TextStyle {
        line_height: line / size,
        ..TextStyle::new(Face::Body, size, weight)
    }
}
const fn mono(size: f32, line: f32, weight: f32) -> TextStyle {
    TextStyle {
        line_height: line / size,
        tabular: true,
        ..TextStyle::new(Face::Mono, size, weight)
    }
}

pub const HERO: TextStyle = display(88.0, 88.0);
pub const HERO_COMPACT: TextStyle = display(68.0, 68.0);
pub const TITLE: TextStyle = display(52.0, 54.0);
pub const HEADING: TextStyle = display(38.0, 40.0);
pub const SUBHEAD: TextStyle = display(22.0, 26.0);

pub const SCORE: TextStyle = TextStyle {
    line_height: 0.9,
    ..number(152.0)
};
pub const NUM_XL: TextStyle = number(96.0);
pub const NUM_L: TextStyle = number(56.0);
pub const NUM_M: TextStyle = number(40.0);
pub const NUM_S: TextStyle = number(28.0);

pub const LEAD: TextStyle = body(21.0, 30.0, 400.0);
pub const BODY: TextStyle = body(16.0, 23.0, 400.0);
pub const BODY_BOLD: TextStyle = body(16.0, 23.0, 700.0);
pub const BUTTON: TextStyle = body(15.5, 16.0, 700.0);
pub const BUTTON_BIG: TextStyle = body(21.0, 22.0, 700.0);
pub const TAB: TextStyle = body(16.0, 20.0, 700.0);
pub const LABEL: TextStyle = body(14.0, 18.0, 400.0);
pub const LABEL_BOLD: TextStyle = body(14.0, 18.0, 700.0);
/// Column heads. Sentence case, `FG_FAINT`.
pub const HEAD: TextStyle = body(12.5, 16.0, 400.0);

pub const CELL: TextStyle = mono(14.5, 18.0, 500.0);
pub const CELL_SMALL: TextStyle = mono(12.5, 16.0, 500.0);
pub const KEYCAP_TEXT: TextStyle = mono(11.5, 12.0, 600.0);
