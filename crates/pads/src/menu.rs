//! A controller outside of a match: directions go to what lies there, the lower button presses, the right
//! one goes back, shoulders change tabs, the right stick scrolls. `src/pad/menu.ts` of the web game, as far
//! as it is about the controller; where things lie is the toolkit's business.

use aim_ui::input::{Event, KeyPress, NamedKey, Pad};
use aim_ui::prelude::Ui;

use crate::glyphs;
use crate::hands::{Did, Stand, Step};
use crate::kind::Family;
use crate::place;
use crate::setup::Button;

/// Seconds until a held direction repeats, and how quick it gets.
const HOLD: f64 = 0.32;
const FAST: f64 = 0.045;
const FIRST: f64 = 0.12;
const QUICKER: f64 = 0.86;
/// Of the stick's way.
const PUSH: f64 = 0.55;
/// Near a diagonal it stays what it was.
const STAYS: f64 = 1.35;
/// Logical pixels a second, all the way, and where the stick begins to scroll.
const SCROLL: f64 = 1500.0;
const SCROLL_DEAD: f64 = 0.18;
/// Seconds between two letters that go, held.
const ERASE: f64 = 0.07;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Up,
    Down,
    Left,
    Right,
}

/// What a page is to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Said {
    /// The first press only shows where one is. Nothing moves.
    Here,
    /// On in a direction. `cross`: from the D-pad, which also changes a slider; the stick goes on to what
    /// lies beside it. `held`: it repeats.
    Go {
        way: Way,
        cross: bool,
        held: bool,
    },
    Yes,
    No,
    /// The tabs of the page, one on or back.
    Tab(i32),
    /// Those inside of it.
    Inner(i32),
    /// The yellow slab, wherever the frame is.
    Main,
    /// Menu: back where there is a way out, else the yellow slab.
    Menu,
    /// What the Tab key does.
    Next,
    /// The list one is in, or the largest one: logical pixels.
    Scroll(f32),
    /// While a text is typed: one letter less, and a space.
    Erase,
    Space,
}

impl Said {
    /// Does it: the toolkit, or what the page said it has ([`crate::place`]).
    pub fn tell(self, ui: &mut Ui) {
        let event = match self {
            Said::Here => return place::wake(ui),
            Said::Go { cross, .. } if !place::went(ui, cross) => return,
            Said::Go { way, held, .. } => {
                let (pad, key) = match way {
                    Way::Up => (Pad::Up, NamedKey::ArrowUp),
                    Way::Down => (Pad::Down, NamedKey::ArrowDown),
                    Way::Left => (Pad::Left, NamedKey::ArrowLeft),
                    Way::Right => (Pad::Right, NamedKey::ArrowRight),
                };
                if held { Event::Key(KeyPress { repeat: true, ..KeyPress::named(key) }) } else { Event::Pad(pad) }
            }
            Said::Yes => return place::press(ui),
            Said::No => Event::Pad(Pad::Back),
            Said::Next => Event::Pad(Pad::Next),
            Said::Scroll(by) => return ui.scroll_page(by),
            Said::Erase => Event::Key(KeyPress::named(NamedKey::Backspace)),
            Said::Space => Event::Text(" ".into()),
            Said::Tab(by) => return place::turn(false, by),
            Said::Inner(by) => return place::turn(true, by),
            Said::Main => return place::go(ui),
            Said::Menu => return place::menu(ui),
        };
        ui.event(event);
    }
}

#[derive(Default)]
pub(crate) struct Menu {
    pub said: Vec<Said>,
    /// The left stick and the right one are tried out on this page. Said anew in every frame.
    pub busy: [bool; 2],
    /// Somebody writes: X takes a letter away and Y is the space.
    pub typing: bool,
    /// Still down from something else: the mouse was used, or a match.
    wait: u32,
    asleep: bool,
    way: Option<Way>,
    /// Seconds until it repeats, and how often it did.
    again: f64,
    steps: i32,
    erases: f64,
}

impl Menu {
    /// The mouse was used, or a match: what is down now belongs to that.
    pub fn sleep(&mut self) {
        (self.asleep, self.way) = (true, None);
        self.said.clear();
    }

    /// From the mouse to the controller: the first press only shows where you are.
    pub fn wake(&mut self, stand: Stand) {
        self.sleep();
        (self.asleep, self.wait) = (false, stand.down);
        self.way = self.direction(stand.down, stand.left).map(|w| w.0);
        self.again = HOLD;
        self.said.push(Said::Here);
    }

