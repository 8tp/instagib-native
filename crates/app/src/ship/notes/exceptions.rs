//! A crash outside our own code, as in a graphics driver.

use std::ffi::c_void;
use std::io::Write;
use std::ptr::{null, null_mut};

use windows_sys::Win32::System::Diagnostics::Debug::{
    EXCEPTION_POINTERS, RtlCaptureStackBackTrace, SetUnhandledExceptionFilter,
};
use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW,
    GetModuleHandleExW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::ClipCursor;

use super::{name, now, ready};

pub fn watch() {
    // SAFETY: the filter has the right type and lives as long as the program.
    unsafe { SetUnhandledExceptionFilter(Some(on_exception)) };
}

/// Lets go of it from any thread, as the last thing before the end: Windows keeps it where it was held.
pub fn free_pointer() {
    // SAFETY: null means the whole desktop.
    unsafe { ClipCursor(null()) };
}

unsafe extern "system" fn on_exception(info: *const EXCEPTION_POINTERS) -> i32 {
    free_pointer();
    // SAFETY: Windows hands over a record that is valid during the call.
    let record = unsafe { info.as_ref().and_then(|i| i.ExceptionRecord.as_ref()) };
    if let (Some(record), Some(ready)) = (record, ready()) {
        let _ = std::fs::create_dir_all(&ready.folder);
        if let Ok(mut file) = std::fs::File::create(ready.folder.join(name(now()))) {
            let _ = file.write_all(ready.head.as_bytes());
            let _ = write!(file, "exception {:#010x} in ", record.ExceptionCode as u32);
            let _ = writeln!(file, "{}\n", place(record.ExceptionAddress));
            for frame in frames() {
                let _ = writeln!(file, "{frame}");
            }
        }
    }
    // Let Windows do what it does with a crash.
    0
}

/// How the program came here. In a crash Windows stands between this and what crashed.
pub fn frames() -> Vec<String> {
    let mut frames = [null_mut(); 62];
    // SAFETY: the buffer is as long as said.
    let deep = unsafe { RtlCaptureStackBackTrace(0, frames.len() as u32, frames.as_mut_ptr(), null_mut()) };
    frames.into_iter().take(usize::from(deep)).map(place).collect()
}

/// `nvwgf2umx.dll+0x1a2b`: the same for everybody with the same version of it.
fn place(at: *mut c_void) -> String {
    let mut library = null_mut();
    let mut path = [0u16; 512];
    let flags = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
    // SAFETY: with these flags the "name" is an address, and any will do. The buffer is as long as said.
    let long = unsafe {
        let found = GetModuleHandleExW(flags, at.cast(), &mut library) != 0;
        if found { GetModuleFileNameW(library, path.as_mut_ptr(), path.len() as u32) } else { 0 }
    };
    let path = String::from_utf16_lossy(&path[..long as usize]);
    match path.rsplit('\\').next().filter(|name| !name.is_empty()) {
        Some(name) => format!("{name}+{:#x}", at as usize - library as usize),
        None => format!("{:#x}", at as usize),
    }
}
