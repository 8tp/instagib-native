//! The colours of everything that lies over a match, panels, words and the mark on what is yours:
//! `src/screens/match/theme.ts` of the web game. Whatever a player picks, words stay readable: [`vars`] moves
//! a colour just far enough (4.5:1), over a white map and over a black one.

use std::sync::LazyLock;

use ig_pads::code;
use serde::{Deserialize, Serialize};

use super::Settings;

/// Red, green and blue, 0 to 255.
pub type Rgb = [f64; 3];

/// Of `#rrggbb`. What is none is black.
pub fn rgb(hex: &str) -> Rgb {
    let n = hex.strip_prefix('#').and_then(|h| u32::from_str_radix(h, 16).ok()).unwrap_or(0);
    [16, 8, 0].map(|by| f64::from(n >> by & 255))
}

pub fn hex(c: Rgb) -> String {
    let [r, g, b] = c.map(|v| (v + 0.5).floor().clamp(0.0, 255.0) as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

pub fn is_hex(v: &str) -> bool {
    v.len() == 7 && v.starts_with('#') && v[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Theme {
    pub bg: String,
    pub text: String,
    /// What is yours. None: your robot's colour.
    pub mark: Option<String>,
    /// Of the panels, 0 to 100.
    pub opacity: u8,
}

/// One that is ready to take, or a player's own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Own {
    pub id: String,
    pub name: String,
    #[serde(flatten)]
    pub theme: Theme,
}

#[derive(Debug, Deserialize)]
pub struct Ready {
    pub sets: Vec<Own>,
    /// How many own ones there can be, and how long a name, in UTF-16.
    pub own: usize,
    pub name: usize,
}

pub static READY: LazyLock<Ready> = LazyLock::new(|| super::content("themes"));

/// The one that is chosen.
pub fn chosen(s: &Settings) -> &Own {
    let is = |t: &&Own| t.id == s.hud.theme;
    s.hud.own.iter().find(is).or_else(|| READY.sets.iter().find(is)).unwrap_or(&READY.sets[0])
}

// --- what comes out of it

fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

const BLACK: Rgb = [0.0; 3];
const WHITE: Rgb = [255.0; 3];

fn luminance(c: Rgb) -> f64 {
    let f = |v: f64| {
        let v = v / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
}

fn ratio(a: f64, b: f64) -> f64 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// How far apart words and what is behind them have to be.
const READS: f64 = 4.5;

/// `color`, moved toward white or black until it reads on all of `backs`, by the shorter way. None: neither
/// gets there, the backs lie too far apart. `lit`: only toward white.
fn readable(color: &str, backs: &[String], lit: bool) -> Option<String> {
    let c = rgb(color);
    let b: Vec<f64> = backs.iter().map(|x| luminance(rgb(x))).collect();
    let reads = |x: Rgb, up: bool| {
        // As it will be drawn, rounded.
        let l = luminance(rgb(&hex(x)));
        b.iter().all(|y| (if up { l > *y } else { l < *y }) && ratio(l, *y) >= READS)
    };
    let ways: &[bool] = match () {
        () if lit => &[true],
        () if luminance(c) >= b.iter().fold(f64::MIN, |a, b| a.max(*b)) => &[true, false],
        () => &[false, true],
    };
    (0..=50).find_map(|i| {
        ways.iter().find_map(|up| {
            let x = mix(c, if *up { WHITE } else { BLACK }, f64::from(i) / 50.0);
            reads(x, *up).then(|| hex(x))
        })
    })
}

/// Everything a match is drawn with: `hudVars`, whose names these are.
#[derive(Clone, Debug, PartialEq)]
pub struct Vars {
    /// The panel, and how much of it there is, 0 to 1.
    pub panel: String,
    pub opacity: f64,
    pub text: String,
    pub dim: String,
    pub mark: String,
    pub gold: String,
    pub good: String,
    pub bad: String,
    pub red: String,
    pub blue: String,
    /// A player's own name colour is made for dark: on a light panel it is darkened by this much.
    pub tint: f64,
    /// There is too little panel to read on: words get a hard edge in the panel's colour.
    pub edged: bool,
    /// Your own score on the game itself, where there is no panel.
    pub on_mark: String,
}

/// `robot`: our robot's colour.
pub fn vars(t: &Theme, robot: &str) -> Vars {
    let share = f64::from(t.opacity) / 100.0;
    // What words on the panel can have behind them: the panel over a white wall and over a black one.
    let own = [WHITE, BLACK].map(|wall| hex(mix(wall, rgb(&t.bg), share)));
    let edged = readable(&t.text, &own, false).is_none();
    let panel = [t.bg.clone()];
    let backs: &[String] = if edged { &panel } else { &own };
    let on = |color: &str| readable(color, backs, false).unwrap_or_else(|| color.to_owned());
    let text = on(&t.text);
    let light = luminance(rgb(&text)) < luminance(rgb(&t.bg));
    let [gold, good, bad] = if light { ["#8a5a00", "#1c62b5", "#c22a18"] } else { ["#ffd95c", "#8cc3f5", "#ff8f7d"] };
    let lit = || readable(robot, &["#0c0c0e".to_owned()], true);
    const ON: &str = "#f5f1e8";
    Vars {
        panel: t.bg.clone(),
        opacity: share,
        dim: on(&hex(mix(rgb(&text), rgb(&t.bg), if edged { 0.07 } else { 0.34 }))),
        text,
        mark: on(t.mark.as_deref().unwrap_or(robot)),
        gold: on(gold),
        good: on(good),
        bad: on(bad),
        red: on(bad),
        blue: on(good),
        tint: if light { 0.55 } else { 0.0 },
        edged,
        on_mark: if t.mark.is_none() { lit().unwrap_or_else(|| ON.into()) } else { ON.into() },
    }
}

// --- from outside

/// Plain text on one line: no control, direction or invisible characters, no blanks at the ends or in a row.
pub fn clean_name(name: &str) -> String {
    let odd = |c: char| {
        c.is_control()
            || matches!(c, '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{e000}'..='\u{f8ff}' | '\u{fff0}'..='\u{fffb}' | '\u{e0000}'..)
    };
    let plain: String = name.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !odd(*c)).collect();
    let (mut out, mut long) = (String::new(), 0);
    for c in plain.trim().chars() {
        long += c.len_utf16();
        if long > READY.name {
            break;
        }
        out.push(c);
    }
    out.trim().to_owned()
}

impl Theme {
    pub fn clean(mut self) -> Option<Theme> {
        let fine = is_hex(&self.bg) && is_hex(&self.text) && self.mark.as_deref().is_none_or(is_hex);
        for color in [&mut self.bg, &mut self.text].into_iter().chain(&mut self.mark) {
            color.make_ascii_lowercase();
        }
        (fine && self.opacity <= 100).then_some(self)
    }
}

/// Own themes as they were saved or came in with somebody's whole settings: broken ones are left out.
pub fn clean_own(all: Vec<Own>) -> Vec<Own> {
    let mut out: Vec<Own> = Vec::new();
    for Own { id, name, theme } in all.into_iter().take(READY.own) {
        let number = id.strip_prefix("own-").unwrap_or("");
        let fine = (1..=12).contains(&number.len())
            && number.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
            && out.iter().all(|o| o.id != id);
        if let (true, Some(theme)) = (fine, theme.clean()) {
            let name = Some(clean_name(&name)).filter(|n| !n.is_empty()).unwrap_or_else(|| "Mine".into());
            out.push(Own { id, name, theme });
        }
    }
    out
}

/// One more of our own, and that one chosen. False: there are as many as there can be.
pub fn add(s: &mut Settings, name: &str, theme: Theme) -> bool {
    let own = &mut s.hud.own;
    if own.len() >= READY.own {
        return false;
    }
    let free = (1..).map(|n| format!("own-{n}")).find(|id| own.iter().all(|o| o.id != *id)).unwrap_or_default();
    let name = Some(clean_name(name)).filter(|n| !n.is_empty()).unwrap_or_else(|| {
        let names = (1..).map(|n| if n == 1 { "Mine".to_owned() } else { format!("Mine {n}") });
        names.into_iter().find(|n| own.iter().all(|o| o.name != *n)).unwrap_or_default()
    });
    own.push(Own { id: free.clone(), name, theme });
    s.hud.theme = free;
    true
}

// --- the code to share

/// Always as many: background, text and mark, three each, then the opacity with the top bit for "my robot's
/// colour", then 16 UTF-16 units of name with zeros after it.
const BYTES: usize = 42;

pub fn write_code(name: &str, t: &Theme) -> String {
    let mut b = [0u8; BYTES];
    let colors = [&t.bg, &t.text].map(|c| rgb(c)).into_iter().chain([rgb(t.mark.as_deref().unwrap_or("#000000"))]);
    for (at, v) in colors.flatten().enumerate() {
        b[at] = v as u8;
    }
    b[9] = t.opacity | if t.mark.is_none() { 128 } else { 0 };
    for (i, unit) in clean_name(name).encode_utf16().enumerate() {
        b[10 + 2 * i..12 + 2 * i].copy_from_slice(&unit.to_be_bytes());
    }
    format!("IGT-{}", code::write(&b))
}

/// None unless it is exactly what [`write_code`] writes.
pub fn read_code(text: &str) -> Option<(String, Theme)> {
    let text = text.trim();
    let b = text.strip_prefix("IGT-").and_then(code::read).filter(|b| b.len() == BYTES)?;
    let units: Vec<u16> = b[10..].chunks(2).map(|two| u16::from_be_bytes([two[0], two[1]])).collect();
    let name = String::from_utf16(&units).ok()?.trim_end_matches('\0').to_owned();
    let color = |i: usize| hex([b[i], b[i + 1], b[i + 2]].map(f64::from));
    let mark = (b[9] & 128 == 0).then(|| color(6));
    let t = Theme { bg: color(0), text: color(3), mark, opacity: b[9] & 127 };
    (t.opacity <= 100 && write_code(&name, &t) == text).then_some((name, t))
}
