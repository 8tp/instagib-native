//! What is held down, and what was pressed since the match last asked.

use ig_sim::Input;

use crate::settings::Action;

#[derive(Default)]
pub struct Held {
    /// How many of an action's keys are down. It has up to two, and letting go of one of them is
    /// not letting go.
    keys: [u8; Action::ALL.len()],
    down: u32,
    /// Pressed since the last tick. A press and its release between two ticks still count.
    pressed: u32,
    /// Where we looked when boost went down.
    boost_aim: Option<[f64; 2]>,
}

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

    pub fn is(&self, action: Action) -> bool {
        self.down & (1 << action as u32) != 0
    }

    pub fn clear(&mut self) {
        *self = Held::default();
    }

    /// For one tick: the ways are held, a jump, a dash and a boost are pressed anew each time.
    pub fn take(&mut self) -> Input {
        let pressed = std::mem::take(&mut self.pressed);
        let held = self.down | pressed;
        let is = |set: u32, action: Action| set & (1 << action as u32) != 0;
        Input {
            forward: is(held, Action::Forward),
            back: is(held, Action::Back),
            left: is(held, Action::Left),
            right: is(held, Action::Right),
            jump: is(pressed, Action::Jump),
            jump_held: is(held, Action::Jump),
            dash: is(pressed, Action::Dash),
            boost: is(pressed, Action::Boost),
            boost_aim: self.boost_aim.take(),
        }
    }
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
}
