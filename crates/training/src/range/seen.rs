//! What stands and moves in the range, for whoever draws it. Everything here is where it is after the last
//! tick, as the web game draws it too.

use std::sync::OnceLock;

use ig_shell::kit::key_name;
use ig_sim::maths::{atan2, hypot, hypot3, sin};
use ig_sim::{Aabb, Vec3};

use super::{COUNTS, Range, Way};
use crate::first::FirstMinute;
use crate::keys::Keys;
use crate::session::{Phase, Who};
use crate::tables::{CellInfo, Drill, Painted, Shape, Sign, SignId, Step, tables};

/// A robot. It is the same one in the next tick if `run` and `who` are the same; one that is missing then
/// has gone, without a sound unless it was shot.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub run: u32,
    pub who: Who,
    /// What it wears: the slot and the item's id, as the match's bots have it.
    pub looks: &'static [(&'static str, &'static str)],
    /// Which of the bots it is. Its own colour goes by that.
    pub name: &'static str,
    pub feet: Vec3,
    /// 0 looks along +z, as the match's bots do. The gun and the head follow `pitch`.
    pub yaw: f64,
    pub pitch: f64,
}

/// A pointer: a cone with four sides, its tip down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arrow {
    /// Its middle.
    pub at: Vec3,
    pub turn: f64,
    pub radius: f64,
    pub height: f64,
    pub color: &'static str,
}

/// On the floor: boost off here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    pub at: Vec3,
    /// From its middle to where it begins and ends.
    pub inner: f64,
    pub outer: f64,
    pub color: &'static str,
}

/// Our best run over the course, as a white figure that casts nothing and hides nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spirit {
    pub feet: Vec3,
    /// 0 looks along +z. None: as before.
    pub yaw: Option<f64>,
    pub alpha: f64,
}

/// Its head, its chest and its legs: width, height and depth of each box, and how high its middle is.
pub const SPIRIT: [([f64; 3], f64); 3] =
    [([0.36, 0.34, 0.34], 1.62), ([0.62, 0.62, 0.36], 1.08), ([0.44, 0.74, 0.28], 0.38)];

/// The board of the first minute, with the player's own keys.
#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    /// Its middle.
    pub at: Vec3,
    /// At 0 it faces south, +z.
    pub yaw: f64,
    /// In metres.
    pub wide: f64,
    pub high: f64,
    pub painted: Painted,
}

impl Range {
    pub fn robots(&self) -> impl Iterator<Item = Seen> + '_ {
        self.actors().map(|a| Seen {
            run: self.runs,
            who: a.who,
            looks: ig_bots::looks::looks_of(a.name),
            name: a.name,
            feet: a.pos,
            yaw: a.yaw,
            pitch: a.pitch,
        })
    }

    /// The gates, which always stand there, and the signs of free practice while that is on. What is painted
    /// on each is one and the same as long as it looks the same.
    pub fn signs(&self) -> impl Iterator<Item = (&'static Sign, &'static Painted)> + '_ {
        let all = &tables().signs;
        let free = self.signs_up().then_some(&all.signs).into_iter().flatten();
        all.gates.iter().chain(free).filter_map(|s| Some((s, self.painted(s.id)?)))
    }

    fn signs_up(&self) -> bool {
        self.drill().is_none() && self.first.is_none()
    }

    /// Those that start something when they are shot.
    pub(super) fn signs_to_hit(&self) -> impl Iterator<Item = &'static Sign> + '_ {
        self.signs().map(|s| s.0).filter(|_| self.signs_up())
    }

    fn painted(&self, id: SignId) -> Option<&'static Painted> {
        let all = &tables().signs;
        match id {
            SignId::Robots => COUNTS.iter().position(|n| *n == self.free.robots).map(|i| &numbers()[i]),
            SignId::Moves => all.moves.get(&self.free.moves),
            SignId::Shoot => Some(&all.shoot[usize::from(self.free.shoot)]),
            SignId::Gun => Some(&all.gun[usize::from(self.free.fast)]),
            _ => all.painted.get(&id),
        }
    }

    pub fn arrow(&self) -> Option<Arrow> {
        let colors = &tables().colors;
        if let Some(first) = self.first.as_ref().filter(|f| f.step != Step::Go) {
            let [x, y, z] = first.goal();
            let at = [x, y + sin(self.time * 4.0) * 0.15, z];
            return Some(Arrow { at, turn: self.time * 2.0, radius: 0.4, height: 0.8, color: &colors.warmup });
        }
        (self.run.id == Some(Drill::Course)).then(|| {
            let course = &tables().course;
            let Aabb { min, max } = course.gates.get(self.run.gate).map_or(course.finish, |g| g.zone);
            let y = min[1] + 3.6 + sin(self.time * 3.0) * 0.2;
            let at = [(min[0] + max[0]) / 2.0, y, (min[2] + max[2]) / 2.0];
            Arrow { at, turn: self.time * 1.6, radius: 0.7, height: 1.4, color: &colors.course }
        })
    }

    pub fn ring(&self) -> Option<Ring> {
        self.first.as_ref().filter(|f| f.step == Step::Boost)?;
        let wide = 1.0 + sin(self.time * 6.0) * 0.12;
        let t = tables();
        Some(Ring { at: t.first.ring, inner: 0.42 * wide, outer: 0.72 * wide, color: &t.colors.warmup })
    }

    /// `me`: our own feet. It fades when it runs right beside us.
    pub fn spirit(&self, me: Vec3) -> Option<Spirit> {
        let ghost = self.store.ghost.as_ref().filter(|_| self.run.id == Some(Drill::Course))?;
        let t = if self.run.phase == Phase::Live { self.run.t } else { 0.0 };
        let f = t / ghost.step;
        let i = f.floor() as usize;
        let (a, b) = (ghost.xyz.get(i * 3..i * 3 + 3)?, ghost.xyz.get(i * 3 + 3..i * 3 + 6)?);
        let feet = [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * (f - i as f64));
        let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
        let near = ((hypot3(feet[0] - me[0], feet[1] - me[1], feet[2] - me[2]) - 1.5) / 3.0).clamp(0.0, 1.0);
        let yaw = (hypot(dx, dz) > 0.05).then(|| atan2(dx, dz));
        (near > 0.02).then_some(Spirit { feet, yaw, alpha: 0.45 * near })
    }

    /// It is another one only when [`Range::board_turn`] is, and need not be painted before.
    pub fn board(&self) -> Option<Told> {
        self.first.as_ref().map(|first| told(first, self.keys()))
    }

    /// Which board it is, and which keys are on it.
    pub fn board_turn(&self) -> Option<(Step, usize, Keys)> {
        self.first.as_ref().map(|f| (f.step, f.up(), *self.keys()))
    }

    /// The last board can be shot, and leads into a match.
    pub(super) fn play_board(&self) -> Option<Aabb> {
        self.first.as_ref().filter(|f| f.step == Step::Go)?;
        let board = tables().first.boards[&Step::Go].first()?;
        let r = board.size / 2.0;
        let [x, y, z] = board.at;
        Some(Aabb { min: [x - 0.15, y - r, z - r], max: [x + 0.15, y + r, z + r] })
    }

    /// Where somebody stands who comes in for this, before there is a range.
    pub fn start_of(way: Way) -> (Vec3, f64) {
        let t = tables();
        let mark = if way == Way::First { t.first.start } else { t.hub };
        (mark.at, mark.yaw)
    }
}

