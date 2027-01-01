//! The row of the results, on the map that was played: a block for everyone, which comes up out of the
//! floor, and their robot on it (`src/screens/results/row-stage.ts`). The page says who stands where
//! ([`Lineup`]), and hears how high the names have to be.

use std::rc::Rc;

use ig_items::Slot;
use ig_render::moments::{Block, MOST_FLAKES, Row, RowLight};
use ig_render::{Bit, Dress, Figure, Paper, Scene, View};
use ig_shell::staged::{Lineup, MOST_IN_ROW, OnBlock, Spot, row_rules};

use crate::bots::Dice;
use crate::fx::{Much, V3};
use crate::people::{skin_of, worn};
use crate::show::linear;

/// The key light is strong: on the picture a block comes out as the colour it says.
const PAINT: f32 = 0.66;
/// A block is a metre deep, a hair of air between it and the next.
const AIR: f32 = 0.012;
/// Top of a head without a hat.
const BARE: f32 = 1.86;
const PAPER: [&str; 2] = ["#ffc71f", "#fbf0dc"];
/// Pieces that each side throws.
const THROWN: usize = 100;
const SIZE: [f32; 2] = [0.11, 0.075];

/// A piece of paper in the air.
struct Sheet {
    at: V3,
    vel: V3,
    turn: [f32; 2],
    spin: [f32; 2],
    left: f32,
    color: V3,
}

struct One {
    /// Which of the robots, if they are still there.
    who: Option<usize>,
    taunt: u8,
    /// It is one with the gun.
    armed: bool,
    /// From the joint of the head to the top of what is on it.
    hat: f32,
    begun: bool,
}

pub struct RowShow {
    lineup: Rc<Lineup>,
    spot: Spot,
    row: Row,
    all: Vec<One>,
    sheets: Vec<Sheet>,
    thrown: bool,
    /// As the page said last, and that it is one picture only.
    since: Option<f32>,
    dice: Dice,
    /// Nothing flies about but what is in the row.
    none: Paper,
}

fn light(c: aim_ui::color::Color) -> V3 {
    linear(&format!("{:06x}", c.to_hex()))
}

impl RowShow {
    /// None: there is no spot for it on this map.
    pub fn new(lineup: &Rc<Lineup>) -> Option<RowShow> {
        let rules = row_rules();
        let spot = *rules.spot(&lineup.map)?;
        let l = &rules.lamps;
        let key_at = [spot.key[0], spot.key[1], l.key_to[2] + spot.key[2]];
        let light = RowLight {
            key_at,
            key_to: l.key_to,
            key: l.key,
            rim_way: l.rim_way,
            rim: l.rim,
            sky: l.sky,
            ground: l.ground,
            around: l.around,
            exposure: spot.exposure,
            ink: linear(&rules.ink),
        };
        let mut row = Row { light, eye: rules.eye, far: rules.dist, ..Row::default() };
        let all = lineup.row.iter().take(MOST_IN_ROW).enumerate().map(|(i, on)| One::new(i, on, &mut row.people));
        let all = all.collect();
        let half = |on: &OnBlock| on.place[2] / 2.0;
        row.ends = [
            lineup.row.first().map_or(0.0, |on| on.place[0] - half(on)),
            lineup.row.last().map_or(0.0, |on| on.place[0] + half(on)),
        ];
        let sheets = Vec::with_capacity(MOST_FLAKES);
        let lineup = lineup.clone();
        let mut new = RowShow {
            lineup,
            spot,
            row,
            all,
            sheets,
            thrown: false,
            since: None,
            dice: Dice::new(7),
            none: Paper::default(),
        };
        new.place(0.0);
        // They have stood there for a while.
        (0..18).for_each(|_| new.pose(1.0 / 60.0, false));
        new.tell(1.0, false);
        Some(new)
    }

    pub fn is(&self, lineup: &Rc<Lineup>) -> bool {
        Rc::ptr_eq(&self.lineup, lineup)
    }

    /// It stands on this map.
    pub fn is_on(&self, map: &str) -> bool {
        self.lineup.map == map
    }

    /// No page has it any more.
    pub fn left(&self) -> bool {
        Rc::strong_count(&self.lineup) == 1
    }

    /// Another page is open: nobody sees it.
    pub fn rest(&mut self) {
        self.row.seen = false;
    }

