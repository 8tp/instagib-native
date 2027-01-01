//! Controllers made of code, which SDL takes for real ones: for tests, walks and
//! pictures. They may be moved from any thread, from the moment they were heard
//! to be here ([`aim_pad::What::Here`]).

use aim_pad::{AXES, Axis, BUTTONS, Button, Id};
use std::ffi::{CString, c_char, c_int};

unsafe extern "C" {
    fn aim_pads_make(name: *const c_char, vendor: u16, product: u16, gyro: bool) -> u32;
    fn aim_pads_unmake(id: u32) -> bool;
    fn aim_pads_make_button(id: u32, button: c_int, down: bool) -> bool;
    fn aim_pads_make_axis(id: u32, axis: c_int, value: i16) -> bool;
    fn aim_pads_make_sensor(id: u32, gyro: bool, at: u64, v: *const f32) -> bool;
    fn aim_pads_made_shakes() -> u32;
}

/// One more controller. Only while SDL runs; None when it says no.
pub fn plug(name: &str, vendor: u16, product: u16, gyro: bool) -> Option<Id> {
    let name = CString::new(name).ok()?;
    let id = unsafe { aim_pads_make(name.as_ptr(), vendor, product, gyro) };
    (id != 0).then_some(Id(id))
}

pub fn unplug(pad: Id) -> bool {
    unsafe { aim_pads_unmake(pad.0) }
}

pub fn button(pad: Id, button: Button, down: bool) -> bool {
    let n = BUTTONS.iter().position(|b| *b == button).unwrap_or(0);
    unsafe { aim_pads_make_button(pad.0, n as c_int, down) }
}

/// Sticks from -1 to 1, triggers from 0 to 1.
pub fn axis(pad: Id, axis: Axis, value: f32) -> bool {
    let n = AXES.iter().position(|a| *a == axis).unwrap_or(0);
    let value = if n >= 4 { value * 2.0 - 1.0 } else { value }.clamp(-1.0, 1.0);
    let raw = if value < 0.0 { value * 32768.0 } else { value * 32767.0 };
    unsafe { aim_pads_make_axis(pad.0, n as c_int, raw.round() as i16) }
}

/// Radians in a second, metres in a second per second, and the controller's own clock in nanoseconds.
pub fn turned(pad: Id, at: u64, gyro: [f32; 3], tilt: [f32; 3]) -> bool {
    unsafe {
        aim_pads_make_sensor(pad.0, false, at, tilt.as_ptr()) && aim_pads_make_sensor(pad.0, true, at, gyro.as_ptr())
    }
}

/// How strongly the last one shakes: the heavy and the light motor, 0 to 1.
pub fn shakes() -> [f32; 2] {
    let both = unsafe { aim_pads_made_shakes() };
    [(both >> 16) as f32 / 65_535.0, (both & 0xffff) as f32 / 65_535.0]
}
