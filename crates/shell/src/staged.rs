//! What a page and the game show together, and both have to know: the row of the results in three
//! dimensions (`src/screens/results/rules.ts`, `spots.ts` and `row-stage.ts`), and how long the films
//! of the Locker last. The numbers are the web game's: `tools/export/staged.ts`.

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::LazyLock;

use aim_ui::prelude::*;
use ig_items::Loadout;
use serde::Deserialize;

/// More never stand there.
pub const MOST_IN_ROW: usize = 8;

#[derive(Deserialize)]
struct Staged {
    films: HashMap<String, f32>,
    row: Rules,
}

#[derive(Deserialize)]
pub struct Rules {
    /// How high the camera is over the floor, and how far it looks up, in radians.
    pub eye: f32,
    pub look_up: f32,
    /// Half of what is seen one metre away, up and down; and how much to the sides at the least.
    half: [f32; 2],
    /// From the camera to the middle of a block, and how much nearer ours is.
    pub dist: f32,
    mine_nearer: f32,
    between_teams: f32,
    /// For so many: how wide a block is, and from one to the next.
    widths: Vec<[f32; 2]>,
    /// How high the colour of our team is below ours.
    pub foot: f32,
    /// Metres a second.
    pub rise: f32,
    pub lamps: Lamps,
    tones: HashMap<String, String>,
    pub ink: String,
    /// Seconds from one of those who lost to the next.
    pub clap_step: f32,
    /// The head of a standing robot, and what its hands reach beyond their wrists.
    pub rest_head: f32,
    pub hand: f32,
    best: HashMap<String, f32>,
    tops: HashMap<String, [f32; 4]>,
    spots: HashMap<String, Spot>,
}

/// As light: linear, and as strong as it is.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Lamps {
    pub sky: [f32; 3],
    pub ground: [f32; 3],
    /// The least of a map's own soft light.
    pub around: f32,
    pub key: [f32; 3],
    pub key_to: [f32; 3],
    pub rim: [f32; 3],
    pub rim_way: [f32; 3],
}

/// Where the row stands on a map.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Spot {
    /// The floor under the camera, and where that looks.
    pub at: [f32; 3],
    pub yaw: f32,
    /// Of the whole picture.
    pub exposure: f32,
    /// The main light, from the middle of the row: right, up, towards us.
    pub key: [f32; 3],
}

static ALL: LazyLock<Staged> =
    LazyLock::new(|| serde_json::from_str(include_str!("staged.json")).expect("staged.json is made by our tools"));

/// How long the film of an item goes on, if it has one.
pub fn film_lasts(id: &str) -> Option<f32> {
    let films = &ALL.films;
    films.get(id).or_else(|| films.get(id.split('.').next()?)).copied()
}

pub fn row_rules() -> &'static Rules {
    &ALL.row
}

impl Rules {
    /// None: there is no room for a row on it.
    pub fn spot(&self, map: &str) -> Option<&Spot> {
        self.spots.get(map)
    }

    /// Seconds into a taunt when it looks most like itself.
    pub fn best(&self, taunt: &str) -> f32 {
        self.best.get(taunt).copied().unwrap_or(1.0)
    }

    /// How high a hat is over the feet of a robot of this body that stands.
    pub fn top(&self, hat: &str, body: u8) -> f32 {
        self.tops.get(hat).and_then(|t| t.get(usize::from(body))).copied().unwrap_or(0.0)
    }

    /// `plain`, `red` or `blue`.
    pub fn tone(&self, name: &str) -> Color {
        self.tones.get(name).and_then(|hex| Color::parse(hex)).unwrap_or(Color::WHITE)
    }

    /// Half of what is seen one metre away, up and down. A narrow window still shows the whole row.
    pub fn lens(&self, aspect: f32) -> f32 {
        self.half[0].max(self.half[1] / aspect.max(0.2))
    }

    /// For each of a row, from the left: where its block is (to the right of the middle, and away from
    /// the camera) and how wide. Says which is ours and whose side each is on.
    pub fn places(&self, row: &[(bool, Option<usize>)]) -> Vec<[f32; 3]> {
        let Some([wide, pitch]) = self.widths.get(row.len().clamp(1, self.widths.len()) - 1).copied() else {
            return Vec::new();
        };
        let second = row.iter().position(|p| p.1 != row[0].1).unwrap_or(row.len());
        let gap = if second < row.len() { self.between_teams } else { 0.0 };
        let span = (row.len().max(1) - 1) as f32 * pitch + gap;
        let place = |(i, p): (usize, &(bool, Option<usize>))| {
            let x = -span / 2.0 + i as f32 * pitch + if i >= second { gap } else { 0.0 };
            [x, self.dist - if p.0 { self.mine_nearer } else { 0.0 }, wide]
        };
        row.iter().enumerate().map(place).collect()
    }

