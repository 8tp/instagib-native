//! The Late Show: five strips of film on a small drive-in screen, five cars watching. The result is
//! known before anything turns; this only shows it.

mod cars;
mod curtain;
mod desk;
mod feature;
mod layout;
mod monster;
mod plan;
mod posters;
mod screen;
mod title;
mod western;
mod window;
mod wins;

use aim_ui::prelude::*;
use ig_items::count;

use self::cars::Car;
use self::feature::{Feature, Phase, Stage};
use self::layout::{BOARD, CELL, GLASS, REELS, car_x, mid};
use self::plan::{First, Roll};
use self::screen::{CLAP_AT, Films, Print, Stay};
use self::title::Title;
pub use self::window::Window;
use crate::bits::{Burst, UP};
use crate::letters::Letters;
use crate::pen::{Pen, Put};
use crate::reel::{Pops, Reel};
use crate::roll::Cell;
use crate::scene::{Base, Scene};
use crate::spring::{Spring, clamp01, counted, lerp, soon};

const INK: u32 = 0x241630;
const RED: u32 = 0xE8412A;

/// When the first reel stops, each other one after it, and one everybody waits for.
#[derive(Clone, Copy)]
struct Pace {
    first: f32,
    gap: f32,
    wait: f32,
}

const PACE: Pace = Pace { first: 0.5, gap: 0.17, wait: 1.02 };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lights {
    Idle,
    Run,
    Tense,
    Win,
    Out,
}

struct Tally {
    to: i64,
    t: f32,
    dur: f32,
    seen: i64,
}

type Next = fn(&mut LateShow);

pub struct LateShow {
    base: Base<LateShow>,
    films: Films,
    print: Print,
    reels: Vec<Reel>,
    cars: [Car; REELS],
    line: Letters,
    /// The letter board on its hooks.
    swing: Spring,
    pot: i64,
    says_pot: bool,
    /// The roll somebody bet on.
    spin: First,
    /// The one that is on the reels.
    roll: Roll,
    landed: Option<Next>,
    /// When the big one is counted.
    next: Option<Next>,
    lights: Lights,
    lights_t: f32,
    dim_to: f32,
    /// The reel everybody waits for.
    wait_on: Option<usize>,
    tense: f32,
    pops: Pops,
    /// Seconds since the clapper began to fall.
    clap: f32,
    claps: Vec<Cell>,
    /// Wilds that are nailed on.
    stays: Vec<Stay>,
    tally: Option<Tally>,
    /// When nothing else happens, one line after the other: until the next one, and which it is.
    cycle: Option<(f32, usize)>,
    /// Seconds since the film leader began.
    lead: Option<f32>,
    /// The sign: 1 is off and away while a film runs.
    up: Spring,
    /// Where the sky and the shade go.
    to: (f32, f32),
    began: f32,
    title: Title,
    feature: Feature,
}

impl LateShow {
    pub fn new() -> LateShow {
        let roll = plan::rest();
        let mut show = LateShow {
            base: Base::default(),
            films: Films::new(),
            print: Print::Color,
            reels: roll.stop.grid.iter().map(|col| Reel::still(col)).collect(),
            cars: std::array::from_fn(|_| Car::default()),
            line: Letters::default(),
            swing: Spring::new(0.0, 1.6, 0.12),
            pot: 0,
            says_pot: false,
            spin: First::default(),
            roll,
            landed: None,
            next: None,
            lights: Lights::Idle,
            lights_t: 0.0,
            dim_to: 0.0,
            wait_on: None,
            tense: 0.0,
            pops: Pops::default(),
            clap: 9.0,
            claps: Vec::new(),
            stays: Vec::new(),
            tally: None,
            cycle: None,
            lead: None,
            up: Spring::new(0.0, 1.7, 0.72),
            to: (0.0, 0.0),
            began: 0.0,
            title: Title::default(),
            feature: Feature::default(),
        };
        show.say_pot();
        show.line.stand();
        show
    }

    pub fn phase(&self) -> Phase {
        self.feature.phase
    }

    /// As the server last said it.
    pub fn set_pot(&mut self, coins: i64) {
        if coins != self.pot {
            self.pot = coins;
            if self.says_pot {
                self.say_pot();
                self.line.stand();
                self.swing.snap(0.0);
            }
        }
    }

    fn say<const N: usize>(&mut self, line: [(String, u32); N]) {
        self.line.say(line);
        self.says_pot = false;
        self.swing.kick(0.5);
    }

    fn say_pot(&mut self) {
        self.say([("JACKPOT".into(), INK), (count(self.pot.max(0) as u64), RED)]);
        self.says_pot = true;
    }

    fn lit(&mut self, lights: Lights) {
        (self.lights, self.lights_t) = (lights, 0.0);
    }

