//! The buttons, drawn by us: a flat cap like a key's, with a letter, a shape or its place. Three families;
//! a controller nobody knows gets Xbox's letters. No maker's marks. `src/pad/glyphs.ts` of the web game, whose
//! rounded boxes are paths here: the toolkit draws no others.

use std::cell::RefCell;
use std::collections::HashMap;

use aim_ui::prelude::*;

use crate::kind::{Family, Model};
use crate::setup::Button;

/// A button, or a stick that is to be moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sign {
    Button(Button),
    LeftStick,
    RightStick,
    /// Left and right on the cross: a slider.
    Sides,
}

/// What a button on the back is called, the letters on it, and how it looks.
type Back = (&'static str, &'static str, How);
#[derive(Clone, Copy, PartialEq)]
enum How {
    /// Seen from behind, under the fingers.
    Paddle(bool),
    Shoulder(bool),
    Small,
    /// With an arrow to the left or to the right.
    Pill(bool),
}

fn back(model: Model, family: Family, nth: usize) -> Option<Back> {
    use How::*;
    let all: &[Back] = match (model, family) {
        (Model::Edge, _) => &[
            ("Left Fn", "Fn", Pill(false)),
            ("Right Fn", "Fn", Pill(true)),
            ("Left back button", "L", Paddle(false)),
            ("Right back button", "R", Paddle(true)),
        ],
        (Model::Switch2, _) => &[("GL", "GL", Paddle(false)), ("GR", "GR", Paddle(true)), ("C", "C", Small)],
        (Model::Steam, _) => &[
            ("R4", "R4", Paddle(true)),
            ("R5", "R5", Paddle(true)),
            ("L4", "L4", Paddle(false)),
            ("L5", "L5", Paddle(false)),
        ],
        // A pair of Joy-Con.
        (Model::Plain, Family::Nintendo) => &[
            ("Left SL", "SL", Shoulder(false)),
            ("Left SR", "SR", Shoulder(true)),
            ("Right SL", "SL", Shoulder(false)),
            ("Right SR", "SR", Shoulder(true)),
        ],
        _ => &[
            ("Paddle 1", "P1", Paddle(true)),
            ("Paddle 2", "P2", Paddle(true)),
            ("Paddle 3", "P3", Paddle(false)),
            ("Paddle 4", "P4", Paddle(false)),
        ],
    };
    all.get(nth).copied()
}

/// Which of the four on the back.
fn nth_back(button: Button) -> Option<usize> {
    [Button::P1, Button::P2, Button::P3, Button::P4].iter().position(|b| *b == button)
}

/// The button, as its maker calls it.
pub fn word(family: Family, model: Model, button: Button) -> &'static str {
    use Button::*;
    let [xbox, sony, nintendo] = match button {
        A => ["A", "Cross", "B"],
        B => ["B", "Circle", "A"],
        X => ["X", "Square", "Y"],
        Y => ["Y", "Triangle", "X"],
        Lb => ["LB", "L1", "L"],
        Rb => ["RB", "R1", "R"],
        Lt => ["LT", "L2", "ZL"],
        Rt => ["RT", "R2", "ZR"],
        View => ["View", "Create", "Minus"],
        Menu => ["Menu", "Options", "Plus"],
        Home => ["Guide", "PS", "Home"],
        Touch => ["Share", "Touchpad", "Capture"],
        Ls => ["Left stick click"; 3],
        Rs => ["Right stick click"; 3],
        Up => ["D-pad up"; 3],
        Down => ["D-pad down"; 3],
        Left => ["D-pad left"; 3],
        Right => ["D-pad right"; 3],
        P1 | P2 | P3 | P4 => {
            return nth_back(button).and_then(|n| back(model, family, n)).map_or("Another button", |b| b.0);
        }
    };
    match family {
        Family::Xbox => xbox,
        Family::PlayStation => sony,
        Family::Nintendo => nintendo,
    }
}

/// The button that says yes. On Nintendo's the other way round, as people know it from there.
pub fn yes(family: Family) -> Button {
    if family == Family::Nintendo { Button::B } else { Button::A }
}

