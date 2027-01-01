//! Somebody at a drill with real keys, in the game's own order, as `tests/helpers/taped-player.ts` of the
//! web game and `tools/export/vectors-training.ts` have them.

use std::rc::Rc;

use ig_sim::constants::{RAIL_COOLDOWN, TICK_DT};
use ig_sim::{Input, Player};
use ig_training::dice::Dice;
use ig_training::places::Places;
use ig_training::robots::{Me, put};
use ig_training::session::{Event, Phase, Session, Who};
use ig_training::shots::{Aim, aim_at, between, wrap};
use ig_training::tables::{Drill, Part, Rule};
use ig_training::tape::Tape;

pub fn aim(p: &Player) -> Aim {
    Aim { yaw: p.yaw, pitch: p.pitch }
}

/// What the hands do this tick: turn `p`, press keys. True: shoot.
pub type Hands = Box<dyn FnMut(&Session, &mut Player, &mut Input, u32) -> bool>;

/// Runs, jumps, boosts and dashes about, turns to a robot and shoots.
pub fn restless(seed: u32, about: f64) -> Hands {
    let (mut d, mut keys) = (Dice::new(seed), 0);
    Box::new(move |run, p, input, tick| {
        let off = |a: &ig_training::session::Actor| between(aim(p), aim_at(p.pos, a.pos));
        let near = run.actors().min_by(|a, b| off(a).total_cmp(&off(b)));
        if let Some(near) = near {
            let goal = aim_at(p.pos, near.pos);
            p.yaw += wrap(goal.yaw - p.yaw) * 0.16 + (d.roll() - 0.5) * 0.012;
            p.pitch += (goal.pitch - p.pitch) * 0.16 + (d.roll() - 0.5) * 0.012;
        }
        if tick.is_multiple_of(24) {
            keys = if d.chance(about) { (d.roll() * 16.0) as u32 } else { 0 };
        }
        input.forward = keys & 1 != 0 && keys & 2 == 0;
        input.left = keys & 4 != 0;
        input.right = keys & 8 != 0 && keys & 4 == 0;
        input.jump_held = d.chance(0.3 * about);
        input.jump = d.chance(0.02 * about);
        input.dash = d.chance(0.005 * about);
        if d.chance(0.008 * about) {
            input.boost = true;
            if d.chance(0.5) {
                input.boost_aim = Some([p.yaw + 0.03, -1.2]);
            }
        }
        near.is_some_and(|a| between(aim(p), aim_at(p.pos, a.pos)) < 2.2)
    })
}

/// Waits until somebody stands there, turns to them at once and shoots off the turn.
pub fn snappy(seed: u32) -> Hands {
    let mut d = Dice::new(seed);
    Box::new(move |run, p, _, _| {
        let near = if run.now() == Part::Duel {
            run.actors().next().map(|a| a.pos)
        } else {
            let stands = |r: &&ig_training::robots::Robot| r.in_view && r.body.vel[0].abs() + r.body.vel[2].abs() < 1.0;
            run.robots.iter().find(stands).map(|r| r.body.pos)
        };
        let Some(near) = near else { return false };
        let goal = aim_at(p.pos, near);
        p.yaw += wrap(goal.yaw - p.yaw) * 0.45 + (d.roll() - 0.5) * 0.01;
        p.pitch += (goal.pitch - p.pitch) * 0.45 + (d.roll() - 0.5) * 0.01;
        between(aim(p), goal) < 1.0 + d.roll() * 6.0
    })
}

/// Keys written down before: how far the view turned, and what was pressed.
pub fn played(keys: Vec<i64>) -> Hands {
    let (mut keys, mut yaw, mut pitch) = (keys.into_iter(), 0, 0);
    let steps = |v: i64| v as f64 / 262_144.0;
    Box::new(move |_, p, input, _| {
        let mut next = || keys.next().expect("the run is over before the keys are");
        yaw += next();
        pitch += next();
        (p.yaw, p.pitch) = (steps(yaw), steps(pitch));
        let k = next();
        (input.forward, input.jump, input.dash) = (true, k & 1 != 0, k & 2 != 0);
        if k & 4 != 0 {
            input.boost = true;
            input.boost_aim = Some([steps(next()), steps(next())]);
        }
        false
    })
}

pub struct What {
    pub drill: Option<Drill>,
    pub seed: u32,
    pub level: u32,
    pub rule: Option<Rule>,
}

/// Plays one run. `watch` sees it before the hands do anything, with what happened in the tick before,
/// and once more at the end.
pub fn taped(
    places: &Rc<Places>,
    what: &What,
    mut hands: Hands,
    mut watch: impl FnMut(&mut Session, &Player, &[Event], u32),
) -> (Session, Vec<u8>) {
    let mut run = Session::new(places, what.drill, what.seed, what.level, what.rule);
    let mut frames = Dice::new(what.seed);
    let mark = run.mark();
    let mut p = Player::new(mark.at);
    p.yaw = mark.yaw;
    let (mut tape, mut gun) = (Tape::default(), 0.0);
    let (mut seen, mut ticks) = (Vec::new(), 0);
    for tick in 0..64 * 200 {
        if run.phase == Phase::Done {
            break;
        }
        ticks = tick + 1;
        watch(&mut run, &p, &seen, tick);
        let mut input = Input::default();
        let fire = hands(&run, &mut p, &mut input, tick);
        tape.hands(&run, &mut input, &mut p);
        let before = p.pos;
        p.step(input, TICK_DT, &places.all, run.frozen());
        gun = f64::max(0.0, gun - TICK_DT);
        run.step(TICK_DT, &Me::of(&p, gun));
        seen = std::mem::take(&mut run.events);
        for e in &seen {
            if let Event::Back { pos, yaw } = e {
                put(&mut p, *pos);
                if let Some(yaw) = yaw {
                    (p.yaw, p.pitch) = (*yaw, 0.0);
                }
                tape.moved();
                if run.now() == Part::Duel {
                    gun = 0.0;
                }
            }
        }
        if !fire || !run.can_fire() || gun > 0.0 {
            continue;
        }
        // Drawn somewhere between the last two ticks; the view has moved on since the click.
        let k = frames.roll();
        let eye = [0, 1, 2].map(|a| before[a] + (p.pos[a] - before[a]) * k);
        let along = Aim { yaw: p.yaw + (frames.roll() - 0.5) * 0.01, pitch: p.pitch };
        let (feet, along) = tape.shot(p.pos, eye, along);
        let (hits, end) = run.rail(feet, along);
        // (What happened by the shot is seen with the next tick.)
        run.shoot(feet, along, &hits, end);
        gun = RAIL_COOLDOWN;
    }
    watch(&mut run, &p, &seen, ticks);
    (run, tape.end())
}

pub fn number(who: Who) -> f64 {
    match who {
        Who::Robot(id) => id.into(),
        Who::Duel => -1.0,
    }
}
