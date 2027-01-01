//! Controllers, read through SDL 3: sticks, triggers, buttons, gyro, rumble.
//!
//! Everything of [`Pads`] happens on the thread that made it. [`made`] has
//! controllers made of code.

pub mod made;

use aim_pad::{AXES, BUTTONS, Event, Id, What};
use std::ffi::{CStr, c_char};
use std::marker::PhantomData;

#[repr(C)]
#[derive(Default)]
struct RawEvent {
    at: u64,
    pad: u32,
    kind: u8,
    which: u8,
    down: u8,
    spare: u8,
    v: [f32; 3],
    spare2: f32,
}

#[repr(C)]
struct RawAbout {
    name: [c_char; 64],
    vendor: u16,
    product: u16,
    has_gyro: u8,
    has_rumble: u8,
    wireless: u8,
    steam: u8,
    gyro_rate: f32,
}

unsafe extern "C" {
    fn aim_pads_start() -> bool;
    fn aim_pads_stop();
    fn aim_pads_error() -> *const c_char;
    fn aim_pads_now() -> u64;
    fn aim_pads_next(out: *mut RawEvent) -> bool;
    fn aim_pads_about(id: u32, out: *mut RawAbout) -> bool;
    fn aim_pads_sensors(id: u32, on: bool) -> bool;
    fn aim_pads_rumble(id: u32, low: u16, high: u16, ms: u32) -> bool;
}

#[derive(Clone, Debug, PartialEq)]
pub struct About {
    pub name: String,
    pub vendor: u16,
    pub product: u16,
    pub gyro: bool,
    pub rumble: bool,
    pub wireless: bool,
    /// It is the one Steam makes of a real one. Name and maker are the real one's.
    pub steam: bool,
    /// Reports of the gyro in a second, where it is known.
    pub gyro_rate: Option<f32>,
}

/// SDL, for the thread that asked first. There is one at a time.
pub struct Pads(PhantomData<*const ()>);

static TAKEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

impl Pads {
    pub fn new() -> Result<Pads, String> {
        use std::sync::atomic::Ordering::SeqCst;
        if TAKEN.swap(true, SeqCst) {
            return Err("controllers are read already".into());
        }
        if unsafe { aim_pads_start() } {
            return Ok(Pads(PhantomData));
        }
        let why = unsafe { CStr::from_ptr(aim_pads_error()) }.to_string_lossy().into_owned();
        TAKEN.store(false, SeqCst);
        Err(why)
    }

    pub fn now(&self) -> u64 {
        unsafe { aim_pads_now() }
    }

    /// The next thing that happened, or nothing. Does not wait.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Option<Event> {
        loop {
            let mut raw = RawEvent::default();
            if !unsafe { aim_pads_next(&mut raw) } {
                return None;
            }
            // A button that a newer SDL knows and this does not is passed by.
            if let Some(event) = read(&raw) {
                return Some(event);
            }
        }
    }

    pub fn about(&self, pad: Id) -> Option<About> {
        let mut raw: RawAbout = unsafe { std::mem::zeroed() };
        unsafe { aim_pads_about(pad.0, &mut raw) }.then(|| About {
            name: unsafe { CStr::from_ptr(raw.name.as_ptr()) }.to_string_lossy().into_owned(),
            vendor: raw.vendor,
            product: raw.product,
            gyro: raw.has_gyro != 0,
            rumble: raw.has_rumble != 0,
            wireless: raw.wireless != 0,
            steam: raw.steam != 0,
            gyro_rate: (raw.gyro_rate > 0.0).then_some(raw.gyro_rate),
        })
    }

    /// The sensors of a controller send only after this.
    pub fn sensors(&mut self, pad: Id, on: bool) -> bool {
        unsafe { aim_pads_sensors(pad.0, on) }
    }

    /// The heavy and the light motor, from 0 to 1.
    pub fn rumble(&mut self, pad: Id, heavy: f32, light: f32, long: std::time::Duration) -> bool {
        let part = |v: f32| (v.clamp(0.0, 1.0) * 65_535.0) as u16;
        unsafe { aim_pads_rumble(pad.0, part(heavy), part(light), long.as_millis().min(10_000) as u32) }
    }
}