pub fn no(family: Family) -> Button {
    if family == Family::Nintendo { Button::A } else { Button::B }
}

pub const INK: Color = Color::hex(0x241630);
const PAPER: &str = "#fbf0dc";
/// What is pressed lights up.
const LIT: &str = "#ffc71f";

/// Letters on a button: where their middle is, and how large, on the 32 by 32 of the drawing.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Letters {
    words: &'static str,
    at: [f32; 2],
    size: f32,
}

#[derive(Clone, Copy)]
struct Art {
    /// What lies under it, a little larger and all in ink, where it stands on a picture.
    under: Icon,
    plain: Icon,
    lit: Icon,
    letters: Option<Letters>,
}

const DISC: &str = r#"<circle fill="@" cx="16" cy="16" r="14"/>"#;
const PILL: &str = r#"<path fill="@" d="M12 6h8a10 10 0 0 1 10 10v0a10 10 0 0 1 -10 10h-8a10 10 0 0 1 -10 -10v-0a10 10 0 0 1 10 -10z"/>"#;
const SHOULDERS: [&str; 2] = [
    r#"<path fill="@" d="M30 9q0-2-2-2H13Q2 7 2 18v5q0 2 2 2h24q2 0 2-2z"/>"#,
    r#"<path fill="@" d="M2 9q0-2 2-2h15q11 0 11 11v5q0 2-2 2H4q-2 0-2-2z"/>"#,
];
const TRIGGERS: [&str; 2] = [
    r#"<path fill="@" d="M28 4q0-2-2-2h-9Q6 2 4 17L3 28q0 2 2 2h21q2 0 2-2z"/>"#,
    r#"<path fill="@" d="M4 4q0-2 2-2h9q11 0 13 15l1 11q0 2-2 2H6q-2 0-2-2z"/>"#,
];
const PADDLES: [&str; 2] = [
    r#"<path fill="@" d="M2 6q0-3 3-3h18q5 0 4 5l-2 9q-1 4-5 5-5 1-6 5l-.500 2q-.500 2-2.500 2h-3Q6.500 31 6 29z"/>"#,
    r#"<path fill="@" d="M30 6q0-3-3-3H9Q4 3 5 8l2 9q1 4 5 5 5 1 6 5l.500 2q.500 2 2.500 2h3q2 0 2.500-2z"/>"#,
];
const CROSS: &str = r##"<path fill="#9a8aa6" d="M12 3q0-1.500 1.500-1.500h5q1.500 0 1.500 1.500v9h9q1.500 0 1.500 1.500v5q0 1.500-1.500 1.500h-9v9q0 1.500-1.500 1.500h-5q-1.500 0-1.500-1.500v-9H3q-1.500 0-1.500-1.500v-5Q1.500 12 3 12h9z"/>"##;
/// The arm to press is an arrow, and the cross behind it steps back: read at 17 px.
const ARM: &str = "M12 13V8.500H8.300L16 .5l7.700 8H20V13q0 1.200-1.200 1.200h-5.600Q12 14.200 12 13z";

