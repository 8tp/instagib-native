//! Taunts: `tryTaunt` and `applyTauntCamera` of `game.ts`, and how long a killcam stays for one
//! (`replay-clock.ts`). Ours holds us still until it is over or we jump, and the camera swings out around
//! us meanwhile. It shows nobody that our own eyes could not see from where we stand, and in a duel it
//! stays where it is.

use ig_items::{Look, Slot};
use ig_replay::camera::{clear_line, room};
use ig_sim::constants::EYE_HEIGHT;
use ig_sim::{Input, Vec3};

use super::reel::Lens;
use super::{Game, News, Person, Who, along, sub};
use crate::people::{bot, taunt_lasts};
use ig_net::message::Mode;

/// Seconds from one to the next.
const COOLDOWN: f64 = 3.0;
/// Metres from the middle of our body, and so short that it can't look around a corner.
const RADIUS: f64 = 1.3;
/// Above it.
const RISE: f64 = 0.55;
/// Radians to either side of straight behind us: never round to the front.
const SWING: f64 = 1.15;
const TURN: f64 = 0.9;
/// It comes back over the last stretch.
const OUT: f64 = 0.45;
const MARGIN: f64 = 0.35;

/// The killcam stays for a taunt of whoever got us: from so many seconds before its end, and so much
/// longer at most.
const LAST: f64 = 0.25;
pub(super) const STAYS: f64 = 1.2;

/// Ours.
#[derive(Clone, Copy, Debug)]
struct Own {
    t: f64,
    lasts: f64,
    /// 0 in our eyes, 1 all the way out.
    blend: f64,
    orbit: f64,
    /// How far out there is room for it.
    free: f64,
    /// A jump ended it: we can move again, and the camera glides home.
    left: bool,
    lens: Option<Lens>,
    /// The camera is clear of our body.
    seen: bool,
}

/// Somebody else's.
#[derive(Clone, Copy, Debug)]
struct Theirs {
    who: Who,
    until: f64,
    from: Vec3,
}

#[derive(Debug, Default)]
pub(super) struct Taunts {
    own: Option<Own>,
    /// On our clock.
    next: f64,
    theirs: Vec<Theirs>,
    /// Which ways were held a tick ago, while we are dead.
    ways: [bool; 4],
}

/// Whoever walks or jumps away from their taunt has ended it.
fn strayed(now: Vec3, from: Vec3) -> bool {
    let d = sub(now, from);
    d[0].hypot(d[2]) > 0.6 || d[1] > 0.5
}

