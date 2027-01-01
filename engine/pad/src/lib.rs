//! Controllers without the computer they are plugged into: what they can do,
//! and how a gyro becomes turns. `aim-sdl` reads the real ones.

pub mod gyro;

/// One controller, for as long as it stays connected.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Id(pub u32);

/// By place, not by print: `South` is A on one and a cross on the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Button {
    South,
    East,
    West,
    North,
    Select,
    Home,
    Start,
    LeftStick,
    RightStick,
    LeftShoulder,
    RightShoulder,
    Up,
    Down,
    Left,
    Right,
    Misc,
    RightPaddle1,
    LeftPaddle1,
    RightPaddle2,
    LeftPaddle2,
    Touchpad,
    /// Another one without a place of its own: C on a Switch 2 controller.
    Misc2,
}

/// In SDL's order.
pub const BUTTONS: [Button; 22] = {
    use Button::*;
    [
        South, East, West, North, Select, Home, Start, LeftStick, RightStick, LeftShoulder, RightShoulder, Up, Down,
        Left, Right, Misc, RightPaddle1, LeftPaddle1, RightPaddle2, LeftPaddle2, Touchpad,
        Misc2,
    ]
};

/// Sticks from -1 to 1, right and down positive; triggers from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis {
    LeftX,
    LeftY,
    RightX,
    RightY,
    LeftTrigger,
    RightTrigger,
}

/// In SDL's order.
pub const AXES: [Axis; 6] =
    [Axis::LeftX, Axis::LeftY, Axis::RightX, Axis::RightY, Axis::LeftTrigger, Axis::RightTrigger];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    Here,
    Gone,
    Button(Button, bool),
    Axis(Axis, f32),
    /// Radians in a second about x (to the right), y (up) and z (at the player).
    Gyro([f32; 3]),
    /// Metres in a second per second, the pull of the earth in it.
    Tilt([f32; 3]),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    /// Nanoseconds. For `Gyro` and `Tilt` the controller's own clock where it
    /// has one, else that of the thread that reads them.
    pub at: u64,
    pub pad: Id,
    pub what: What,
}
