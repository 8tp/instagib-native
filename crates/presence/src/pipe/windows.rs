use std::fs::{File, OpenOptions};
use std::io::{self, ErrorKind};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{ERROR_IO_INCOMPLETE, ERROR_IO_PENDING, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_OVERLAPPED, ReadFile, SECURITY_IDENTIFICATION, WriteFile};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects, WaitForSingleObject};

use super::{NAME, PIECE, millis};

pub struct Bell(Arc<OwnedHandle>);
pub struct Alarm(Arc<OwnedHandle>);

pub fn alarm() -> io::Result<(Bell, Alarm)> {
    let event = Arc::new(event(false)?);
    Ok((Bell(event.clone()), Alarm(event)))
}

/// `stays`: it is on until somebody turns it off, and not only for the first who waits.
fn event(stays: bool) -> io::Result<OwnedHandle> {
    // SAFETY: no name and no attributes. The handle is ours alone when it is one.
    unsafe {
        let event = CreateEventW(null(), stays.into(), 0, null());
        if event.is_null() { Err(io::Error::last_os_error()) } else { Ok(OwnedHandle::from_raw_handle(event)) }
    }
}

impl Bell {
    pub fn ring(&self) {
        // SAFETY: the event lives as long as we do.
        unsafe { SetEvent(self.0.as_raw_handle()) };
    }
}

impl Alarm {
    /// Sleeps until the bell rings, the line has something to say or is gone, or `until`.
    pub fn wait(&self, line: Option<&Line>, until: Option<Instant>) {
        let bell = self.0.as_raw_handle();
        let on: [HANDLE; 2] = [bell, line.map_or(bell, |l| l.came.as_raw_handle())];
        let count = if line.is_some() { 2 } else { 1 };
        // SAFETY: both are live, and `count` is not more than there are. -1 is INFINITE.
        unsafe { WaitForMultipleObjects(count, on.as_ptr(), 0, millis(until) as u32) };
    }
}

/// What the system writes into while we do other things. Only touched through the pointer.
struct Reading {
    state: OVERLAPPED,
    piece: [u8; PIECE],
}

pub struct Line {
    pipe: File,
    /// On when `reading` is done.
    came: OwnedHandle,
    reading: *mut Reading,
    /// A reading is under way. One that could not begin never ends, so nobody may wait for it.
    begun: bool,
}

impl Line {
    pub fn open(path: &Path) -> io::Result<Line> {
        // Reading and writing at the same time needs an overlapped handle. Whoever owns the pipe
        // may learn who we are, and not act as us.
        let pipe = OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(0)
            .custom_flags(FILE_FLAG_OVERLAPPED)
            .security_qos_flags(SECURITY_IDENTIFICATION)
            .open(path)?;
        let came = event(true)?;
        let state = OVERLAPPED { hEvent: came.as_raw_handle(), ..OVERLAPPED::default() };
        let reading = Box::new(Reading { state, piece: [0; PIECE] });
        let mut line = Line { pipe, came, reading: Box::into_raw(reading), begun: false };
        line.begin()?;
        Ok(line)
    }

    /// Ask for the next piece. It comes when it comes.
    fn begin(&mut self) -> io::Result<()> {
        // SAFETY: `reading` lives until `drop`, which ends this first. No reading is under way.
        let done = unsafe {
            let (piece, state) = (&raw mut (*self.reading).piece, &raw mut (*self.reading).state);
            ReadFile(self.pipe.as_raw_handle(), piece.cast(), PIECE as u32, null_mut(), state)
        };
        started(done)?;
        self.begun = true;
        Ok(())
    }

    /// Adds what has come. 0 when nothing has.
    pub fn read(&mut self, into: &mut Vec<u8>) -> io::Result<usize> {
        let mut n = 0;
        // SAFETY: `state` belongs to a reading on this handle.
        if unsafe { GetOverlappedResult(self.pipe.as_raw_handle(), &raw const (*self.reading).state, &mut n, 0) } == 0 {
            let why = io::Error::last_os_error();
            if why.raw_os_error() == Some(ERROR_IO_INCOMPLETE as i32) {
                return Ok(0);
            }
            self.begun = false;
            return Err(why);
        }
        self.begun = false;
        // SAFETY: that reading is over, so nobody else writes there.
        let piece = unsafe { &(*self.reading).piece };
        into.extend_from_slice(&piece[..n as usize]);
        self.begin()?;
        Ok(n as usize)
    }

    /// An error when the other side has not made room for all of it in time.
    pub fn write(&mut self, bytes: &[u8], patience: Duration) -> io::Result<()> {
        let (pipe, sent) = (self.pipe.as_raw_handle(), event(true)?);
        let mut state = OVERLAPPED { hEvent: sent.as_raw_handle(), ..OVERLAPPED::default() };
        // SAFETY: `bytes`, `state` and `sent` live until the writing is over: it is either done,
        // or taken back and then waited for.
        unsafe {
            started(WriteFile(pipe, bytes.as_ptr(), bytes.len() as u32, null_mut(), &mut state))?;
            let in_time = WaitForSingleObject(sent.as_raw_handle(), millis(Some(Instant::now() + patience)) as u32);
            if in_time != WAIT_OBJECT_0 {
                CancelIoEx(pipe, &state);
            }
            let mut n = 0;
            if GetOverlappedResult(pipe, &state, &mut n, 1) == 0 {
                return Err(io::Error::last_os_error());
            }
            if n as usize == bytes.len() { Ok(()) } else { Err(ErrorKind::TimedOut.into()) }
        }
    }
}

/// Not being done yet is no error.
fn started(done: i32) -> io::Result<()> {
    let why = io::Error::last_os_error();
    if done != 0 || why.raw_os_error() == Some(ERROR_IO_PENDING as i32) { Ok(()) } else { Err(why) }
}

impl Drop for Line {
    fn drop(&mut self) {
        let mut n = 0;
        // SAFETY: the system still writes there, so the reading is taken back and waited for
        // before its memory goes. It came out of a box in `open`.
        unsafe {
            if self.begun {
                let state = &raw const (*self.reading).state;
                CancelIoEx(self.pipe.as_raw_handle(), state);
                GetOverlappedResult(self.pipe.as_raw_handle(), state, &mut n, 1);
            }
            drop(Box::from_raw(self.reading));
        }
    }
}

pub fn places() -> Vec<PathBuf> {
    (0..10).map(|n| format!(r"\\?\pipe\{NAME}{n}").into()).collect()
}
