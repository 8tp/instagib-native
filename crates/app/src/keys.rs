//! What is held down, and what was pressed since the match last asked: by keys, by the mouse, and by a
//! controller, which goes the same way.

use ig_pads::assist::{Mark, Near, Strength};
use ig_pads::{Act, Look, Play, Press};
use ig_sim::constants::EYE_HEIGHT;
use ig_sim::spawns::sight_clear;
use ig_sim::{Input, Vec3};

use crate::play::{Game, Who};
use crate::settings::Action;

#[derive(Default)]
pub struct Held {
    /// How many of an action's keys are down. It has up to two, and letting go of one of them is
    /// not letting go.
    keys: [u8; Action::ALL.len()],
    down: u32,
    /// What the controller holds: it says so once, whichever of its buttons it is.
    pad: u32,
    /// Pressed since the last tick. A press and its release between two ticks still count.
    pressed: u32,
    /// Where we looked when boost went down.
    boost_aim: Option<[f64; 2]>,
    /// The left stick: to the right and forward, at most 1 long.
    way: [f64; 2],
}

/// The left stick has to be pushed so far to walk where only eight ways are known.
const WALKS: f64 = 0.35;
/// The sine of 22.5 degrees: where one of the eight ways ends and the next one begins.
const BESIDE: f64 = 0.382_683_4;

impl Held {
    /// Before boost is `set`: the surface is the one we looked at then, wherever the mouse is by the
    /// time of the tick.
    pub fn aim_boost(&mut self, yaw: f64, pitch: f64) {
        self.boost_aim = Some([yaw, pitch]);
    }

    pub fn set(&mut self, action: Action, down: bool) {
        let bit = 1 << action as u32;
        let keys = &mut self.keys[action as usize];
        if down {
            *keys = (*keys + 1).min(2);
            self.down |= bit;
            self.pressed |= bit;
        } else {
            *keys = keys.saturating_sub(1);
            if *keys == 0 {
                self.down &= !bit;
            }
        }
    }

    /// The same by a controller.
    pub fn set_pad(&mut self, action: Action, down: bool) {
        let bit = 1 << action as u32;
        if down {
            self.pad |= bit;
            self.pressed |= bit;
        } else {
            self.pad &= !bit;
        }
    }

    /// The controller is laid down, or another one is there. What the keys hold stays. True: it held the
    /// scoreboard open.
    pub fn let_go_of_pad(&mut self) -> bool {
        let had = std::mem::take(&mut self.pad);
        had & (1 << Action::Scores as u32) != 0
    }

    pub fn is(&self, action: Action) -> bool {
        (self.down | self.pad) & (1 << action as u32) != 0
    }

    pub fn clear(&mut self) {
        *self = Held::default();
    }

    /// What was pressed for the next tick is not done. What is held stays so.
    pub fn drop_presses(&mut self) {
        (self.pressed, self.boost_aim) = (0, None);
    }

    /// Begins the taunt we have on. `worn`: where the match does not say. False: not now.
    pub fn taunt(&mut self, game: &mut Game, worn: &ig_items::Loadout) -> bool {
        let look = game.looks(Who::Me).unwrap_or(worn).get(ig_items::Slot::Emote).cloned();
        let begins = game.taunt(look);
        if begins {
            self.drop_presses();
        }
        begins
    }

    /// Where the left stick is pushed, until it says otherwise.
    pub fn walk(&mut self, way: [f64; 2]) {
        self.way = way;
    }

    /// For one tick, with the left stick as keys: it goes eight ways, and always at full speed.
    pub fn take(&mut self) -> Input {
        let (mut input, [x, y]) = self.take_apart();
        let far = x.hypot(y);
        if far > WALKS && !(input.forward || input.back || input.left || input.right) {
            let (x, y) = (x / far, y / far);
            (input.right, input.left) = (x > BESIDE, x < -BESIDE);
            (input.forward, input.back) = (y > BESIDE, y < -BESIDE);
        }
        input
    }