/// Yellow, with an edge in ink.
fn yellow(d: &str, turned: u32) -> String {
    let turn = if turned == 0 { String::new() } else { format!(r#" transform="rotate({turned} 16 16)""#) };
    format!(
        r##"<path fill="#241630" stroke="#241630" stroke-width="1.4" stroke-linejoin="round" stroke-linecap="round" d="{d}"{turn}/><path fill="#ffc71f" d="{d}"{turn}/>"##
    )
}

fn stroke(d: &str, width: f32) -> String {
    format!(
        r##"<path fill="none" stroke="#241630" stroke-width="{width}" stroke-linejoin="round" stroke-linecap="round" d="{d}"/>"##
    )
}

fn letters(words: &'static str, x: f32, y: f32) -> Option<Letters> {
    Some(Letters { words, at: [x, y], size: if words.chars().count() > 1 { 15.0 } else { 20.0 } })
}

/// What is drawn of a sign, and the letters on it.
fn shapes(sign: Sign, family: Family, model: Model) -> (String, Option<Letters>) {
    use Button::*;
    let (sony, nintendo) = (family == Family::PlayStation, family == Family::Nintendo);
    let button = match sign {
        Sign::Button(button) => button,
        Sign::Sides => return (format!("{CROSS}{}{}", yellow(ARM, 270), yellow(ARM, 90)), None),
        stick => {
            let arrows = "M12.500 3.500h7L16 0zM12.500 28.500h7L16 32zM3.500 12.500v7L0 16zM28.500 12.500v7L32 16z";
            let side = if stick == Sign::LeftStick { "L" } else { "R" };
            let round = r#"<circle fill="@" cx="16" cy="16" r="10.500"/>"#;
            return (
                format!("{round}{}", yellow(arrows, 0)),
                Some(Letters { words: side, at: [16.0, 16.0], size: 15.0 }),
            );
        }
    };
    let own = || word(family, model, button);
    match button {
        A if sony => (format!("{DISC}{}", stroke("M10.500 10.500l11 11M21.500 10.500l-11 11", 3.0)), None),
        B if sony => {
            let ring = r##"<circle fill="none" stroke="#241630" stroke-width="3" cx="16" cy="16" r="6.500"/>"##;
            (format!("{DISC}{ring}"), None)
        }
        X if sony => (format!("{DISC}{}", stroke("M10 10h12v12H10z", 3.0)), None),
        Y if sony => (format!("{DISC}{}", stroke("M16 8.500l7.200 12.500H8.800z", 3.0)), None),
        A | B | X | Y => (DISC.into(), letters(own(), 16.0, 16.0)),
        Lb | Rb => (SHOULDERS[usize::from(button == Rb)].into(), letters(own(), 16.0, 16.5)),
        Lt => (TRIGGERS[0].into(), letters(own(), 17.0, 19.0)),
        Rt => (TRIGGERS[1].into(), letters(own(), 15.0, 19.0)),
        // A stick from above, and that it is pushed in.
        Ls | Rs => {
            let side = if button == Ls { "L" } else { "R" };
            let round = r#"<circle fill="@" cx="16" cy="13.500" r="12"/>"#;
            (
                format!("{round}{}", yellow("M9.500 27h13L16 32z", 0)),
                Some(Letters { words: side, at: [16.0, 13.5], size: 17.0 }),
            )
        }
        Up => (format!("{CROSS}{}", yellow(ARM, 0)), None),
        Right => (format!("{CROSS}{}", yellow(ARM, 90)), None),
        Down => (format!("{CROSS}{}", yellow(ARM, 180)), None),
        Left => (format!("{CROSS}{}", yellow(ARM, 270)), None),
        View if nintendo => (format!("{DISC}{}", stroke("M9.500 16h13", 3.0)), None),
        View if sony => {
            (format!("{PILL}{}", stroke("M10 12l2.500 3M16 10.500v4M22 12l-2.500 3M12 20.500h8", 2.2)), None)
        }
        View => (format!("{DISC}{}", stroke("M8.500 10h9v8h-9zM13.500 14.500h10v8h-10z", 2.2)), None),
        Menu if nintendo => (format!("{DISC}{}", stroke("M9.500 16h13M16 9.500v13", 3.0)), None),
        Menu => {
            let under = if sony { PILL } else { DISC };
            (format!("{under}{}", stroke("M10 11.500h12M10 16h12M10 20.500h12", 2.2)), None)
        }
        Home => (format!(r##"{DISC}<path fill="#241630" d="M16 8l9 8h-2.500v7h-13v-7H7z"/>"##), None),
        Touch if nintendo => {
            let parts = r##"<path fill="@" d="M8 3h16a5 5 0 0 1 5 5v16a5 5 0 0 1 -5 5h-16a5 5 0 0 1 -5 -5v-16a5 5 0 0 1 5 -5z"/><circle fill="none" stroke="#241630" stroke-width="3" cx="16" cy="16" r="6"/>"##;
            (parts.into(), None)
        }
        Touch if sony => {
            let pad = r#"<path fill="@" d="M5.5 6h21a4 4 0 0 1 4 4v12a4 4 0 0 1 -4 4h-21a4 4 0 0 1 -4 -4v-12a4 4 0 0 1 4 -4z"/>"#;
            (format!("{pad}{}", yellow("M6 21h20v2.500H6z", 0)), None)
        }
        Touch => (format!("{DISC}{}", stroke("M9.500 16v6.500h13V16M16 18.500V8.500M12 12l4-4 4 4", 2.2)), None),
        P1 | P2 | P3 | P4 => {
            let (_, words, how) =
                nth_back(button).and_then(|n| back(model, family, n)).unwrap_or(("", "?", How::Small));
            match how {
                How::Small => {
                    let square = r#"<path fill="@" d="M10 4h12a6 6 0 0 1 6 6v12a6 6 0 0 1 -6 6h-12a6 6 0 0 1 -6 -6v-12a6 6 0 0 1 6 -6z"/>"#;
                    (square.into(), letters(words, 16.0, 16.0))
                }
                How::Pill(right) => {
                    let arrow = if right { "M24.500 11v10l7-5z" } else { "M7.500 11v10L.5 16z" };
                    (format!("{PILL}{}", yellow(arrow, 0)), letters(words, if right { 14.0 } else { 18.0 }, 16.0))
                }
                How::Shoulder(right) => (SHOULDERS[usize::from(right)].into(), letters(words, 16.0, 16.5)),
                How::Paddle(right) => {
                    let size = if words.len() > 1 { 14.0 } else { 17.0 };
                    let at = [if right { 18.0 } else { 14.0 }, 13.0];
                    (PADDLES[usize::from(right)].into(), Some(Letters { words, at, size }))
                }
            }
        }
    }
}

thread_local! {
    static ARTS: RefCell<HashMap<(Sign, Family, Model), Art>> = RefCell::default();
}

/// Each is put together once. There are fewer than two hundred of them, and the toolkit wants them to stay.
fn art(sign: Sign, family: Family, model: Model) -> Art {
    ARTS.with_borrow_mut(|arts| {
        *arts.entry((sign, family, model)).or_insert_with(|| {
            let (shapes, letters) = shapes(sign, family, model);
            let icon = |kind: &str, inner: String| {
                let name = format!("pad-{kind}-{sign:?}-{family:?}-{model:?}");
                let svg = format!(r#"<svg viewBox="0 0 32 32">{inner}</svg>"#);
                Icon::new(Box::leak(name.into_boxed_str()), Box::leak(svg.into_boxed_str()))
            };
            // The first shape is the body of the button.
            let body = &shapes[..shapes.find("/>").map_or(0, |i| i + 2)];
            let edge = r##"fill="#241630" stroke="#241630" stroke-width="2.4" stroke-linejoin="round""##;
            let under = body.replace(r#"fill="@""#, edge).replace(r##"fill="#9a8aa6""##, edge);
            Art {
                under: icon("under", under),
                plain: icon("plain", shapes.replace('@', PAPER)),
                lit: icon("lit", shapes.replace('@', LIT)),
                letters,
            }
        })
    })
}

/// The letters' face: the body's, which has the right weight.
fn face(size: f32) -> TextStyle {
    TextStyle::new(Face::Body, size, 800.0).line_height(1.0)
}

/// How a button is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Way {
    /// It is pressed.
    pub lit: bool,
    /// Its own edge in ink, for where it stands on a picture.
    pub edge: bool,
}

/// A button's sign, to fill `r`.
pub fn paint(p: &mut Painter, sign: Sign, (family, model): (Family, Model), r: Rect, way: Way) {
    let art = art(sign, family, model);
    if way.edge {
        p.icon(art.under, r.translate(vec2(0.0, 1.0)), INK);
    }
    p.icon(if way.lit { art.lit } else { art.plain }, r, INK);
    if let Some(Letters { words, at, size }) = art.letters {
        let k = r.w / 32.0;
        let style = face(size * k);
        let wide = p.number_width(words, style);
        let middle = vec2(r.x + at[0] * k, r.y + at[1] * k);
        p.number(words, style, vec2(middle.x - wide / 2.0, middle.y - style.size / 2.0), INK);
    }
}