    /// Everyone is dressed.
    pub fn dressed(&self) {
        let said = &self.lineup.said;
        said.set(ig_shell::staged::RowSaid { ready: true, ..said.get() });
    }

    /// The map under it, in a picture so many times as wide as high.
    pub fn scene(&self, aspect: f32, time: f32) -> Scene<'_> {
        let (rules, [x, y, z]) = (row_rules(), self.spot.at);
        let fov = 2.0 * rules.lens(aspect).atan();
        let view = View { eye: [x, y + rules.eye, z], yaw: self.spot.yaw, pitch: rules.look_up, fov };
        Scene { view, time, people: &[], hands: None, beams: &[], wrecks: &[], paper: &self.none, lamp: None }
    }

    pub fn row(&self) -> &Row {
        &self.row
    }

    /// One frame. `since`: seconds since the blocks began to come up, or none when the page waits.
    /// Calm, and on a slow machine, it is one picture: everyone up, in the middle of what they do.
    pub fn step(&mut self, since: Option<f32>, much: Much, dt: f32) {
        self.row.seen = since.is_some();
        let still = much.calm || !much.fine;
        let t = match since {
            None => return self.pose(dt, false),
            Some(_) if still => f32::INFINITY,
            Some(t) => t,
        };
        let began = self.since.replace(t).is_none();
        if still {
            if began {
                self.place(t);
                for _ in 0..30 {
                    self.pose(1.0 / 60.0, true);
                }
                self.tell(1.0, true);
            }
            return;
        }
        self.place(t);
        let rules = row_rules();
        for (one, on) in self.all.iter_mut().zip(&self.lineup.row) {
            if !one.begun && t >= on.high / rules.rise + on.does.1 {
                one.begun = true;
                if let Some(who) = one.who {
                    self.row.people[who].taunt(Some(one.taunt), 0.0);
                }
            }
        }
        self.pose(dt, false);
        self.tell(dt, false);
        let up = self.lineup.row.iter().map(|on| on.high / rules.rise).fold(0.0, f32::max);
        if !self.thrown && t >= up {
            self.thrown = true;
            // (Whoever comes back to the page later does not see it once more.)
            if t < up + 0.5 {
                self.celebrate();
            }
        }
        self.fly(dt);
    }

    /// The blocks, `t` seconds after they began to come up.
    fn place(&mut self, t: f32) {
        let rules = row_rules();
        self.row.blocks.clear();
        for on in &self.lineup.row {
            let ([x, d, wide], high) = (on.place, on.high);
            let y = rules.risen(high, t);
            let dark = |c| light(c).map(|v| v * PAINT);
            self.row.blocks.push(Block::new([x, y - high / 2.0, -d], [wide - AIR, high, 1.0], dark(on.block)));
            if let Some(foot) = on.foot {
                let middle = [x, y - high + rules.foot / 2.0, -d];
                self.row.blocks.push(Block::new(middle, [wide + 0.03, rules.foot, 1.04], dark(foot)));
            }
        }
    }

    /// Everybody a little later. `still`: as they look best.
    fn pose(&mut self, dt: f32, still: bool) {
        let rules = row_rules();
        let middle = (self.all.len() as f32 - 1.0) / 2.0;
        let t = self.since.unwrap_or(0.0);
        for (i, (one, on)) in self.all.iter().zip(&self.lineup.row).enumerate() {
            let Some(who) = one.who.map(|w| &mut self.row.people[w]) else { continue };
            if still {
                who.strike(one.taunt, rules.best(&on.does.0) + on.does.1);
            }
            let [x, d, _] = on.place;
            let yaw = std::f32::consts::PI - 0.02 * (i as f32 - middle);
            who.stand([x, rules.risen(on.high, t), -d], yaw, one.armed, still, dt);
        }
    }

    /// The page hears how high everybody is now.
    fn tell(&self, dt: f32, at_once: bool) {
        let rules = row_rules();
        let t = self.since.unwrap_or(0.0);
        let mut said = self.lineup.said.get();
        for ((one, on), tall) in self.all.iter().zip(&self.lineup.row).zip(&mut said.tall) {
            let Some(who) = one.who.map(|w| &self.row.people[w]) else { continue };
            let feet = rules.risen(on.high, t);
            let [head, hand] = who.reach();
            // A hat or raised hands, whichever is higher. Out of the way of a hand at once, back down
            // slowly: a name never bobs.
            let now = (head + one.hat).max(hand + rules.hand) - feet;
            let quick = if now > *tall { 26.0 } else { 1.6 };
            *tall += (now - *tall) * if at_once || *tall == 0.0 { 1.0 } else { 1.0 - (-quick * dt).exp() };
        }
        self.lineup.said.set(said);
    }

    /// Paper in the winners' own dyes, gold and cream: a third each.
    fn celebrate(&mut self) {
        let won = self.lineup.row.iter().filter(|on| on.won.is_some());
        let (Some(first), Some(last)) = (won.clone().next(), won.clone().next_back()) else { return };
        let own: Vec<V3> = won.clone().filter_map(|on| on.won).map(light).collect();
        let [gold, cream] = PAPER.map(linear);
        let spread = if own.len() > 1 { 3.2 } else { 2.0 };
        let z = 0.7 - first.place[1];
        for (x, way) in [(first.place[0] - first.place[2] * 0.8, 1.1), (last.place[0] + last.place[2] * 0.8, -1.1)] {
            for _ in 0..THROWN {
                let d: [f32; 14] = std::array::from_fn(|_| self.dice.roll() as f32);
                let (fast, off) = (0.55 + d[0] * 0.75, |v: f32| (v - 0.5) * 0.5);
                let color = match (d[1] * 3.0) as u32 {
                    0 => own[(d[2] * own.len() as f32) as usize % own.len()],
                    1 => gold,
                    _ => cream,
                };
                let sheet = Sheet {
                    at: [x + off(d[3]), 0.3 + off(d[4]) * 1.6, z + off(d[5])],
                    vel: [
                        way * fast + (d[6] - 0.5) * spread,
                        9.4 * fast + (d[7] - 0.3) * spread,
                        0.3 * fast + (d[8] - 0.5) * spread,
                    ],
                    turn: [d[9] * 6.0, d[10] * 6.0],
                    spin: [(d[11] - 0.5) * 9.0, (d[12] - 0.5) * 9.0],
                    left: 5.0 + d[13] * 2.0,
                    color,
                };
                self.sheets.push(sheet);
            }
        }
    }

    /// `juice/stage/confetti.ts`: up out of a point, tumbling down, gone at the ground.
    fn fly(&mut self, dt: f32) {
        let drag = (-2.1 * dt).exp();
        for (i, s) in self.sheets.iter_mut().enumerate() {
            s.left -= dt;
            s.vel = [s.vel[0] * drag, s.vel[1] * drag - 3.1 * dt, s.vel[2] * drag];
            s.at[0] += (s.vel[0] + (s.left * 3.1 + i as f32).sin() * 0.22) * dt;
            s.at[1] += s.vel[1] * dt;
            s.at[2] += s.vel[2] * dt;
            (0..2).for_each(|k| s.turn[k] += s.spin[k] * dt);
        }
        self.sheets.retain(|s| s.left > 0.0 && s.at[1] > 0.02);
        self.row.paper.clear();
        self.row.paper.extend(self.sheets.iter().take(MOST_FLAKES).map(|s| {
            let size = (s.left * 2.0).min(1.0);
            let place = ig_render::placed(s.at, [s.turn[0], s.turn[1], 0.0], 1.0);
            let wide = [SIZE[0] * size, SIZE[1] * size, size];
            let row = |r: usize| [place[0][r] * wide[0], place[1][r] * wide[1], place[2][r] * wide[2], place[3][r]];
            Bit { place: [row(0), row(1), row(2)], color: [s.color[0], s.color[1], s.color[2], 1.0] }
        }));
    }
}

impl One {
    fn new(i: usize, on: &OnBlock, people: &mut Vec<Figure>) -> One {
        let list = ig_render::people();
        let taunt = list.taunt(&on.does.0);
        let Some(robot) = on.robot else { return One { who: None, taunt, armed: false, hat: 0.0, begun: false } };
        let dress: Dress = worn(&on.looks, &on.name).seen(None, None, light(robot));
        let hat = row_rules().top(on.looks.id(Slot::Hat), dress.body).max(BARE) - row_rules().rest_head;
        let mut who = Figure::new(&dress, (skin_of(&on.name) as f32 / 10.0 + i as f32 * 0.37).fract(), false);
        who.close = true;
        people.push(who);
        One { who: Some(people.len() - 1), taunt, armed: Figure::armed_for(taunt), hat: hat.max(0.2), begun: false }
    }
}
