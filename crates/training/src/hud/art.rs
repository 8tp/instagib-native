//! Small drawings of the range: the symbol of each drill, the medals, strikes, a robot with the marks of
//! shots around it.

use std::sync::OnceLock;

use aim_ui::prelude::*;
use ig_shell::kit;

use crate::tables::{Drill, tables};

/// Cream on a medal's own colours, and the ink on the others.
const MEDAL: [(&str, &str); 4] =
    [("#c07a43", "#14151a"), ("#c3cad0", "#14151a"), ("#ffc71f", "#14151a"), ("#f3573a", "#fff6e6")];
const STAR: &str = "M10 3.6l1.9 4 4.4.6-3.2 3 .8 4.3L10 13.4l-3.9 2.1.8-4.3-3.2-3 4.4-.6z";
/// What says that a medal or a life is not there.
const FAINT: f32 = 0.32;

pub const COIN: Icon = Icon::new(
    "training-coin",
    r##"<svg viewBox="0 0 286 300"><g transform="rotate(-12 143 150)"><path d="M11 150a131 139 0 1 0 262 0a131 139 0 1 0 -262 0z" fill="#cf8f0c" stroke="#241630" stroke-width="13"/><path d="M16 150a121 138.5 0 1 0 242 0a121 138.5 0 1 0 -242 0z" fill="#f5b91f"/><path d="M38 152a93 106 0 1 0 186 0a93 106 0 1 0 -186 0z" fill="#e09800"/></g><path d="M146 58 58 166l49 11-6 74 94-109-52-10Z" fill="#fbf0dc"/></svg>"##,
);
const STRIKE: Icon = Icon::new(
    "training-strike",
    r#"<svg viewBox="0 0 20 20" fill="currentColor"><path d="M3 6.2 6.2 3 10 6.8 13.8 3 17 6.2 13.2 10 17 13.8 13.8 17 10 13.2 6.2 17 3 13.8 6.8 10z"/></svg>"#,
);
/// The way a robot ran or we turned.
pub const WAY: Icon = Icon::new(
    "training-way",
    r#"<svg viewBox="-.5 .14 1.14 .36" fill="currentColor"><path d="M-.5.25H.36V.14L.64.32.36.5V.39H-.5z"/></svg>"#,
);
const EDGE: &str = r##"stroke="#0c0c0e" stroke-opacity=".7" stroke-width=".012""##;

struct Drawn {
    drills: [Icon; 9],
    medals: [[Icon; 2]; 4],
    robot: [Icon; 2],
    misses: [Icon; 2],
}

/// The toolkit tells icons apart by a name that lives as long as the program does.
fn icon(name: String, svg: String) -> Icon {
    Icon::new(name.leak(), svg.leak())
}