    /// For one tick: the keys, and the left stick as it is. The ways are held, a jump, a dash and a boost
    /// are pressed anew each time.
    #[allow(clippy::needless_update)]
    pub fn take_apart(&mut self) -> (Input, [f64; 2]) {
        let pressed = std::mem::take(&mut self.pressed);
        let held = self.down | self.pad | pressed;
        let is = |set: u32, action: Action| set & (1 << action as u32) != 0;
        let input = Input {
            forward: is(held, Action::Forward),
            back: is(held, Action::Back),
            left: is(held, Action::Left),
            right: is(held, Action::Right),
            jump: is(pressed, Action::Jump),
            jump_held: is(held, Action::Jump),
            dash: is(pressed, Action::Dash),
            boost: is(pressed, Action::Boost),
            boost_aim: self.boost_aim.take(),
            // Whoever steps the match puts the stick's way in, where it knows one.
            ..Input::default()
        };
        (input, self.way)
    }
}

// --- a controller in a match

/// More than anywhere are in one match or one drill.
const MARKS: usize = 64;

/// What a controller may do with a match, for one frame.
pub struct ByPad<'a> {
    pub game: &'a mut Game,
    pub held: &'a mut Held,
    /// How far in we are, and how much slower the view turns then.
    pub look: Look,
    /// How much help the stick gets now. None: `ig_pads::assist::may_help` says no.
    pub help: Option<Strength>,
    /// A list is open, and one of its lines is chosen.
    pub list: bool,
    /// What we wear where the match does not say.
    pub worn: &'a ig_items::Loadout,
    /// What is left for the pages: chat, the scoreboard, the pause.
    pub did: &'a mut Vec<Did>,
    /// The stick or the sensor turned the view.
    pub turned: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Did {
    Scores(bool),
    Act(Act),
}

impl Play for ByPad<'_> {
    fn look(&self) -> Look {
        Look { pitch: self.game.me.pitch, ..self.look }
    }

    fn near(&self, help: &mut dyn FnMut(&Near)) {
        let Some(strength) = self.help else { return };
        let game = &*self.game;
        // Nobody of our own team, and nobody who cannot be shot just now.
        let enemies = game.people().iter().filter(|p| p.who != Who::Me && !p.safe && !game.side(p.who).mate);
        // Right before a shot: nothing is fetched from the heap for it.
        let (mut marks, mut n) = ([Mark { who: 0, feet: [0.0; 3] }; MARKS], 0);
        for p in enemies.take(MARKS) {
            (marks[n], n) = (Mark { who: number(p.who), feet: p.feet }, n + 1);
        }
        let eye = game.eye();
        let walls = &game.world.walls;
        let at = |feet: Vec3, h: f64| [feet[0], feet[1] + h, feet[2]];
        // The chest, or the head.
        let sees = |feet: Vec3| [1.0, EYE_HEIGHT].iter().any(|h| sight_clear(eye, at(feet, *h), walls));
        help(&Near { eye, yaw: game.me.yaw, pitch: game.me.pitch, marks: &marks[..n], strength, sees: &sees });
    }

    fn list(&self) -> bool {
        self.list
    }

    fn turn(&mut self, right: f64, down: f64) {
        // One that is no number would stay in the view for good.
        if !(right.is_finite() && down.is_finite()) {
            return;
        }
        self.turned = true;
        self.game.look(-right, -down);
    }

    fn walk(&mut self, way: [f64; 2]) {
        self.held.walk(way);
    }

    fn press(&mut self, what: Press, down: bool, at: u64) {
        if down && what == Press::Jump && self.game.filming() {
            return self.game.skip_reel();
        }
        let action = match what {
            Press::Fire => Action::Fire,
            Press::Boost => Action::Boost,
            Press::Jump => Action::Jump,
            Press::Dash => Action::Dash,
            Press::Zoom => Action::Zoom,
            Press::Scores => Action::Scores,
        };
        match action {
            Action::Fire if down => _ = self.game.fire_at(at),
            Action::Boost if down => self.held.aim_boost(self.game.me.yaw, self.game.me.pitch),
            Action::Scores => self.did.push(Did::Scores(down)),
            _ => {}
        }
        self.held.set_pad(action, down);
    }

    fn let_go(&mut self) {
        if self.held.let_go_of_pad() {
            self.did.push(Did::Scores(false));
        }
    }

    fn act(&mut self, what: Act) {
        // In its turn: a shot or a jump after it ends it, and one before it was before it.
        if what == Act::Taunt {
            self.held.taunt(self.game, self.worn);
        } else {
            self.did.push(Did::Act(what));
        }
    }
}

