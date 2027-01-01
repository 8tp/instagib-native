//! The buttons of a gamepad on the screen. They go by the letters most pads have, and each maker's
//! own signs are shown in their places.

use crate::color::Color;
use crate::draw::{Border, Fill, Painter};
use crate::geom::{Corners, Rect, Vec2, rect, vec2};
use crate::text::TextStyle;

/// Whose signs are on the player's gamepad.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Maker {
    #[default]
    Xbox,
    PlayStation,
    /// Confirms with the button on the right, which has the A there.
    Nintendo,
}

// Not letters of a keyboard, so that a `keycap` never takes one for the other.
pub const A: &str = "\u{E001}";
pub const B: &str = "\u{E002}";
pub const X: &str = "\u{E003}";
pub const Y: &str = "\u{E004}";
pub const LB: &str = "\u{E005}";
pub const RB: &str = "\u{E006}";
pub const LT: &str = "\u{E007}";
pub const RT: &str = "\u{E008}";
pub const VIEW: &str = "\u{E009}";
/// Two caps in a row of hints.
pub const LB_RB: &str = "\u{E005} \u{E006}";

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Sign {
    Letters(&'static str),
    Cross,
    Circle,
    Square,
    Triangle,
}

/// The button that does what this key does everywhere, or the key itself.
pub(crate) fn for_key(key: &str) -> &str {
    match key {
        "Enter" => A,
        "Esc" => B,
        key => key,
    }
}

/// What stands on a button. None for a key of the keyboard.
pub(crate) fn sign(button: &str, maker: Maker) -> Option<Sign> {
    let (xbox, sony, nintendo) = match button {
        A => ("A", Sign::Cross, "A"),
        B => ("B", Sign::Circle, "B"),
        X => ("X", Sign::Square, "Y"),
        Y => ("Y", Sign::Triangle, "X"),
        LB => ("LB", Sign::Letters("L1"), "L"),
        RB => ("RB", Sign::Letters("R1"), "R"),
        LT => ("LT", Sign::Letters("L2"), "ZL"),
        RT => ("RT", Sign::Letters("R2"), "ZR"),
        VIEW => ("View", Sign::Letters("Create"), "−"),
        _ => return None,
    };
    Some(match maker {
        Maker::Xbox => Sign::Letters(xbox),
        Maker::PlayStation => sony,
        Maker::Nintendo => Sign::Letters(nintendo),
    })
}

impl Sign {
    /// One of the four that are drawn, to fill `r`.
    pub(crate) fn draw(self, p: &mut Painter, r: Rect, width: f32, ink: Color) {
        let at = |x: f32, y: f32| vec2(r.x + x * r.w, r.y + y * r.h);
        let mut lines =
            |ends: &[(Vec2, Vec2)]| ends.iter().for_each(|(a, b)| p.line(*a, *b, width, ink));
        let edge = Some(Border { width, color: ink });
        match self {
            Sign::Letters(_) => {}
            Sign::Cross => lines(&[
                (at(0.06, 0.06), at(0.94, 0.94)),
                (at(0.94, 0.06), at(0.06, 0.94)),
            ]),
            Sign::Circle => p.shape(r, Corners::round(r.w / 2.0), Fill::None, edge),
            Sign::Square => {
                let r = rect(r.x + 0.06 * r.w, r.y + 0.06 * r.h, 0.88 * r.w, 0.88 * r.h);
                p.shape(r, Corners::SQUARE, Fill::None, edge);
            }
            Sign::Triangle => {
                let (top, left, right) = (at(0.5, 0.02), at(0.0, 0.88), at(1.0, 0.88));
                lines(&[(top, left), (left, right), (right, top)]);
            }
        }
    }
}

/// A button's sign in the middle of `r`, as large as letters of `style`.
pub fn paint(p: &mut Painter, button: &str, maker: Maker, r: Rect, style: TextStyle, ink: Color) {
    let middle = r.center();
    match sign(button, maker) {
        Some(Sign::Letters(words)) => {
            let wide = p.number_width(words, style);
            p.number(
                words,
                style,
                vec2(
                    middle.x - wide / 2.0,
                    middle.y - style.size * style.line_height / 2.0,
                ),
                ink,
            );
        }
        Some(sign) => {
            let size = style.size * 0.8;
            sign.draw(
                p,
                rect(middle.x - size / 2.0, middle.y - size / 2.0, size, size),
                style.size * 0.1,
                ink,
            );
        }
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirm_and_back_stand_for_their_keys() {
        assert_eq!(
            [for_key("Enter"), for_key("Esc"), for_key("R")],
            [A, B, "R"]
        );
    }

    #[test]
    fn a_button_is_never_a_key() {
        for button in [A, B, X, Y, LB, RB, LT, RT] {
            for maker in [Maker::Xbox, Maker::PlayStation, Maker::Nintendo] {
                assert!(sign(button, maker).is_some());
            }
        }
        assert!(
            ["A", "B", "Esc", "LB", ""]
                .iter()
                .all(|key| sign(key, Maker::PlayStation).is_none())
        );
        // The button on the left has the other letter there.
        assert_eq!(sign(X, Maker::Nintendo), Some(Sign::Letters("Y")));
        assert!(LB_RB.split(' ').eq([LB, RB]));
    }
}