fn drawn() -> &'static Drawn {
    static ALL: OnceLock<Drawn> = OnceLock::new();
    ALL.get_or_init(|| {
        let drill = |d: Drill| {
            let info = d.info();
            // The web makes them lighter with a filter, in which the cream of the second colour is white.
            let svg = format!(
                r##"<svg viewBox="0 0 24 24"><path fill="currentColor" fill-rule="evenodd" d="{}"/><path fill="#fff" fill-rule="evenodd" d="{}"/></svg>"##,
                info.symbol, info.second
            );
            icon(format!("drill-{}", d.id()), svg)
        };
        let medal = |i: usize| {
            let on = chevrons(i + 1);
            let (metal, ink) = MEDAL[i];
            let won = format!(r#"<svg viewBox="0 0 20 20"><circle cx="10" cy="10" r="9" fill="{metal}"/><path fill="{ink}" d="{on}"/></svg>"#);
            let not = format!(
                r#"<svg viewBox="0 0 20 20"><circle cx="10" cy="10" r="9" fill="none" stroke="currentColor" stroke-width="1.4"/><path fill="currentColor" d="{on}"/></svg>"#
            );
            [icon(format!("range-medal-off-{i}"), not), icon(format!("range-medal-{i}"), won)]
        };
        let robot = |(name, d): (&str, &str)| {
            let svg = format!(r#"<svg viewBox="-.5 -1.9 1 1.9" fill="currentColor"><path d="{d}"/></svg>"#);
            icon(format!("range-robot-{name}"), svg)
        };
        let miss = |(name, box_, d): (&str, &str, &str)| {
            icon(format!("range-miss-{name}"), format!(r#"<svg viewBox="{box_}" fill="currentColor"><path {EDGE} d="{d}"/></svg>"#))
        };
        let figure = &tables().robot;
        Drawn {
            drills: Drill::ALL.map(drill),
            medals: [0, 1, 2, 3].map(medal),
            robot: [("head", figure.head.as_str()), ("body", &figure.body)].map(robot),
            misses: [
                ("cross", "-.13 -.13 .26 .26", "M-.11-.04h.07v-.07h.08v.07h.07v.08H.04v.07h-.08V.04h-.07z"),
                ("out", "-.13 -.13 .26 .26", "M-.09-.1L.1 0-.09.1z"),
            ]
            .map(miss),
        }
    })
}

/// As many as the medal is worth, or the star.
fn chevrons(of: usize) -> String {
    if of == 4 {
        return STAR.into();
    }
    let one = |i: usize| {
        let y = (of - 1) as f64 * 1.5 - i as f64 * 3.2;
        format!("M5.5 {:.1}L10 {:.1}l4.5 3v1.8L10 {:.1}l-4.5 3z", 11.6 + y, 8.6 + y, 10.4 + y)
    };
    (0..of).map(one).collect()
}

/// `brightness(1.35) saturate(0.95)`, which makes the colours of the signs fit to be read on a panel.
fn lit(c: Color) -> Color {
    let [r, g, b] = [c.r, c.g, c.b].map(|v| (v * 1.35).min(1.0));
    let grey = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let [r, g, b] = [r, g, b].map(|v| grey + (v - grey) * 0.95);
    Color { r, g, b, a: c.a }
}

pub fn color(hex: &str) -> Color {
    Color::parse(hex).unwrap_or(Color::WHITE)
}

/// `words`: the colour of what stands beside it, which the one of the warm-up has too.
#[track_caller]
pub fn symbol(ui: &mut Ui, drill: Drill, size: f32, words: Color) {
    let own = if drill == Drill::Warmup { words } else { color(&drill.info().color) };
    aim_ui::widgets::icon(drawn().drills[drill as usize], size).color(lit(own)).show(ui);
}

/// 1 bronze, 2 silver, 3 gold, 4 the star.
#[track_caller]
pub fn medal(ui: &mut Ui, of: u8, won: bool, size: f32) {
    let Some(two) = drawn().medals.get(usize::from(of).wrapping_sub(1)) else { return };
    let color = if won { Color::WHITE } else { kit::BRIGHT.alpha(FAINT) };
    aim_ui::widgets::icon(two[usize::from(won)], size).color(color).show(ui);
}

/// Three lives, and how many of them are lost.
#[track_caller]
pub fn strikes(ui: &mut Ui, lost: u32, size: f32) {
    row().gap(0.2 * size).show(ui, |ui| {
        for i in 0..crate::session::LIVES {
            let color = if i < lost { kit::BAD } else { kit::BRIGHT.alpha(0.26) };
            aim_ui::widgets::icon(STRIKE, 0.95 * size).key(i).color(color).show(ui);
        }
    });
}

/// Its head and its body, each in a field one metre wide and 1.9 high with the feet at the bottom.
pub fn robot() -> [Icon; 2] {
    drawn().robot
}

/// A shot that went by, and one that went by so far that only its way is shown. Both in a field of 0.26
/// metres.
pub fn misses() -> [Icon; 2] {
    drawn().misses
}
