//! Maps in flat colours: `src/game/world/flat-sets.ts` of the web game.
//!
//! Four colours, by what a surface is to somebody moving: floor is what one stands on, ceiling is over one,
//! and the sky, details are the edge of everything one can climb, and marks on the ground. They are colours
//! of the screen: with "Light and shade" at none a surface has exactly this colour.

use std::collections::HashMap;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use super::Settings;
use super::theme::{Rgb, hex, rgb};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Flat {
    pub walls: String,
    pub floor: String,
    pub ceiling: String,
    pub details: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Walls,
    Floor,
    Ceiling,
    Details,
}

impl Part {
    pub const ALL: [(Part, &str); 4] =
        [(Part::Walls, "Walls"), (Part::Floor, "Floor"), (Part::Ceiling, "Ceiling"), (Part::Details, "Edges")];

    fn key(self) -> &'static str {
        match self {
            Part::Walls => "walls",
            Part::Floor => "floor",
            Part::Ceiling => "ceiling",
            Part::Details => "details",
        }
    }
}

impl Flat {
    pub fn of(&self, part: Part) -> &str {
        match part {
            Part::Walls => &self.walls,
            Part::Floor => &self.floor,
            Part::Ceiling => &self.ceiling,
            Part::Details => &self.details,
        }
    }

    pub fn set(&mut self, part: Part, color: String) {
        *match part {
            Part::Walls => &mut self.walls,
            Part::Floor => &mut self.floor,
            Part::Ceiling => &mut self.ceiling,
            Part::Details => &mut self.details,
        } = color;
    }
}

/// One that is ready to take.
#[derive(Debug, Deserialize)]
pub struct Set {
    pub id: String,
    pub name: String,
    #[serde(flatten)]
    pub colors: Flat,
}

#[derive(Debug, Deserialize)]
pub struct Sets {
    pub sets: Vec<Set>,
    pub light: f64,
    /// The most between a colour's strongest and weakest of red, green and blue.
    pub strong: f64,
    /// Darkest and lightest of each part.
    range: HashMap<String, [f64; 2]>,
}

impl Sets {
    pub fn range(&self, part: Part) -> [f64; 2] {
        self.range.get(part.key()).copied().unwrap_or([0.0, 255.0])
    }
}

pub static FLAT: LazyLock<Sets> = LazyLock::new(|| super::content("flat"));

pub fn light_of([r, g, b]: Rgb) -> f64 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn tint(c: Rgb) -> Rgb {
    c.map(|v| v - light_of(c))
}

/// Of 255. Every set stays inside of both.
const OPPOSITE: f64 = 19.0;
const APART: f64 = 57.0;

/// Our own colours, kept as fair as the sets. Three things would show a robot from further away than any
/// painted map does, and are taken back as far as needed, never the hue: a colour opposite to the one robots
/// are drawn with (green against pink), walls and floor alike, and all black or white.
pub fn fair(own: &Flat, s: &Settings) -> Flat {
    let o = &s.others;
    let robots = [o.outline.then_some(&o.outline_color), o.bright.then_some(&o.color)];
    let sets = &*FLAT;
    let tone = |color: &str, light: f64| {
        let mut c = tint(rgb(color));
        for robot in robots.iter().flatten() {
            let d = tint(rgb(robot));
            let far = d.iter().map(|v| v * v).sum::<f64>().sqrt();
            let along = if far > 40.0 { c.iter().zip(&d).map(|(a, b)| a * b).sum::<f64>() / far } else { 0.0 };
            if along < -OPPOSITE {
                c = c.map(|v| v * OPPOSITE / -along);
            }
        }
        let most = c.iter().fold(f64::MIN, |a, b| a.max(*b));
        let least = c.iter().fold(f64::MAX, |a, b| a.min(*b));
        let strong = if light > 150.0 { sets.strong - 14.0 } else { sets.strong };
        let k = (strong / (most - least).max(1.0))
            .min((255.0 - light) / most.max(1.0))
            .min(light / (-least).max(1.0))
            .min(1.0);
        hex(c.map(|v| light + v * k))
    };
    let between = |part: Part| {
        let [least, most] = sets.range(part);
        light_of(rgb(own.of(part))).clamp(least, most)
    };
    let (walls, mut floor) = (between(Part::Walls), between(Part::Floor));
    if (floor - walls).abs() < APART {
        let [least, most] = sets.range(Part::Floor);
        floor = if walls + APART <= most { (walls + APART).max(least) } else { walls - APART };
    }
    Flat {
        walls: tone(&own.walls, walls),
        floor: tone(&own.floor, floor),
        ceiling: tone(&own.ceiling, between(Part::Ceiling)),
        details: own.details.clone(),
    }
}

/// The four colours that are chosen, painted or not.
pub fn colors(s: &Settings) -> Flat {
    if let ("own", Some(own)) = (s.walls.colors.as_str(), &s.walls.own) {
        return fair(own, s);
    }
    FLAT.sets.iter().find(|f| f.id == s.walls.colors).unwrap_or(&FLAT.sets[0]).colors.clone()
}

/// The sides of what one can climb: the walls' colour, a little lighter or darker as the edge on top is.
/// `flat-mix.ts`.
pub fn sides(c: &Flat) -> String {
    const LEAN: f64 = 0.24;
    let grey = light_of(rgb(&c.details));
    hex(rgb(&c.walls).map(|v| v + (grey - v) * LEAN))
}