/// The same one has the same number for as long as they are there.
fn number(who: Who) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    who.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tap_between_two_ticks_is_not_lost() {
        let mut held = Held::default();
        held.set(Action::Jump, true);
        held.set(Action::Jump, false);
        assert!(held.take().jump);
        assert!(!held.take().jump);
        held.set(Action::Jump, true);
        assert!(held.take().jump && !held.take().jump, "held is not pressed again");
        held.set(Action::Forward, true);
        assert!(held.take().forward && held.take().forward);
        // W and the arrow, one after the other.
        held.set(Action::Forward, true);
        held.set(Action::Forward, false);
        assert!(held.take().forward, "the other key is still down");
        held.clear();
        assert!(!held.take().forward);
    }

    #[test]
    fn a_controller_holds_a_thing_once_and_lets_go_of_all_of_it() {
        let mut held = Held::default();
        // Both sticks are "zoom", and one of them is let go: only the last one says so.
        held.set_pad(Action::Zoom, true);
        held.set_pad(Action::Zoom, true);
        held.set_pad(Action::Zoom, false);
        assert!(!held.is(Action::Zoom));
        held.set_pad(Action::Jump, true);
        held.set(Action::Jump, true);
        assert!(!held.let_go_of_pad());
        assert!(held.is(Action::Jump), "the key is still down");
        held.set_pad(Action::Scores, true);
        assert!(held.let_go_of_pad());
    }

    #[test]
    fn a_taunt_of_a_controller_has_its_turn_between_what_was_pressed() {
        let worn = ig_items::Loadout::default();
        let does = |before: Option<Press>, after: Option<Press>| {
            let against = crate::bots::Against { mode: ig_net::message::Mode::Ffa, bots: 1, skill: 0 };
            let mut game = Game::offline("causeway", against, 3).unwrap();
            game.solo.as_mut().unwrap().away(1e9);
            for _ in 0..120 * 5 {
                game.step_time(1.0 / 120.0, game.at + 1_000_000_000 / 120, &mut Input::default);
            }
            let (mut held, mut did) = (Held::default(), Vec::new());
            let look = Look { pitch: 0.0, scale: 1.0, zoomed: false, zoom: 0.0 };
            let (game, held) = (&mut game, &mut held);
            let mut pad =
                ByPad { game, held, look, help: None, list: false, worn: &worn, did: &mut did, turned: false };
            before.into_iter().for_each(|b| pad.press(b, true, 0));
            pad.act(Act::Taunt);
            after.into_iter().for_each(|a| pad.press(a, true, 0));
            let jumps = pad.held.take().jump;
            (pad.game.taunting(), jumps, pad.game.shots)
        };
        assert_eq!(does(None, None), (true, false, 0));
        assert_eq!(does(Some(Press::Jump), None), (true, false, 0), "that one was before it");
        assert_eq!(does(None, Some(Press::Jump)), (true, true, 0), "and this one ends it with the next tick");
        assert_eq!(does(None, Some(Press::Fire)).2, 0, "nobody shoots in a taunt");
    }

    #[test]
    fn the_left_stick_goes_eight_ways_where_only_keys_are_known() {
        let mut held = Held::default();
        let mut ways = |x: f64, y: f64| {
            held.walk([x, y]);
            let i = held.take();
            (i.forward, i.back, i.left, i.right)
        };
        assert_eq!(ways(0.0, 1.0), (true, false, false, false));
        assert_eq!(ways(0.3, 0.9), (true, false, false, false), "a little beside it is still forward");
        assert_eq!(ways(0.7, 0.7), (true, false, false, true));
        assert_eq!(ways(-0.5, -0.02), (false, false, true, false));
        assert_eq!(ways(0.1, 0.2), (false, false, false, false));
        held.walk([1.0, 0.0]);
        held.set(Action::Forward, true);
        assert!(held.take().forward && !held.take().right, "a key goes before it");
        assert_eq!(held.take_apart().1, [1.0, 0.0]);
    }
}
