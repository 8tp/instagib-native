//! What the app tells the UI, and what the UI tells the app.

use crate::geom::{Rect, Vec2};
pub use keyboard_types::{Code, Key, Modifiers, NamedKey};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    /// Back, forward and beyond, by the OS number.
    Other(u8),
}

/// Directions and buttons of a gamepad, already repeated by the app while held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pad {
    Up,
    Down,
    Left,
    Right,
    Next,
    Previous,
    Accept,
    Back,
}

/// One input event. Positions are device pixels of the window.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    PointerMoved(Vec2),
    PointerLeft,
    PointerDown(MouseButton),
    PointerUp(MouseButton),
    /// Wheel notches: 1.0 is one click of a mouse wheel, positive scrolls towards the end.
    WheelLines(Vec2),
    /// Exact distances in device pixels, from a touchpad. The OS adds its own inertia.
    WheelPixels(Vec2),
    Key(KeyPress),
    /// Text typed without an input method, already composed by the keyboard layout.
    Text(String),
    /// Text an input method is still editing, with the caret as byte offsets into it.
    ImePreedit(String, Option<(usize, usize)>),
    ImeCommit(String),
    Pad(Pad),
    /// The window gained or lost the keyboard.
    WindowFocus(bool),
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeyPress {
    /// The physical key, for binds.
    pub code: Code,
    /// What it means in the current keyboard layout, for shortcuts.
    pub key: Key,
    pub mods: Modifiers,
    pub down: bool,
    pub repeat: bool,
}

impl KeyPress {
    pub fn named(key: NamedKey) -> KeyPress {
        KeyPress {
            code: Code::Unidentified,
            key: Key::Named(key),
            mods: Modifiers::empty(),
            down: true,
            repeat: false,
        }
    }
    pub fn is(&self, key: NamedKey) -> bool {
        self.key == Key::Named(key)
    }
    /// Nothing but a key that changes others.
    pub fn is_modifier(&self) -> bool {
        use NamedKey::*;
        [Shift, Control, Alt, AltGraph, Meta, CapsLock]
            .iter()
            .any(|k| self.is(*k))
    }
    /// Ctrl, or Command on a Mac.
    pub fn command(&self) -> bool {
        self.mods.contains(if cfg!(target_os = "macos") {
            Modifiers::META
        } else {
            Modifiers::CONTROL
        })
    }
    /// Moves by word: Ctrl, or Option on a Mac.
    pub(crate) fn by_word(&self) -> bool {
        self.mods.contains(if cfg!(target_os = "macos") {
            Modifiers::ALT
        } else {
            Modifiers::CONTROL
        })
    }
    pub fn shift(&self) -> bool {
        self.mods.contains(Modifiers::SHIFT)
    }
    pub fn letter(&self, c: &str) -> bool {
        matches!(&self.key, Key::Character(k) if k.eq_ignore_ascii_case(c))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cursor {
    #[default]
    Arrow,
    Hand,
    Text,
    /// Dragging sideways: sliders and column edges.
    ResizeX,
    Forbidden,
}

/// Menu sounds for the app to play, named as in design/tokens.json.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// The keyboard or gamepad moved the focus. Never for the mouse.
    Move,
    Tab,
    Select,
    Off,
    Back,
    Start,
    /// A disabled or locked thing was pressed.
    Deny,
    Type,
    /// A setting was saved.
    Saved,
}

/// What the app should do after a frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Output {
    pub cursor: Cursor,
    /// Set while a text field has the keyboard: turn the input method on and put its window
    /// next to this rectangle (device pixels).
    pub ime: Option<Rect>,
    pub cue: Option<Cue>,
}

/// The system clipboard. The app supplies it; tests use `MemoryClipboard`.
pub trait Clipboard {
    fn get(&mut self) -> Option<String>;
    /// False: the system did not take it, and what was there before still is.
    fn set(&mut self, text: String) -> bool;
    /// A PNG, for programs that take pictures.
    fn set_picture(&mut self, png: Vec<u8>);
    /// Whether the last picture is there. `None` while it is not known, and without one.
    fn picture_is_there(&mut self) -> Option<bool>;
}

#[derive(Default)]
pub struct MemoryClipboard {
    text: String,
    picture: bool,
}

impl Clipboard for MemoryClipboard {
    fn get(&mut self) -> Option<String> {
        Some(self.text.clone())
    }
    fn set(&mut self, text: String) -> bool {
        self.text = text;
        true
    }
    fn set_picture(&mut self, _: Vec<u8>) {
        self.picture = true;
    }
    fn picture_is_there(&mut self) -> Option<bool> {
        std::mem::take(&mut self.picture).then_some(true)
    }
}