    /// The light goes, this far and in this colour.
    fn gloom(&mut self, k: f32, color: u32) {
        (self.to.1, self.base.shade_color) = (k, color);
    }

    fn sign(&mut self, there: bool) {
        self.up.to = if there { 0.0 } else { 1.0 };
        self.base.cue(if there { "sign-back" } else { "sign-off" });
    }

    // --- one roll

    pub fn begin(&mut self, spin: First) {
        if self.feature.phase != Phase::Off {
            return;
        }
        self.base.forget();
        self.base.done = false;
        self.title.clear();
        (self.tally, self.cycle, self.next, self.lead) = (None, None, None, None);
        if !self.says_pot {
            self.say_pot();
        }
        self.base.shove(0.0, 26.0);
        let roll = spin.roll.clone();
        self.spin = spin;
        self.spin_to(roll, PACE, LateShow::after);
    }

    /// One after the other. One takes longer only while two film reels really stand there.
    fn spin_to(&mut self, roll: Roll, pace: Pace, landed: Next) {
        self.landed = Some(landed);
        self.began = self.base.t;
        self.pops.0.clear();
        self.claps.clear();
        (self.clap, self.wait_on, self.dim_to) = (9.0, None, 0.0);
        self.lit(Lights::Run);
        let mut at = pace.first;
        for (i, (r, reel)) in self.reels.iter_mut().zip(&roll.stop.reels).enumerate() {
            if i > 0 {
                at += if roll.waits[i] { pace.wait } else { pace.gap };
            }
            r.start(reel, i, at);
        }
        self.roll = roll;
        self.base.cue("run");
    }

    fn land(&mut self, i: usize) {
        let last = i == REELS - 1;
        let base = &mut self.base;
        base.cue_at("stop", i as f32);
        base.shove(0.0, if last { 42.0 } else { 24.0 });
        let car = &mut self.cars[i];
        car.drop.kick(if last { 95.0 } else { 62.0 });
        car.head.kick(-90.0);
        car.brake = 1.0;
        base.bits.burst(Burst {
            n: 7.0,
            x: car_x(i),
            y: GLASS.bottom() + 6.0,
            spread: CELL.x / 2.0,
            speed: (20.0, 90.0),
            angle: UP,
            cone: 1.2,
            colors: &[0xFFF1D0, 0xFFD9A0],
            size: (2.0, 4.0),
            life: (0.25, 0.5),
            g: 260.0,
            ..Burst::default()
        });
        for (row, letter) in self.roll.stop.grid[i].iter().enumerate() {
            if self.films.wild(*letter) && !self.stays.iter().any(|s| s.cell == (i, row)) {
                self.claps.push((i, row));
                self.clap = 0.0;
            }
        }
        let reels: Vec<Cell> = self.roll.film.iter().copied().filter(|c| c.0 <= i).collect();
        if reels.iter().any(|c| c.0 == i) {
            base.cue_at("reel-lands", (reels.len() - 1) as f32);
            for c in reels.iter().filter(|c| c.0 == i) {
                self.pops.pop(*c, 0.3, 0.3);
            }
        }
        if !last && self.roll.waits[i + 1] {
            if self.wait_on.is_none() {
                self.lit(Lights::Tense);
                self.base.cue("roll");
                for c in &mut self.cars {
                    c.head.to = -13.0;
                }
            }
            (self.wait_on, self.tense, self.dim_to) = (Some(i + 1), 0.0, 0.62);
            self.base.lean_in(0.05, car_x(i + 1), GLASS.center().y);
            for c in &reels {
                self.pops.pop(*c, 0.35, 0.35);
            }
        } else if self.wait_on.take().is_some() {
            self.base.lean_out();
            self.dim_to = 0.0;
            for c in &mut self.cars {
                c.head.to = 0.0;
            }
            if !last {
                self.lit(Lights::Run);
            }
        }
        if last {
            if reels.len() < 3 {
                self.pops.light(&[], 0.0);
            }
            if let Some(landed) = self.landed.take() {
                landed(self);
            }
        }
    }

    // --- by seconds

    fn step_clap(&mut self, dt: f32) {
        let was = self.clap;
        self.clap += dt;
        if was >= CLAP_AT || self.clap < CLAP_AT {
            return;
        }
        for c in &self.claps {
            self.base.cue("clap");
            self.base.shove(0.0, 34.0);
            self.base.bits.burst(Burst {
                n: 12.0,
                x: mid(*c).x,
                y: mid(*c).y - CELL.y / 2.0 + 30.0,
                spread: 50.0,
                speed: (60.0, 240.0),
                angle: UP,
                cone: 1.4,
                colors: &[0xFFF6E2, 0xFFD9A0],
                size: (2.0, 5.0),
                life: (0.2, 0.5),
                g: 300.0,
                ..Burst::default()
            });
        }
    }

