//! NVIDIA Reflex through the driver's own `nvapi64.dll`. Structures, ids and
//! versions are from NVIDIA's MIT-licensed NVAPI headers (R615).

use core::ffi::c_void;
use std::mem::{size_of, transmute};

use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

use super::{Answer, D3d12Device, Help, LowLatency, Marker};

const INITIALIZE: u32 = 0x0150_e828;
const SET_SLEEP_MODE: u32 = 0xac1c_a9e0;
const SLEEP: u32 = 0x852c_d1d2;
const SET_LATENCY_MARKER: u32 = 0xd998_4c05;
const GET_SLEEP_STATUS: u32 = 0xaef9_6ca1;
const OK: i32 = 0;

#[repr(C)]
struct SleepMode {
    version: u32,
    low_latency: u8,
    boost: u8,
    min_interval_us: u32,
    use_markers: u8,
    use_min_queue_time: u8,
    reserved: [u8; 30],
}

#[repr(C)]
struct MarkerParams {
    version: u32,
    frame: u64,
    marker: i32,
    reserved0: u64,
    reserved: [u8; 56],
}

#[repr(C)]
struct SleepStatus {
    version: u32,
    low_latency: u8,
    vrr: u8,
    forced_vsync: u8,
    interval_us: u32,
    game_sleeps: u8,
    straight_to_screen: u8,
    /// Frame generation, which we have none of.
    generation: [u8; 2],
    generation_us: u32,
    reserved: [u8; 114],
}

const _: () = assert!(size_of::<SleepMode>() == 44 && size_of::<MarkerParams>() == 88);
const _: () = assert!(size_of::<SleepStatus>() == 136);

/// Version 1 of a structure, as NVAPI counts it.
const fn version<T>() -> u32 {
    size_of::<T>() as u32 | 1 << 16
}

type Query = unsafe extern "C" fn(u32) -> *mut c_void;
type Initialize = unsafe extern "C" fn() -> i32;
type SetSleepMode = unsafe extern "C" fn(*mut c_void, *mut SleepMode) -> i32;
type Sleep = unsafe extern "C" fn(*mut c_void) -> i32;
type SetMarker = unsafe extern "C" fn(*mut c_void, *mut MarkerParams) -> i32;
type GetSleepStatus = unsafe extern "C" fn(*mut c_void, *mut SleepStatus) -> i32;

pub(super) struct Reflex {
    device: D3d12Device,
    set_sleep_mode: SetSleepMode,
    sleep: Sleep,
    set_marker: SetMarker,
    get_sleep_status: GetSleepStatus,
}

impl Reflex {
    pub fn load(device: D3d12Device) -> Option<Reflex> {
        let name: Vec<u16> = "nvapi64.dll\0".encode_utf16().collect();
        // SAFETY: the ids belong to the signatures they are cast to, and each
        // pointer is checked before use. NVIDIA asks apps to never unload the
        // library, so the pointers stay good.
        unsafe {
            let library = LoadLibraryW(name.as_ptr());
            if library.is_null() {
                return None;
            }
            let query: Query = transmute(GetProcAddress(library, c"nvapi_QueryInterface".as_ptr().cast())?);
            let find = |id| Some(query(id)).filter(|p| !p.is_null());
            let initialize: Initialize = transmute(find(INITIALIZE)?);
            let reflex = Reflex {
                device,
                set_sleep_mode: transmute::<*mut c_void, SetSleepMode>(find(SET_SLEEP_MODE)?),
                sleep: transmute::<*mut c_void, Sleep>(find(SLEEP)?),
                set_marker: transmute::<*mut c_void, SetMarker>(find(SET_LATENCY_MARKER)?),
                get_sleep_status: transmute::<*mut c_void, GetSleepStatus>(find(GET_SLEEP_STATUS)?),
            };
            (initialize() == OK).then_some(reflex)
        }
    }
}

impl LowLatency for Reflex {
    fn name(&self) -> &'static str {
        "NVIDIA Reflex"
    }

    fn boosts(&self) -> bool {
        true
    }

    fn set(&mut self, help: Help, max_fps: u32) -> bool {
        let mut mode = SleepMode {
            version: version::<SleepMode>(),
            low_latency: (help != Help::Off) as u8,
            boost: (help == Help::Boost) as u8,
            min_interval_us: 1_000_000u32.checked_div(max_fps).unwrap_or(0),
            use_markers: 0,
            use_min_queue_time: 0,
            reserved: [0; 30],
        };
        // SAFETY: a live device and a structure of the version it states.
        unsafe { (self.set_sleep_mode)(self.device.0, &mut mode) == OK }
    }

    fn sleep(&mut self) {
        // SAFETY: a live device.
        unsafe { (self.sleep)(self.device.0) };
    }

    fn ask(&mut self) -> Option<Answer> {
        let mut status = SleepStatus {
            version: version::<SleepStatus>(),
            low_latency: 0,
            vrr: 0,
            forced_vsync: 0,
            interval_us: 0,
            game_sleeps: 0,
            straight_to_screen: 0,
            generation: [0; 2],
            generation_us: 0,
            reserved: [0; 114],
        };
        // SAFETY: as in `set`.
        let answered = unsafe { (self.get_sleep_status)(self.device.0, &mut status) == OK };
        answered.then_some(Answer {
            on: status.low_latency != 0,
            waits: status.game_sleeps != 0,
            interval_us: status.interval_us,
            straight_to_screen: status.straight_to_screen != 0,
            vrr: status.vrr != 0,
            forced_vsync: status.forced_vsync != 0,
        })
    }

    fn mark(&mut self, frame: u64, marker: Marker) {
        let mut params = MarkerParams {
            version: version::<MarkerParams>(),
            frame,
            marker: marker as i32,
            reserved0: 0,
            reserved: [0; 56],
        };
        // SAFETY: as in `set`.
        unsafe { (self.set_marker)(self.device.0, &mut params) };
    }
}