    pub fn step(&mut self, stand: Stand, steps: &[Step], family: Family, dt: f64) {
        if std::mem::take(&mut self.asleep) {
            self.wait = stand.down;
        }
        let busy = std::mem::take(&mut self.busy);
        for step in steps {
            match step.what {
                // Held since before, and let go now.
                Did::Release(button) => self.wait &= !button.bit(),
                Did::Press(button) if self.wait & button.bit() == 0 => self.press(button, family),
                _ => {}
            }
        }
        let down = stand.down & !self.wait;
        let left = if busy[0] { [0.0; 2] } else { stand.left };
        self.directions(down, left, dt);
        if self.typing && down & Button::X.bit() != 0 {
            self.erases -= dt;
            if self.erases <= 0.0 {
                self.erases = ERASE;
                self.said.push(Said::Erase);
            }
        }
        let y = if busy[1] { 0.0 } else { stand.right[1] };
        let far = ((y.abs() - SCROLL_DEAD) / 0.74).clamp(0.0, 1.0);
        if far > 0.0 {
            self.said.push(Said::Scroll((y.signum() * far.powf(1.6) * SCROLL * dt) as f32));
        }
    }

    fn press(&mut self, button: Button, family: Family) {
        let said = match button {
            b if b == glyphs::yes(family) => Said::Yes,
            b if b == glyphs::no(family) => Said::No,
            Button::Lb => Said::Tab(-1),
            Button::Rb => Said::Tab(1),
            Button::Lt => Said::Inner(-1),
            Button::Rt => Said::Inner(1),
            Button::View => Said::Next,
            Button::X if self.typing => {
                self.erases = HOLD;
                Said::Erase
            }
            Button::Y if self.typing => Said::Space,
            Button::X => Said::Main,
            Button::Menu => Said::Menu,
            _ => return,
        };
        self.said.push(said);
    }

    fn directions(&mut self, down: u32, left: [f64; 2], dt: f64) {
        let found = self.direction(down, left);
        if found.map(|f| f.0) != self.way {
            self.way = found.map(|f| f.0);
            (self.steps, self.again) = (0, HOLD);
            if let Some((way, cross)) = found {
                self.said.push(Said::Go { way, cross, held: false });
            }
        } else if let Some((way, cross)) = found {
            self.again -= dt;
            while self.again <= 0.0 {
                self.steps += 1;
                self.again += (FIRST * QUICKER.powi(self.steps)).max(FAST);
                self.said.push(Said::Go { way, cross, held: true });
            }
        }
    }

    /// Which way, and whether the cross says so.
    fn direction(&self, down: u32, [x, y]: [f64; 2]) -> Option<(Way, bool)> {
        for (way, button) in
            [(Way::Up, Button::Up), (Way::Down, Button::Down), (Way::Left, Button::Left), (Way::Right, Button::Right)]
        {
            if down & button.bit() != 0 {
                return Some((way, true));
            }
        }
        if x.hypot(y) < if self.way.is_some() { PUSH * 0.7 } else { PUSH } {
            return None;
        }
        let stays = |yes: bool| if yes { STAYS } else { 1.0 };
        let flat = x.abs() * stays(matches!(self.way, Some(Way::Left | Way::Right)))
            > y.abs() * stays(matches!(self.way, Some(Way::Up | Way::Down)));
        let way = match (flat, x < 0.0, y < 0.0) {
            (true, true, _) => Way::Left,
            (true, false, _) => Way::Right,
            (false, _, true) => Way::Up,
            (false, _, false) => Way::Down,
        };
        Some((way, false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_right_stick_scrolls_as_far_at_any_frame_rate() {
        for frames in [10, 60, 500] {
            let (mut menu, mut far) = (Menu::default(), 0.0);
            let stand = Stand { right: [0.0, 1.0], ..Stand::default() };
            for _ in 0..frames {
                menu.step(stand, &[], Family::Xbox, 1.0 / f64::from(frames));
                far += menu.said.drain(..).map(|m| if let Said::Scroll(by) = m { by } else { 0.0 }).sum::<f32>();
            }
            assert!((far - 1500.0).abs() < 1.0, "{frames} frames: {far}");
            // Let go of on another page, where nobody heard it: it stands still at once.
            menu.step(Stand::default(), &[], Family::Xbox, 0.01);
            assert!(menu.said.is_empty());
        }
    }
}
