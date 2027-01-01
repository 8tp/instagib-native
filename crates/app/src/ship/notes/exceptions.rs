//! A crash outside our own code, as in a graphics driver. Whoever crashed, or another thread, may hold the lock
//! of the memory or of the libraries for good. So nothing here asks for either: what it needs was made before,
//! the lines that count come first, and a thread that only waits ends the program should the rest hang.

use std::ffi::c_void;
use std::fs::OpenOptions;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::IntoRawHandle;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, UNICODE_STRING};
use windows_sys::Win32::System::Diagnostics::Debug::{
    EXCEPTION_POINTERS, IsDebuggerPresent, RtlCaptureStackBackTrace, SetUnhandledExceptionFilter,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, GetCurrentProcess, SetEvent, Sleep, TerminateProcess, WaitForSingleObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::ClipCursor;

use super::line::Line;
use super::{Ready, file_name, libraries, now, ready};

/// Milliseconds after which it ends without the rest of the text, and then without what Windows does with a
/// crash: as long as it is there the player can't start the game again.
const PATIENCE: u32 = 5_000;
const WINDOWS_PATIENCE: u32 = if cfg!(test) { 2_000 } else { 20_000 };

/// Numbers of the system's that live as long as the program.
struct Prepared {
    /// The folder of the notes, open. A path would have to be translated, which takes memory.
    folder: isize,
    begun: isize,
    written: isize,
}

static PREPARED: OnceLock<Prepared> = OnceLock::new();
static CODE: AtomicU32 = AtomicU32::new(1);
/// The thread that ends the program is there. Its start takes memory, which a crash may have locked.
static WAITS: AtomicBool = AtomicBool::new(false);

pub fn watch(folder: &Path) {
    // SAFETY: plain calls without a name; the filter has the right type and lives as long as the program.
    unsafe {
        let event = || CreateEventW(null(), 1, 0, null()) as isize;
        let prepared = Prepared { folder: open(folder).unwrap_or_default(), begun: event(), written: event() };
        if PREPARED.set(prepared).is_err() {
            return;
        }
        SetUnhandledExceptionFilter(Some(on_exception));
    }
    if std::thread::Builder::new().name("last".into()).spawn(wait_for_the_end).is_ok() {
        while !WAITS.load(Ordering::Acquire) {
            std::thread::yield_now();
        }
    }
}

fn open(folder: &Path) -> std::io::Result<isize> {
    std::fs::create_dir_all(folder)?;
    // To add files and to wait for it, FILE_ADD_FILE and SYNCHRONIZE; FILE_FLAG_BACKUP_SEMANTICS, for a folder.
    let file = OpenOptions::new().access_mode(0x2 | 0x10_0000).share_mode(7).custom_flags(0x0200_0000).open(folder)?;
    Ok(file.into_raw_handle() as isize)
}

fn wait_for_the_end() {
    WAITS.store(true, Ordering::Release);
    let Some(prepared) = PREPARED.get() else { return };
    // SAFETY: both events live as long as the program, which this ends.
    unsafe {
        if WaitForSingleObject(prepared.begun as HANDLE, u32::MAX) != 0 {
            return;
        }
        if WaitForSingleObject(prepared.written as HANDLE, PATIENCE) == 0 {
            Sleep(WINDOWS_PATIENCE);
        }
        if IsDebuggerPresent() == 0 {
            TerminateProcess(GetCurrentProcess(), CODE.load(Ordering::Relaxed));
        }
    }
}

/// Lets go of it from any thread, as the last thing before the end: Windows keeps it where it was held.
pub fn free_pointer() {
    // SAFETY: null means the whole desktop.
    unsafe { ClipCursor(null()) };
}

/// It ends soon, whatever hangs until then.
pub fn hurry() {
    if let Some(prepared) = PREPARED.get() {
        // SAFETY: an event of ours.
        unsafe { SetEvent(prepared.begun as HANDLE) };
    }
}

unsafe extern "system" fn on_exception(info: *const EXCEPTION_POINTERS) -> i32 {
    // SAFETY: Windows hands over a record that is valid during the call.
    let record = unsafe { info.as_ref().and_then(|i| i.ExceptionRecord.as_ref()) };
    if let (Some(record), Some(prepared)) = (record, PREPARED.get()) {
        let code = record.ExceptionCode as u32;
        CODE.store(code, Ordering::Relaxed);
        // SAFETY: an event of ours.
        unsafe { SetEvent(prepared.begun as HANDLE) };
        if let Some(ready) = ready() {
            write(prepared, ready, code, record.ExceptionAddress);
        }
        free_pointer();
        // SAFETY: as above.
        unsafe { SetEvent(prepared.written as HANDLE) };
    }
    // Let Windows do what it does with a crash.
    0
}

fn write(prepared: &Prepared, ready: &Ready, code: u32, at: *mut c_void) {
    let Some(file) = create(prepared.folder as HANDLE, file_name(now()).get()) else { return };
    let say = |bytes: &[u8]| {
        let mut done = 0;
        // SAFETY: the file is ours, and the bytes are as many as said.
        unsafe { WriteFile(file, bytes.as_ptr(), bytes.len() as u32, &mut done, null_mut()) };
    };
    say(ready.head.as_bytes());
    let mut line = Line::new();
    line.put(b"exception 0x").number(code.into(), 16, 8).put(b" in ");
    say(libraries::place(&mut line, at).put(b"\n\n").get());
    // From here on it may hang: Windows looks up how each function keeps its stack.
    let (frames, deep) = stack();
    for frame in &frames[..deep] {
        say(libraries::place(&mut Line::new(), *frame).put(b"\n").get());
    }
    // SAFETY: opened above.
    unsafe { CloseHandle(file) };
}

/// How the program came here. In a crash Windows stands between this and what crashed.
pub fn stack() -> ([*mut c_void; 62], usize) {
    let mut frames = [null_mut(); 62];
    // SAFETY: the buffer is as long as said.
    let deep = unsafe { RtlCaptureStackBackTrace(0, frames.len() as u32, frames.as_mut_ptr(), null_mut()) };
    (frames, deep.into())
}

#[repr(C)]
struct Attributes {
    length: u32,
    folder: HANDLE,
    name: *const UNICODE_STRING,
    attributes: u32,
    security: *const c_void,
    quality: *const c_void,
}

#[link(name = "ntdll")]
unsafe extern "system" {
    /// What `CreateFileW` comes to in the end, and this one takes no memory on the way.
    fn NtCreateFile(
        file: *mut HANDLE,
        access: u32,
        attributes: *const Attributes,
        status: *mut [usize; 2],
        size: *const i64,
        kind: u32,
        share: u32,
        how: u32,
        options: u32,
        more: *const c_void,
        more_length: u32,
    ) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn WriteFile(file: HANDLE, bytes: *const u8, count: u32, done: *mut u32, overlapped: *mut c_void) -> i32;
}

/// A new file in that folder. `name` is plain letters.
fn create(folder: HANDLE, name: &[u8]) -> Option<HANDLE> {
    let mut wide = [0u16; 64];
    wide.iter_mut().zip(name).for_each(|(wide, byte)| *wide = u16::from(*byte));
    let long = (name.len().min(wide.len()) * 2) as u16;
    let name = UNICODE_STRING { Length: long, MaximumLength: long, Buffer: wide.as_mut_ptr() };
    let attributes = Attributes {
        length: size_of::<Attributes>() as u32,
        folder,
        name: &name,
        attributes: 0,
        security: null(),
        quality: null(),
    };
    let (mut file, mut status) = (null_mut(), [0; 2]);
    // To write and to wait, an ordinary file that is not there yet, where each call is done when it returns:
    // FILE_GENERIC_WRITE, FILE_ATTRIBUTE_NORMAL, FILE_CREATE, FILE_SYNCHRONOUS_IO_NONALERT and
    // FILE_NON_DIRECTORY_FILE.
    // SAFETY: everything pointed to outlives the call.
    let done =
        unsafe { NtCreateFile(&mut file, 0x12_0116, &attributes, &mut status, null(), 0x80, 1, 2, 0x60, null(), 0) };
    (done >= 0).then_some(file)
}