    fn step_tally(&mut self, dt: f32) {
        let Some(tally) = &mut self.tally else { return };
        let ticks = |t: f32| (t * 1000.0 / 55.0).floor();
        let was = ticks(tally.t);
        tally.t += dt;
        let k = clamp01(tally.t / tally.dur);
        let v = counted(tally.to, k).max(1);
        if ticks(tally.t) != was {
            self.base.cue_at("tick", k);
        }
        self.line.second(format!("+{}", count(v as u64)));
        self.base.paid += v - tally.seen;
        tally.seen = v;
        if k >= 1.0 {
            self.tally = None;
            self.base.cue("paid");
            self.swing.kick(0.8);
            if let Some(next) = self.next.take() {
                next(self);
            }
        }
    }

    fn step_cycle(&mut self, dt: f32) {
        let Some((left, i)) = &mut self.cycle else { return };
        *left -= dt;
        if *left <= 0.0 {
            let lines = &self.spin.roll.stop.lines;
            *i = i.wrapping_add(1) % lines.len();
            *left = 1.15;
            self.pops.light(&lines[*i], 0.8);
        }
    }
}

impl Scene for LateShow {
    fn base(&mut self) -> &mut Base<LateShow> {
        &mut self.base
    }

    fn now(&self) -> &Base<LateShow> {
        &self.base
    }

    fn moved(&mut self, dt: f32) {
        self.lights_t += dt;
        self.line.step(dt);
        self.swing.step(dt);
        self.up.step(dt);
        self.base.sky = lerp(self.base.sky, self.to.0, soon(3.6, dt));
        self.base.shade = lerp(self.base.shade, self.to.1, soon(3.6, dt));
        self.lead = self.lead.map(|t| t + dt);
        if self.wait_on.is_some() {
            self.tense += dt;
        }
        self.step_clap(dt);
        for i in 0..self.reels.len() {
            let slow = self.wait_on == Some(i);
            let since = self.base.t - self.began;
            if self.reels[i].step(dt, since, if slow { 0.0 } else { self.dim_to }, slow) {
                self.land(i);
            }
        }
        for c in &mut self.cars {
            c.step(dt);
        }
        self.pops.step(dt);
        for s in &mut self.stays {
            s.step(dt);
        }
        self.step_tally(dt);
        self.step_cycle(dt);
        if self.title.dances() {
            let t = self.base.t;
            for (i, c) in self.cars.iter_mut().enumerate() {
                if (t * 7.5 + i as f32 * 1.3).sin() > 0.995 {
                    c.head.kick(-60.0);
                }
            }
        }
        self.step_title(dt);
        self.step_feature(dt);
    }

    fn behind(&self, g: &mut Painter, window: Rect) {
        match &self.feature.stage {
            Some(Stage::Western(w)) => w.behind(g, window),
            Some(Stage::Monster(m)) => m.behind(g, window),
            None => {}
        }
    }

    fn draw(&self, g: &mut Painter) {
        let base = &self.base;
        let Feature { stage, curtain, posters, .. } = &self.feature;
        let light = (base.shade * 0.82, base.shade_color);
        self.title.behind(g);
        if self.up.x < 0.99 {
            g.at(0.0, -self.up.x * 330.0 + self.swing.x * 5.0, 0.0, (1.0, 1.0), |g| {
                g.put_as("late-sign", 720.0, 405.0, Put { dark: light.0, shade: light.1, ..Put::default() });
                self.line.draw(g, BOARD, (26.0, 24.0), 34.4);
                self.draw_bulbs(g);
            });
        }
        g.clipped(GLASS, Corners::SQUARE, |g| self.draw_glass(g));
        // What stands out over the frame stays behind the curtain.
        let frame = if curtain.there() { GLASS } else { rect(-720.0, -810.0, 2880.0, 2430.0) };
        g.clipped(frame, Corners::SQUARE, |g| {
            if !self.title.full() {
                self.draw_stays(g);
                self.draw_pops(g);
            }
            curtain.draw(g);
        });
        self.title.draw(g);
        match stage {
            Some(Stage::Western(w)) => w.front(g),
            Some(Stage::Monster(m)) => m.front(g),
            None => {}
        }
        posters.draw(g);
        for (i, c) in self.cars.iter().enumerate() {
            c.draw(g, i, base.t, light, self.title.dances());
        }
        match stage {
            Some(Stage::Western(w)) => w.over(g),
            Some(Stage::Monster(m)) => m.over(g),
            None => {}
        }
        base.bits.draw(g);
        self.feature.draw(g);
        self.title.draw_amount(g);
    }
}