/// The sign for how many robots there are, with each number it can have.
fn numbers() -> &'static [Painted; COUNTS.len()] {
    static ALL: OnceLock<[Painted; COUNTS.len()]> = OnceLock::new();
    ALL.get_or_init(|| {
        COUNTS.map(|n| {
            let mut sign = tables().signs.robots.clone();
            for shape in &mut sign.shapes {
                if let Shape::Words { words, .. } = shape {
                    *words = n.to_string();
                }
            }
            sign
        })
    })
}

const CELL: f64 = 192.0;
const INK: &str = "#15171a";
const PAPER: &str = "#f4f4f0";
/// A cap for a key, and a mouse around its own middle with its left button, its right one, its wheel and
/// what says that it is to be moved.
const CAP: &str = "M26 34H166A12 12 0 0 1 178 46V146A12 12 0 0 1 166 158H26A12 12 0 0 1 14 146V46A12 12 0 0 1 26 34z";
const MOUSE: &str = "M-2 0H2A44 44 0 0 1 46 44V104A44 44 0 0 1 2 148H-2A44 44 0 0 1 -46 104V44A44 44 0 0 1 -2 0z";
const LEFT: &str = "M-6 6H-24.18A44 44 0 0 0 -42 25.67V68H-6z";
const RIGHT: &str = "M6 6H24.18A44 44 0 0 1 42 25.67V68H6z";
const WHEEL: &str = "M-10 16H10V58H-10z";
const MOVE: &str = "M-56 58V100L-82 79zM56 58V100L82 79z";

fn told(first: &FirstMinute, keys: &Keys) -> Told {
    let t = &tables().first;
    let boards = &t.boards[&first.step];
    let board = boards[if first.step == Step::Shoot { first.up() } else { 0 }];
    let cells = &t.cells[&first.step];
    let mut shapes = Vec::new();
    for (i, cell) in cells.iter().enumerate() {
        let x = CELL * i as f64;
        let path =
            |path: &str, at, scale, color: &str| Shape::Path { path: path.into(), at, scale, color: color.into() };
        let name = match cell {
            CellInfo::Path(p) => {
                shapes.push(path(p, [x + 30.0, 30.0], (CELL - 60.0) / 24.0, INK));
                continue;
            }
            CellInfo::Key(name) => name.as_str(),
        };
        let bind = keys.of(name);
        let at = [x + CELL / 2.0, 22.0];
        use aim_ui::input::MouseButton::{Left, Middle, Right};
        use aim_ui::widgets::Bind::Mouse;
        let mouse = match bind {
            _ if name == "Mouse" => MOVE,
            Some(Mouse(Left)) => LEFT,
            Some(Mouse(Right)) => RIGHT,
            Some(Mouse(Middle)) => WHEEL,
            _ => {
                shapes.push(path(CAP, [x, 0.0], 1.0, INK));
                let words = bind.map_or("None".into(), key_name);
                let (size, weight) = (88.0, 700);
                let at = [x + CELL / 2.0, CELL / 2.0 + size * 0.06];
                shapes.push(Shape::Words { words, at, size, color: PAPER.into(), weight, most: CELL - 52.0 });
                continue;
            }
        };
        shapes.push(path(MOUSE, at, 1.0, INK));
        if mouse != WHEEL {
            shapes.push(path(WHEEL, at, 1.0, "#3a3d42"));
        }
        shapes.push(path(mouse, at, 1.0, if mouse == MOVE { INK } else { PAPER }));
    }
    let [dx, dz] = [board.from[0] - board.at[0], board.from[2] - board.at[2]];
    let wide = cells.len() as f64;
    Told {
        at: board.at,
        yaw: atan2(dx, dz),
        wide: board.size * wide,
        high: board.size,
        painted: Painted { size: [CELL * wide, CELL], color: tables().colors.warmup.clone(), shapes },
    }
}