    /// Where something `at` the row is in the window, 0 to 1 from the upper left: right of the middle,
    /// over the floor, away from the camera.
    pub fn project(&self, [x, y, d]: [f32; 3], aspect: f32) -> Vec2 {
        let f = 0.5 / self.lens(aspect);
        let (sin, cos) = self.look_up.sin_cos();
        let z = d * cos + (y - self.eye) * sin;
        let v = (y - self.eye) * cos - d * sin;
        vec2(0.5 + f * x / z / aspect, 0.5 - f * v / z)
    }

    /// How high a block of height `h` is, `t` seconds after all began to come up.
    pub fn risen(&self, h: f32, t: f32) -> f32 {
        let at = t.max(0.0) * self.rise;
        if at < h {
            return at;
        }
        // It stops with a small give.
        let since = t - h / self.rise;
        if since > 0.5 { h } else { h + 0.03 * (-10.0 * since).exp() * (since * 30.0).sin() }
    }
}

/// How far somebody's own opening is, which the game has to make ready first: said back to the page.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum FilmSaid {
    /// The page goes on as it is.
    #[default]
    Waits,
    /// It has the window to itself, since so many seconds.
    On(f32),
    /// Or there is none.
    Over,
}

/// Somebody in the row.
#[derive(Clone, Debug, PartialEq)]
pub struct OnBlock {
    pub name: String,
    pub looks: Loadout,
    /// Their robot's own colour. Without one there is only the block: they have gone.
    pub robot: Option<Color>,
    /// As [`Rules::places`] says, and how high the block is.
    pub place: [f32; 3],
    pub high: f32,
    pub block: Color,
    /// Under ours, in a team match.
    pub foot: Option<Color>,
    /// A taunt, and how many seconds after their block stands it begins.
    pub does: (String, f32),
    /// Paper flies for them, and this colour is among it.
    pub won: Option<Color>,
}

/// Everyone on a block, on the map that was played. Made once by the page of the results.
#[derive(Debug, PartialEq)]
pub struct Lineup {
    pub map: String,
    pub row: Vec<OnBlock>,
    pub said: Cell<RowSaid>,
}

/// What the game says back, for the page's next picture.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RowSaid {
    /// Everyone is dressed: it can begin. Before, nobody sees the row.
    pub ready: bool,
    /// How high anything of each is over their feet, hat and hands: their name keeps clear of it.
    pub tall: [f32; MOST_IN_ROW],
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    struct Seen {
        rows: Vec<SeenRow>,
        seen: Vec<Lens>,
    }
    #[derive(Deserialize)]
    struct SeenRow {
        teams: bool,
        spots: Vec<SeenSpot>,
    }
    #[derive(Deserialize)]
    struct SeenSpot {
        me: bool,
        side: Option<usize>,
        x: f32,
        d: f32,
        w: f32,
    }
    #[derive(Deserialize)]
    struct Lens {
        aspect: f32,
        fov: f32,
        points: Vec<[f32; 5]>,
    }

    #[test]
    fn they_stand_where_they_do_in_the_web_game() {
        let seen: Seen = serde_json::from_str(include_str!("../tests/staged.json")).unwrap();
        let rules = row_rules();
        for row in &seen.rows {
            let who: Vec<_> = row.spots.iter().map(|s| (s.me, s.side.filter(|_| row.teams))).collect();
            for (s, [x, d, w]) in row.spots.iter().zip(rules.places(&who)) {
                assert!((x - s.x).abs() + (d - s.d).abs() + (w - s.w).abs() < 1e-3, "{who:?}: {x} {d} {w}");
            }
        }
        for l in &seen.seen {
            assert!((2.0 * rules.lens(l.aspect).atan().to_degrees() - l.fov).abs() < 1e-2);
            for [x, y, d, px, py] in &l.points {
                let at = rules.project([*x, *y, *d], l.aspect);
                assert!((at.x - px).abs() + (at.y - py).abs() < 1e-3, "{at:?}");
            }
        }
        assert!(film_lasts("parting.red").is_some() && film_lasts("hat.crown").is_none());
    }
}