impl Drop for Pads {
    fn drop(&mut self) {
        unsafe { aim_pads_stop() };
        TAKEN.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

fn read(raw: &RawEvent) -> Option<Event> {
    let which = raw.which as usize;
    let what = match raw.kind {
        1 => What::Here,
        2 => What::Gone,
        3 => What::Button(*BUTTONS.get(which)?, raw.down != 0),
        4 => What::Axis(*AXES.get(which)?, raw.v[0]),
        5 => What::Gyro(raw.v),
        6 => What::Tilt(raw.v),
        _ => return None,
    };
    Some(Event { at: raw.at, pad: Id(raw.pad), what })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether SDL starts at all on this system, twice, and leaves the
    /// thread's time alone while nothing is connected.
    #[test]
    fn it_starts_and_stops_and_starts() {
        for _ in 0..2 {
            let mut pads = Pads::new().unwrap();
            assert!(Pads::new().is_err(), "one at a time");
            let before = pads.now();
            while pads.next().is_some() {}
            std::thread::sleep(std::time::Duration::from_millis(5));
            assert!(pads.now() >= before + 4_000_000);
            assert_eq!(pads.about(Id(9999)), None);
            assert!(!pads.rumble(Id(9999), 1.0, 1.0, std::time::Duration::from_millis(10)));
        }
    }

    unsafe extern "C" {
        fn aim_pads_leaves_out(vendor: u16, product: u16) -> bool;
        fn aim_pads_behind_steam(out: *mut RawAbout) -> bool;
    }
    /// Steam's own, which on a Mac has the numbers of a wired Xbox 360 controller, and a DualSense
    /// Edge that Steam has taken.
    const STEAMS: [u16; 2] = if cfg!(target_os = "macos") { [0x045e, 0x028e] } else { [0x28de, 0x11ff] };
    const EDGE: [u16; 2] = [0x054c, 0x0df2];
    const IN_STEAM: &str = "AIM_SDL_IN_STEAM";

    /// Steam tells a program it starts, by its environment, to leave the real controllers out and
    /// to take Steam's. In a process of its own, for the environment.
    #[test]
    fn started_by_steam_a_controller_is_there_once_and_has_its_own_name() {
        let there = |[vendor, product]: [u16; 2]| !unsafe { aim_pads_leaves_out(vendor, product) };
        if std::env::var_os(IN_STEAM).is_some() {
            let _pads = Pads::new().unwrap();
            assert_eq!((there(STEAMS), there(EDGE), there([0x045e, 0x0b13])), (true, false, true));
            let mut raw: RawAbout = unsafe { std::mem::zeroed() };
            assert!(unsafe { aim_pads_behind_steam(&mut raw) });
            let name = unsafe { CStr::from_ptr(raw.name.as_ptr()) }.to_str().unwrap();
            assert_eq!((name, [raw.vendor, raw.product], raw.steam), ("DualSense Edge", EDGE, 1));
            return;
        }
        let file = std::env::temp_dir().join(format!("aim-sdl-{}.txt", std::process::id()));
        let said = "[slot 0]\nname=DualSense Edge\nVID=0x054c\nPID=0x0df2\ntype=ps5\nhandle=0x1234\n";
        std::fs::write(&file, said).unwrap();
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "tests::started_by_steam_a_controller_is_there_once_and_has_its_own_name"])
            .env(IN_STEAM, "1")
            .env("SDL_GAMECONTROLLER_ALLOW_STEAM_VIRTUAL_GAMEPAD", "1")
            .env("SDL_GAMECONTROLLER_IGNORE_DEVICES", "0x054c/0x0ce6,0x054c/0x0df2")
            .env("SteamVirtualGamepadInfo", &file)
            .output()
            .unwrap();
        std::fs::remove_file(&file).unwrap();
        assert!(child.status.success(), "{}", String::from_utf8_lossy(&child.stdout));
    }

    /// And without Steam the real ones are there, and Steam's is not.
    #[test]
    fn started_by_itself_only_the_real_controllers_are_there() {
        if std::env::var_os("SDL_GAMECONTROLLER_ALLOW_STEAM_VIRTUAL_GAMEPAD").is_some() {
            return;
        }
        assert!(unsafe { aim_pads_leaves_out(STEAMS[0], STEAMS[1]) });
        assert!(!unsafe { aim_pads_leaves_out(EDGE[0], EDGE[1]) });
    }

    /// What the way through SDL adds to a turn of the stick: a look every millisecond finds it
    /// after half of `apart` in the middle. For a person to read:
    /// `cargo test --tests -p aim-sdl -- --ignored --nocapture`
    #[test]
    #[ignore = "a measurement"]
    fn how_far_apart_two_looks_are() {
        let mut pads = Pads::new().unwrap();
        let (mut apart, mut takes) = (Vec::new(), Vec::new());
        let mut last = std::time::Instant::now();
        for _ in 0..4000 {
            std::thread::sleep(std::time::Duration::from_millis(1));
            let now = std::time::Instant::now();
            while pads.next().is_some() {}
            apart.push((now - last).as_micros());
            takes.push(now.elapsed().as_micros());
            last = now;
        }
        for (name, all) in [("apart", &mut apart), ("takes", &mut takes)] {
            all.sort_unstable();
            let at = |part: usize| all[all.len() * part / 1000];
            println!("{name}: middle {} us, 99 % {} us, 99.9 % {} us", at(500), at(990), at(999));
        }
    }
}
