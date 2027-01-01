//! What the window reports, in the interface's own words. winit's key events
//! cannot be made by hand, so everything past the main thread takes these:
//! a test plays the client with the same events a person does.

use aim_ui::input::{Code, Event, Key, KeyPress, Modifiers, MouseButton as Button, NamedKey};
use aim_ui::prelude::{Vec2, vec2};
use winit::event::{ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{Key as WinKey, ModifiersState, PhysicalKey};

/// Turns winit's events into ours. Lives on the main thread.
#[derive(Default)]
pub struct Translator {
    mods: Modifiers,
    /// Where the pointer was last.
    at: Option<Vec2>,
}

impl Translator {
    /// At most two: a key press, and the letters it typed.
    pub fn read(&mut self, event: &WindowEvent) -> [Option<Event>; 2] {
        let one = |e: Event| [Some(e), None];
        match event {
            WindowEvent::ModifiersChanged(mods) => {
                self.mods = modifiers(mods.state());
                [None, None]
            }
            WindowEvent::CursorMoved { position, .. } => {
                let at = vec2(position.x as f32, position.y as f32);
                self.at = Some(at);
                one(Event::PointerMoved(at))
            }
            // On Windows no more is said when it comes back to where it was, as after a window of the
            // system that was closed with a key. A new place follows at once.
            WindowEvent::CursorEntered { .. } if cfg!(windows) => [self.at.map(Event::PointerMoved), None],
            WindowEvent::CursorLeft { .. } => one(Event::PointerLeft),
            WindowEvent::MouseInput { state, button, .. } => {
                let button = self::button(*button);
                one(if state.is_pressed() { Event::PointerDown(button) } else { Event::PointerUp(button) })
            }
            // winit counts away from the player, the toolkit towards the end.
            WindowEvent::MouseWheel { delta, .. } => one(match delta {
                MouseScrollDelta::LineDelta(x, y) => Event::WheelLines(vec2(-x, -y)),
                MouseScrollDelta::PixelDelta(p) => Event::WheelPixels(vec2(-p.x as f32, -p.y as f32)),
            }),
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } => self.key(event),
            WindowEvent::Ime(Ime::Preedit(text, caret)) => one(Event::ImePreedit(text.clone(), *caret)),
            WindowEvent::Ime(Ime::Commit(text)) => one(Event::ImeCommit(text.clone())),
            // A composition the system gave up leaves no half-typed text.
            WindowEvent::Ime(Ime::Disabled) => one(Event::ImePreedit(String::new(), None)),
            WindowEvent::Focused(on) => {
                if !on {
                    self.mods = Modifiers::empty();
                }
                one(Event::WindowFocus(*on))
            }
            _ => [None, None],
        }
    }

    fn key(&self, event: &KeyEvent) -> [Option<Event>; 2] {
        let down = event.state == ElementState::Pressed;
        let press = KeyPress {
            code: code(event.physical_key),
            key: key(&event.logical_key),
            mods: self.mods,
            down,
            repeat: event.repeat,
        };
        let types = down && !press.command() && !self.mods.contains(Modifiers::CONTROL);
        let typed = event.text.as_ref().filter(|t| types && !t.chars().any(char::is_control));
        [Some(Event::Key(press)), typed.map(|t| Event::Text(t.to_string()))]
    }
}

fn button(button: MouseButton) -> Button {
    match button {
        MouseButton::Left => Button::Left,
        MouseButton::Right => Button::Right,
        MouseButton::Middle => Button::Middle,
        MouseButton::Back => Button::Other(4),
        MouseButton::Forward => Button::Other(5),
        MouseButton::Other(n) => Button::Other(n as u8),
    }
}

/// Both crates take the names from the same W3C lists.
fn code(key: PhysicalKey) -> Code {
    let PhysicalKey::Code(code) = key else { return Code::Unidentified };
    let name = format!("{code:?}").replace("Super", "Meta");
    name.parse().unwrap_or(Code::Unidentified)
}

fn key(key: &WinKey) -> Key {
    match key {
        WinKey::Character(c) => Key::Character(c.to_string()),
        WinKey::Named(winit::keyboard::NamedKey::Space) => Key::Character(" ".into()),
        WinKey::Named(name) => {
            let name = format!("{name:?}").replace("Super", "Meta");
            Key::Named(name.parse().unwrap_or(NamedKey::Unidentified))
        }
        _ => Key::Named(NamedKey::Unidentified),
    }
}

fn modifiers(state: ModifiersState) -> Modifiers {
    let mut to = Modifiers::empty();
    to.set(Modifiers::SHIFT, state.shift_key());
    to.set(Modifiers::CONTROL, state.control_key());
    to.set(Modifiers::ALT, state.alt_key());
    to.set(Modifiers::META, state.super_key());
    to
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::keyboard::KeyCode;

    #[test]
    fn keys_keep_their_names() {
        for (from, to) in [
            (KeyCode::KeyR, Code::KeyR),
            (KeyCode::Escape, Code::Escape),
            (KeyCode::SuperLeft, Code::MetaLeft),
            (KeyCode::NumpadEnter, Code::NumpadEnter),
            (KeyCode::IntlRo, Code::IntlRo),
            (KeyCode::Slash, Code::Slash),
        ] {
            assert_eq!(code(PhysicalKey::Code(from)), to);
        }
        assert_eq!(key(&WinKey::Named(winit::keyboard::NamedKey::ArrowLeft)), Key::Named(NamedKey::ArrowLeft));
        assert_eq!(key(&WinKey::Character("ろ".into())), Key::Character("ろ".into()));
    }

    #[test]
    fn a_pointer_that_comes_back_without_moving_is_where_it_was() {
        let mut t = Translator::default();
        let device_id = winit::event::DeviceId::dummy();
        let entered = WindowEvent::CursorEntered { device_id };
        assert_eq!(t.read(&entered), [None, None]);
        let at = Some(Event::PointerMoved(vec2(12.0, 34.0)));
        assert_eq!(t.read(&WindowEvent::CursorMoved { device_id, position: (12.0, 34.0).into() }), [at.clone(), None]);
        assert_eq!(t.read(&WindowEvent::CursorLeft { device_id }), [Some(Event::PointerLeft), None]);
        assert_eq!(t.read(&entered), [at.filter(|_| cfg!(windows)), None]);
    }

    #[test]
    fn a_composition_reaches_the_text_field_whole() {
        let mut t = Translator::default();
        let ime = |i: Ime| WindowEvent::Ime(i);
        let read = [
            t.read(&ime(Ime::Enabled)),
            t.read(&ime(Ime::Preedit("にほ".into(), Some((3, 6))))),
            t.read(&ime(Ime::Preedit(String::new(), None))),
            t.read(&ime(Ime::Commit("日本".into()))),
            t.read(&ime(Ime::Disabled)),
        ];
        let events: Vec<Event> = read.into_iter().flatten().flatten().collect();
        assert_eq!(
            events,
            [
                Event::ImePreedit("にほ".into(), Some((3, 6))),
                Event::ImePreedit(String::new(), None),
                Event::ImeCommit("日本".into()),
                Event::ImePreedit(String::new(), None),
            ]
        );
    }
}
