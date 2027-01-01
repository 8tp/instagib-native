//! AMD Anti-Lag 2 through the driver's `amdxc64.dll`, which the driver has
//! already loaded when it supports it. The interface is from AMD's
//! MIT-licensed `ffx_antilag2_dx12.h`.

use core::ffi::{c_char, c_void};
use std::mem::{size_of, transmute};
use std::ptr::{null, null_mut};

use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
use windows_sys::core::GUID;

use super::{D3d12Device, Help, LowLatency};

const INTERFACE: GUID = GUID::from_u128(0x44085fbe_e839_40c5_bf38_0ebc5ab4d0a6);
const ON: u32 = 1;
const OFF: u32 = 2;

#[repr(C)]
struct State {
    size: u32,
    version: u32,
    mode: u32,
    control: *const c_char,
    control_length: u32,
    max_fps: u32,
}

const _: () = assert!(size_of::<State>() == 32);

#[repr(C)]
struct Methods {
    query_interface: *const c_void,
    add_ref: *const c_void,
    release: unsafe extern "system" fn(*mut Api) -> u32,
    update: unsafe extern "system" fn(*mut Api, *mut c_void) -> i32,
}

#[repr(C)]
struct Api {
    methods: *const Methods,
}

type Create = unsafe extern "C" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32;

pub(super) struct AntiLag2(*mut Api);

// SAFETY: used by one thread at a time, which is all AMD asks.
unsafe impl Send for AntiLag2 {}

impl AntiLag2 {
    pub fn load(device: D3d12Device) -> Option<AntiLag2> {
        // SAFETY: the export has the signature it is cast to; the object it
        // returns is owned by us and released on drop.
        unsafe {
            let library = GetModuleHandleA(c"amdxc64.dll".as_ptr().cast());
            if library.is_null() {
                return None;
            }
            let create: Create = transmute(GetProcAddress(library, c"AmdExtD3DCreateInterface".as_ptr().cast())?);
            let mut api = null_mut();
            if create(device.0, &INTERFACE, &mut api) != 0 || api.is_null() {
                return None;
            }
            let mut found = AntiLag2(api.cast());
            found.set(Help::Off, 0).then_some(found)
        }
    }

    fn update(&mut self, state: *mut State) -> i32 {
        // SAFETY: a live object; `state` is null or a live structure.
        unsafe { ((*(*self.0).methods).update)(self.0, state.cast()) }
    }
}

impl LowLatency for AntiLag2 {
    fn name(&self) -> &'static str {
        "AMD Anti-Lag 2"
    }

    fn set(&mut self, help: Help, max_fps: u32) -> bool {
        let mut state = State {
            size: size_of::<State>() as u32,
            version: 1,
            mode: if help == Help::Off { OFF } else { ON },
            control: null(),
            control_length: 0,
            max_fps,
        };
        self.update(&mut state) == 0
    }

    fn sleep(&mut self) {
        // A null state means "insert the delay now".
        self.update(null_mut());
    }
}

impl Drop for AntiLag2 {
    fn drop(&mut self) {
        // SAFETY: our own reference, released once.
        unsafe { ((*(*self.0).methods).release)(self.0) };
    }
}