fn wrap(a: f64) -> f64 {
    (a + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI
}

/// Towards there, as yaw and pitch.
fn towards(d: Vec3) -> [f64; 2] {
    [(-d[0]).atan2(-d[2]), d[1].atan2(d[0].hypot(d[2]))]
}

impl Game {
    /// Begins ours. `look`: the one we have on. False: not now.
    pub fn taunt(&mut self, look: Option<Look>) -> bool {
        let here = self.watch.is_none() && self.vote.is_none() && !self.filming() && self.armed();
        if !here || !self.me.on_ground || self.taunts.own.is_some() || self.clock < self.taunts.next {
            return false;
        }
        let lasts = taunt_lasts(look.as_ref());
        self.taunts.next = self.clock + COOLDOWN;
        self.taunts.own =
            Some(Own { t: 0.0, lasts, blend: 0.0, orbit: 0.0, free: 0.0, left: false, lens: None, seen: false });
        self.early = false;
        if let Some(line) = &self.line {
            line.taunt();
        }
        self.tape.taunt(Who::Me);
        self.news.push(News::Taunt { by: Who::Me, look });
        true
    }

    /// We are in the middle of one: neither feet nor gun do anything.
    pub fn taunting(&self) -> bool {
        self.taunts.own.is_some_and(|own| !own.left && own.t < own.lasts)
    }

    pub(super) fn stop_taunt(&mut self) {
        self.taunts.own = None;
    }

    /// What we may do of this in the middle of a taunt.
    pub(super) fn held_still(&mut self, input: Input) -> Input {
        if !self.taunting() {
            return input;
        }
        if input.jump {
            if let Some(own) = &mut self.taunts.own {
                own.left = true;
            }
            return input;
        }
        Input::default()
    }

    /// Somebody else began one. Without a look it is the one they have on.
    pub(super) fn they_taunt(&mut self, by: Who, look: Option<Look>) {
        // Ours is on already, and whoever we look on at is not to be seen.
        if by == Who::Me {
            return;
        }
        let worn = match by {
            Who::Bot(_) => bot(self.name_of(by)),
            _ => self.looks(by),
        };
        let look = look.or_else(|| worn?.get(Slot::Emote).cloned());
        if let Some(from) = self.people.iter().find(|p| p.who == by).map(|p| p.feet) {
            self.taunts.theirs.retain(|t| t.who != by);
            self.taunts.theirs.push(Theirs { who: by, until: self.clock + taunt_lasts(look.as_ref()), from });
        }
        self.tape.taunt(by);
        // Who stands there for them in a ranked match is a picture of then, and they do this now.
        if !self.keeps_secret(by) {
            self.news.push(News::Taunt { by, look });
        }
    }

    /// Whoever got us is in the middle of one before our eyes. Not in a ranked match: where they are now
    /// is not shown there.
    pub(super) fn gloats(&self, who: Who) -> bool {
        let Some(them) = self.people.iter().find(|p| p.who == who).filter(|_| !self.ranked) else { return false };
        let theirs = |t: &&Theirs| t.who == who && t.until > self.clock && !strayed(them.feet, t.from);
        self.taunts.theirs.iter().any(|t| theirs(&t))
    }

    /// Seconds that our return waits in this step of `dt`.
    pub(super) fn stays_for(&self, dt: f64) -> f64 {
        let Some(death) = self.death.filter(|d| d.left <= LAST && d.stays > 0.0) else { return 0.0 };
        if self.gloats(death.by) { dt.min(death.stays) } else { 0.0 }
    }

    /// We are back already, and it only still shows them: a new press of anything ends that.
    pub(super) fn wakes(&mut self, input: Input) {
        let ways = [input.forward, input.back, input.left, input.right];
        let was = std::mem::replace(&mut self.taunts.ways, ways);
        let pressed = input.jump || input.dash || input.boost || ways.iter().zip(was).any(|(now, was)| *now && !was);
        if let Some(death) = self.death.as_mut().filter(|d| pressed && d.stays < STAYS) {
            death.left = 0.0;
        }
    }

    /// The camera one frame on, and who can be seen from it.
    pub(super) fn swing(&mut self, dt: f64) {
        self.taunts.theirs.retain(|t| t.until > self.clock);
        let Some(mut own) = self.taunts.own else { return };
        if !self.lives() {
            return self.stop_taunt();
        }
        own.t += dt;
        let (eye, [yaw, pitch]) = (self.eye(), [self.me.yaw, self.me.pitch]);
        let leaves = own.left || own.t >= own.lasts - OUT;
        // The others see it there, too, but our own camera never leaves our eyes.
        let stays = self.ranked || self.mode() == Mode::Duel;
        let (to, fast) = (if leaves || stays { 0.0 } else { 1.0 }, if leaves { 12.0 } else { 6.0 });
        own.blend += (to - own.blend) * (1.0 - (-fast * dt).exp());
        own.orbit += dt * TURN * (own.t / 0.6).min(1.0);
        let out = own.blend * own.blend * (3.0 - 2.0 * own.blend);

        let middle = [eye[0], eye[1] - EYE_HEIGHT + 1.0, eye[2]];
        let (sin, cos) = (yaw + SWING * own.orbit.sin()).sin_cos();
        let way = sub([middle[0] + sin * RADIUS, middle[1] + RISE, middle[2] + cos * RADIUS], eye);
        let long = way.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-6);
        let way = way.map(|v| v / long);
        let boxes = &self.world.arena.boxes;
        let free = room(boxes, eye, way, long, MARGIN);
        // At once out of a wall, and slowly back.
        own.free = if free < own.free { free } else { own.free + (free - own.free) * (1.0 - (-10.0 * dt).exp()) };
        let reach = own.free * out;
        own.seen = out > 0.3 && reach > 0.7;
        own.lens = (own.blend > 1e-3).then(|| {
            let at = along(eye, way, reach);
            // While it is still in our head there is no way down to the body to look along.
            let [to_yaw, to_pitch] =
                towards(sub([middle[0], middle[1] + 0.35, middle[2]], along(eye, way, reach.max(0.3))));
            let (yaw, pitch) = (yaw + wrap(to_yaw - yaw) * out, pitch + (to_pitch - pitch) * out);
            Lens { eye: at, yaw, pitch, roll: 0.0, fov: self.sight.fov }
        });
        if own.blend > 0.02 {
            let seen = |p: &Person| {
                [0.25, 1.0, 1.7].iter().any(|up| clear_line(boxes, eye, along(p.feet, [0.0, 1.0, 0.0], *up)))
            };
            self.people.retain(seen);
        }
        let over = own.t >= own.lasts || own.left && own.blend < 0.02;
        self.taunts.own = (!over).then_some(own);
    }

    pub(super) fn taunt_lens(&self) -> Option<Lens> {
        self.taunts.own?.lens
    }

    /// Ourselves in our own taunt, and whether the camera is far enough out for us to be seen.
    pub fn ourselves(&self) -> Option<(Person, bool)> {
        let seen = self.taunts.own?.seen;
        let eye = self.eye();
        let us = Person {
            who: Who::Me,
            feet: [eye[0], eye[1] - EYE_HEIGHT, eye[2]],
            vel: [0.0; 3],
            yaw: self.me.yaw,
            pitch: 0.0,
            skin: self.skin(Who::Me),
            air: f64::from(u8::from(!self.me.on_ground)),
            safe: false,
            team: self.team(),
            run: 0.0,
        };
        Some((us, seen))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots::{Against, Stand};
    use crate::play::WARM_UP;

    fn run(game: &mut Game, seconds: f64, input: Input) {
        for i in 0..(seconds * 120.0) as u32 {
            let now = game.at + 1_000_000_000 / 120;
            // A press is one tick's.
            let pressed = Input { jump: input.jump && i == 0, ..input };
            game.step_time(1.0 / 120.0, now, &mut || pressed);
        }
    }

    fn game(mode: Mode) -> Game {
        let mut game = Game::offline("causeway", Against { mode, bots: 1, skill: 0 }, 3).unwrap();
        game.solo.as_mut().unwrap().away(1e9);
        run(&mut game, WARM_UP + 0.1, Input::default());
        game
    }

    fn stand(game: &mut Game, feet: Vec3, yaw: f64) {
        let solo = game.solo.as_mut().unwrap();
        solo.squad.bots[0].alive = true;
        solo.put(0, Stand { feet, yaw, pitch: 0.0 });
    }

    const WALK: Input = Input {
        forward: true,
        back: false,
        left: false,
        right: false,
        jump: false,
        jump_held: false,
        dash: false,
        boost: false,
        boost_aim: None,
        way: [0.0; 2],
    };

    #[test]
    fn a_taunt_holds_us_and_the_camera_comes_back() {
        let mut game = game(Mode::Ffa);
        let at = game.me.pos;
        assert!(game.taunt(None) && !game.taunt(None));
        assert!(game.news.iter().any(|n| matches!(n, News::Taunt { by: Who::Me, .. })));
        run(&mut game, 1.0, WALK);
        assert_eq!(game.me.pos, at, "feet and gun are still");
        assert!(!game.fire());
        let lens = game.lens().expect("it is outside");
        let d = sub(lens.eye, game.eye());
        assert!((0.3..1.5).contains(&d[0].hypot(d[2])) && game.ourselves().is_some_and(|us| us.1), "{lens:?}");
        run(&mut game, taunt_lasts(None) - 1.0 + 0.05, WALK);
        assert!(!game.taunting() && game.lens().is_none() && game.ourselves().is_none());
        run(&mut game, 0.3, WALK);
        assert_ne!(game.me.pos, at);
        assert!(!game.taunt(None), "not every moment");
    }

    #[test]
    fn a_jump_ends_it_and_a_duel_stays_in_our_eyes() {
        let mut game = game(Mode::Ffa);
        game.taunt(None);
        run(&mut game, 0.8, Input::default());
        run(&mut game, 0.1, Input { jump: true, ..WALK });
        assert!(!game.taunting() && !game.me.on_ground);
        run(&mut game, 0.6, WALK);
        assert!(game.lens().is_none());

        let mut duel = self::game(Mode::Duel);
        assert!(duel.taunt(None));
        run(&mut duel, 1.0, Input::default());
        assert!(duel.taunting() && duel.lens().is_none() && duel.ourselves().is_some_and(|us| !us.1));
    }

    /// Nobody behind a wall shows up because the camera is where our eyes are not.
    #[test]
    fn it_shows_nobody_our_eyes_could_not_see() {
        let mut game = game(Mode::Ffa);
        let eye = game.eye();
        let boxes = game.world.arena.boxes.clone();
        let sees =
            |feet: Vec3| [0.25, 1.0, 1.7].iter().any(|up| clear_line(&boxes, eye, [feet[0], feet[1] + up, feet[2]]));
        let spots: Vec<Vec3> = game.world.map.head.spawns.iter().map(|s| std::array::from_fn(|i| s[i])).collect();
        let (hidden, open) = (spots.iter().find(|s| !sees(**s)).copied(), spots.iter().find(|s| sees(**s)).copied());
        game.taunt(None);
        run(&mut game, 0.8, Input::default());
        for (spot, there) in [(hidden, 0), (open, 1)] {
            let Some(feet) = spot else { continue };
            stand(&mut game, feet, 0.0);
            run(&mut game, 0.02, Input::default());
            assert_eq!(game.people().len(), there, "{feet:?}");
        }
        assert!(hidden.is_some(), "this map has walls");
    }

    #[test]
    fn our_return_waits_for_their_taunt_and_a_press_ends_that() {
        for press in [false, true] {
            let mut game = game(Mode::Ffa);
            let (us, yaw) = (game.me.pos, game.me.yaw);
            let feet = [us[0] - yaw.sin() * 5.0, us[1], us[2] - yaw.cos() * 5.0];
            stand(&mut game, feet, yaw);
            run(&mut game, 0.02, Input::default());
            game.fall_to(Who::Bot(0));
            game.solo.as_mut().unwrap().squad.bots[0].brain.gloat();
            run(&mut game, super::super::DEAD + 0.1, WALK);
            assert!(game.death.is_some(), "they are not done");
            if press {
                run(&mut game, 0.05, Input { left: true, ..WALK });
                assert!(game.death.is_none());
            } else {
                run(&mut game, STAYS, WALK);
                assert!(game.death.is_none(), "it does not wait for ever");
            }
        }
    }
}
