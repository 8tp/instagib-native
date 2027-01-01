//! Raw Input on a thread of its own, read in batches.
//!
//! The thread sleeps until raw input is queued, then takes everything with
//! `GetRawInputBuffer`. Windows stamps nothing. A report read as it comes gets
//! the time of the read; of several that waited for a late wake, each is
//! given the least age it can have (`batch::Stamps`). How late the last of
//! them was read, nobody can tell.
//!
//! In [`Mode::Point`] it asks where the pointer is with every read. Windows moves the pointer and queues
//! the report one after the other, so a very quick read may be told the place before: a click asks again
//! for a moment (`SURE`), and once the mouse is still the place is looked at once more (`STILL_MS`).

#[cfg(not(target_pointer_width = "64"))]
compile_error!("GetRawInputBuffer lays its structs out differently under WOW64; build for 64-bit");

use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver as Inbox, SyncSender, sync_channel};
use std::thread::JoinHandle;
use std::time::Duration;

use aim_rt::clock::now_ns;
use aim_rt::thread::{Role, prioritize};
use raw_window_handle::RawWindowHandle;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, POINT, WAIT_TIMEOUT};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent};
use windows_sys::Win32::UI::Input::{
    GetRawInputBuffer, MOUSE_MOVE_ABSOLUTE, MOUSE_VIRTUAL_DESKTOP, RAWINPUT, RAWINPUTDEVICE,
    RAWINPUTHEADER, RAWMOUSE, RIDEV_NOLEGACY, RIDEV_REMOVE, RIM_TYPEMOUSE, RegisterRawInputDevices,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GA_ROOT, GetAncestor, GetCursorPos,
    GetQueueStatus, GetSystemMetrics, HWND_MESSAGE, MSG, MsgWaitForMultipleObjects, PM_NOREMOVE, PM_REMOVE,
    PeekMessageW, QS_ALLINPUT, QS_RAWINPUT, RI_MOUSE_BUTTON_4_DOWN, RI_MOUSE_BUTTON_4_UP,
    RI_MOUSE_BUTTON_5_DOWN, RI_MOUSE_BUTTON_5_UP, RI_MOUSE_LEFT_BUTTON_DOWN,
    RI_MOUSE_LEFT_BUTTON_UP, RI_MOUSE_MIDDLE_BUTTON_DOWN, RI_MOUSE_MIDDLE_BUTTON_UP,
    RI_MOUSE_RIGHT_BUTTON_DOWN, RI_MOUSE_RIGHT_BUTTON_UP, RI_MOUSE_WHEEL, RegisterClassW,
    SM_CXSCREEN, SM_CXVIRTUALSCREEN, SM_CYSCREEN, SM_CYVIRTUALSCREEN, SM_SWAPBUTTON, WM_INPUT,
    WNDCLASSW, WindowFromPoint,
};

use super::{Capture, InputError, Mode};
use crate::batch::{MOST, Queue, Stamps, take_all, whose};
use crate::pointer::Trail;
use crate::queue::Sender;

/// A wait this long means that the queue was empty when it began.
const FASTEST_REPORT: u64 = 125_000;
/// Room for `MOST` mouse reports of 48 bytes.
const BUFFER_WORDS: usize = MOST * 6;
/// A report this old when it is read says that the thread woke late.
const LATE: u64 = 500_000;
const WHEEL_NOTCH: f64 = 120.0;
/// So long a click that came with a movement waits for the pointer to have it too.
const SURE: u64 = 60_000;
/// Silence after which the place is looked at once more, in milliseconds.
const STILL_MS: u32 = 1;
const ALL_DOWN: u32 = RI_MOUSE_LEFT_BUTTON_DOWN
    | RI_MOUSE_MIDDLE_BUTTON_DOWN
    | RI_MOUSE_RIGHT_BUTTON_DOWN
    | RI_MOUSE_BUTTON_4_DOWN
    | RI_MOUSE_BUTTON_5_DOWN;

const BUTTONS: [(u32, u32); 5] = [
    (RI_MOUSE_LEFT_BUTTON_DOWN, RI_MOUSE_LEFT_BUTTON_UP),
    (RI_MOUSE_MIDDLE_BUTTON_DOWN, RI_MOUSE_MIDDLE_BUTTON_UP),
    (RI_MOUSE_RIGHT_BUTTON_DOWN, RI_MOUSE_RIGHT_BUTTON_UP),
    (RI_MOUSE_BUTTON_4_DOWN, RI_MOUSE_BUTTON_4_UP),
    (RI_MOUSE_BUTTON_5_DOWN, RI_MOUSE_BUTTON_5_UP),
];

enum Order {
    Capture(Mode, SyncSender<Result<(), InputError>>),
    Stop,
}

/// An auto-reset event that wakes the input thread.
struct Wake(HANDLE);

// SAFETY: event handles may be used from any thread.
unsafe impl Send for Wake {}
// SAFETY: as above.
unsafe impl Sync for Wake {}

impl Drop for Wake {
    fn drop(&mut self) {
        // SAFETY: created by us and closed once, after both users are gone.
        unsafe { CloseHandle(self.0) };
    }
}

pub struct RawInput {
    orders: std::sync::mpsc::Sender<Order>,
    wake: Arc<Wake>,
    thread: Option<JoinHandle<()>>,
    /// A remote desktop or a virtual machine sent absolute positions.
    absolute: Arc<AtomicBool>,
}

fn last_error(what: &str) -> InputError {
    InputError(format!("{what}: {}", std::io::Error::last_os_error()))
}

impl RawInput {
    pub fn start(game: RawWindowHandle, sender: Sender) -> Result<RawInput, InputError> {
        let RawWindowHandle::Win32(game) = game else {
            return Err(InputError("this is no window of Windows".into()));
        };
        let game = game.hwnd.get();
        // SAFETY: no name, no attributes; checked below.
        let event = unsafe { CreateEventW(null(), 0, 0, null()) };
        if event.is_null() {
            return Err(last_error("mouse event"));
        }
        let wake = Arc::new(Wake(event));
        let absolute = Arc::new(AtomicBool::new(false));
        let (orders, inbox) = std::sync::mpsc::channel();
        let (ready_tx, ready_rx) = sync_channel(1);
        let shared = (wake.clone(), absolute.clone());
        let thread = std::thread::Builder::new()
            .name("raw-mouse".into())
            .spawn(move || {
                prioritize(Role::Input);
                let window = message_window();
                let failed = window.is_err();
                let ready = window.as_ref().map(|_| ()).map_err(Clone::clone);
                let _ = ready_tx.send(ready);
                if let (false, Ok(window)) = (failed, window) {
                    Reader::new([game as HWND, window], sender, shared.0, shared.1).run(inbox);
                }
            });
        let thread = thread.map_err(|e| InputError(format!("mouse thread: {e}")))?;
        ready_rx
            .recv()
            .map_err(|_| InputError("the mouse thread ended".into()))??;
        Ok(RawInput {
            orders,
            wake,
            thread: Some(thread),
            absolute,
        })
    }

    fn order(&self, order: Order) {
        if self.orders.send(order).is_ok() {
            // SAFETY: the event lives as long as `self.wake`.
            unsafe { SetEvent(self.wake.0) };
        }
    }
}

impl Capture for RawInput {
    fn set_mode(&mut self, mode: Mode) -> Result<(), InputError> {
        let (tx, rx) = sync_channel(1);
        self.order(Order::Capture(mode, tx));
        rx.recv_timeout(Duration::from_secs(1))
            .map_err(|_| InputError("the mouse thread is stuck".into()))?
    }

    fn name(&self) -> &'static str {
        "Raw Input"
    }

    fn is_raw(&self) -> bool {
        !self.absolute.load(Ordering::Relaxed)
    }
}

impl Drop for RawInput {
    fn drop(&mut self) {
        self.order(Order::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// A window that is never shown and only receives raw input.
fn message_window() -> Result<HWND, InputError> {
    let name: Vec<u16> = "AimperionRawMouse\0".encode_utf16().collect();
    // SAFETY: every pointer is to a live local or null where null is allowed;
    // the class name is NUL-terminated. A second registration of the class
    // fails and is harmless.
    let window = unsafe {
        let mut class: WNDCLASSW = zeroed();
        class.hInstance = GetModuleHandleW(null());
        class.lpszClassName = name.as_ptr();
        class.lpfnWndProc = Some(DefWindowProcW);
        RegisterClassW(&class);
        CreateWindowExW(
            0,
            name.as_ptr(),
            null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            null_mut(),
            class.hInstance,
            null(),
        )
    };
    if window.is_null() {
        Err(last_error("mouse window"))
    } else {
        Ok(window)
    }
}

/// Ask for the mouse's reports, or stop them. Without `RIDEV_INPUTSINK` they
/// come only while the game has the focus. In a run `RIDEV_NOLEGACY` stops
/// Windows from also building a cursor message per report.
fn register(window: HWND, mode: Mode) -> Result<(), InputError> {
    let device = RAWINPUTDEVICE {
        usUsagePage: 0x01,
        usUsage: 0x02,
        dwFlags: match mode {
            Mode::Off => RIDEV_REMOVE,
            Mode::Watch | Mode::Click | Mode::Point => 0,
            Mode::Hold => RIDEV_NOLEGACY,
        },
        // Removing demands a null target.
        hwndTarget: if mode == Mode::Off {
            null_mut()
        } else {
            window
        },
    };
    // SAFETY: one live struct of the size given.
    let ok = unsafe { RegisterRawInputDevices(&device, 1, size_of::<RAWINPUTDEVICE>() as u32) };
    if ok == 0 {
        Err(last_error("RegisterRawInputDevices"))
    } else {
        Ok(())
    }
}

fn button_flags(mouse: &RAWMOUSE) -> (u32, u16) {
    // SAFETY: both arms of the union are plain integers.
    let b = unsafe { mouse.Anonymous.Anonymous };
    (b.usButtonFlags as u32, b.usButtonData)
}

fn presses(mouse: &RAWMOUSE) -> bool {
    button_flags(mouse).0 & ALL_DOWN != 0
}

/// The counts, only to share out the pointer's way. Of positions each is as good as the other.
fn counts(mouse: &RAWMOUSE) -> [f64; 2] {
    if mouse.usFlags & MOUSE_MOVE_ABSOLUTE != 0 {
        return [1.0; 2];
    }
    [mouse.lLastX.into(), mouse.lLastY.into()]
}

struct Reader {
    /// The game's, whose pixels places are in.
    game: HWND,
    /// Our own, for the reports.
    window: HWND,
    sender: Sender,
    wake: Arc<Wake>,
    absolute: Arc<AtomicBool>,
    mode: Mode,
    last_absolute: Option<(f64, f64)>,
    buffer: Box<[u64; BUFFER_WORDS]>,
    stamps: Stamps,
    /// The reports of this read came after it.
    from: u64,
    /// The mouse each report in the buffer is from.
    who: Box<[u8; MOST]>,
    trail: Trail,
    /// The pointer may not have been where the last report took it.
    unsure: bool,
}

impl Reader {
    fn new([game, window]: [HWND; 2], sender: Sender, wake: Arc<Wake>, absolute: Arc<AtomicBool>) -> Reader {
        Reader {
            game,
            window,
            sender,
            wake,
            absolute,
            mode: Mode::Off,
            last_absolute: None,
            buffer: Box::new([0; BUFFER_WORDS]),
            stamps: Stamps::new(now_ns()),
            from: 0,
            who: Box::new([0; MOST]),
            trail: Trail::default(),
            unsure: false,
        }
    }

    fn run(&mut self, inbox: Inbox<Order>) {
        loop {
            let idle_from = now_ns();
            let wait = if self.unsure { STILL_MS } else { INFINITE };
            // SAFETY: one live handle, as counted.
            let why = unsafe { MsgWaitForMultipleObjects(1, &self.wake.0, 0, wait, QS_RAWINPUT) };
            let woke = now_ns();
            let slept = woke - idle_from >= FASTEST_REPORT;
            self.from = if slept { idle_from } else { 0 };
            if why == WAIT_TIMEOUT {
                self.look_again();
            }
            take_all(self);
            while let Ok(order) = inbox.try_recv() {
                match order {
                    Order::Capture(mode, reply) => {
                        let _ = reply.send(self.set(mode));
                    }
                    Order::Stop => {
                        let _ = self.set(Mode::Off);
                        // SAFETY: our window, on the thread that made it.
                        unsafe { DestroyWindow(self.window) };
                        return;
                    }
                }
            }
        }
    }

    fn set(&mut self, mode: Mode) -> Result<(), InputError> {
        if mode != self.mode {
            register(self.window, mode)?;
            self.mode = mode;
        }
        self.sender.release_buttons(now_ns());
        self.last_absolute = None;
        (self.trail, self.unsure) = (Trail::default(), false);
        if mode == Mode::Point {
            self.look_again();
        }
        Ok(())
    }

    /// Where the pointer is, in the game's pixels.
    fn pointer(&self) -> Option<[f32; 2]> {
        let mut at = POINT { x: 0, y: 0 };
        // SAFETY: a live local; the game's window outlives this thread, and a dead one only fails.
        let there = unsafe { GetCursorPos(&mut at) != 0 && ScreenToClient(self.game, &mut at) != 0 };
        there.then_some([at.x as f32, at.y as f32])
    }

    /// The mouse is still: now the pointer is where it went.
    fn look_again(&mut self) {
        self.unsure = false;
        if let Some(to) = self.pointer() {
            self.trail.read(to, std::iter::empty());
            self.place(now_ns(), [0.0; 2]);
        }
    }

    /// The pointer after the reports in the buffer. `moved`: one of them did. `click`: the last did.
    fn follow(&mut self, count: usize, moved: bool, click: bool) {
        let since = now_ns();
        let Some(mut to) = self.pointer() else { return };
        while click && moved && self.trail.last() == Some(to) && now_ns() - since < SURE {
            std::hint::spin_loop();
            to = self.pointer().unwrap_or(to);
        }
        self.unsure |= moved;
        let mut trail = std::mem::take(&mut self.trail);
        let mut at = 0;
        trail.read(to, (0..count).filter_map(|_| {
            let (report, next) = self.look(at);
            at = next;
            report.map(|(_, mouse)| counts(&mouse))
        }));
        self.trail = trail;
    }

    fn place(&mut self, t: u64, counts: [f64; 2]) {
        if let Some([x, y]) = self.trail.step(counts) {
            self.sender.place(t, x, y);
        }
    }

    /// A click counts for the game only where nothing lies above it.
    fn over_game(&self) -> bool {
        let mut at = POINT { x: 0, y: 0 };
        // SAFETY: a live local, and plain calls that take any window.
        unsafe { GetCursorPos(&mut at) != 0 && GetAncestor(WindowFromPoint(at), GA_ROOT) == self.game }
    }

    /// The report `at` this place in the buffer, and the place after it.
    /// None: it is not from a mouse.
    fn look(&self, at: usize) -> (Option<(usize, RAWMOUSE)>, usize) {
        // SAFETY: `at` walks the blocks the last call wrote, each 8-byte
        // aligned and `dwSize` long, and stays inside the buffer because all
        // of them fit there.
        let (kind, size, device, mouse) = unsafe {
            let raw = self.buffer.as_ptr().add(at).cast::<RAWINPUT>();
            let header = &(*raw).header;
            (
                header.dwType,
                header.dwSize,
                header.hDevice as usize,
                (*raw).data.mouse,
            )
        };
        let mouse = (kind == RIM_TYPEMOUSE).then_some((device, mouse));
        (mouse, at + (size as usize).div_ceil(8))
    }

    /// Stamp the reports in the buffer and hand them on.
    fn batch(&mut self, count: usize, now: u64) {
        let (mut at, mut quick) = (0, false);
        let (mut moved, mut click) = (false, false);
        for i in 0..count {
            let (report, next) = self.look(at);
            if let Some((device, mouse)) = report {
                (moved, click) = (moved || counts(&mouse) != [0.0; 2], presses(&mouse));
                self.who[i] = self.stamps.mouse(device);
                quick = mouse.lLastX.unsigned_abs().max(mouse.lLastY.unsigned_abs()) > 1;
            }
            at = next;
        }
        self.stamps.batch(self.from, now, &self.who[..count], quick);
        let oldest = now - self.stamps.time(0);
        if oldest >= LATE {
            self.sender.read_late(oldest);
        }
        if self.mode == Mode::Point {
            self.follow(count, moved, click);
        }
        at = 0;
        for i in 0..count {
            let (report, next) = self.look(at);
            if let Some((device, mouse)) = report
                && self.mode != Mode::Off
            {
                self.sender.from(whose(device, self.who[i]));
                self.report(self.stamps.time(i), &mouse);
            }
            at = next;
        }
    }

    fn report(&mut self, t: u64, mouse: &RAWMOUSE) {
        if self.mode == Mode::Point {
            self.place(t, counts(mouse));
        }
        if mouse.usFlags & MOUSE_MOVE_ABSOLUTE != 0 {
            self.absolute_motion(t, mouse);
        } else if mouse.lLastX != 0 || mouse.lLastY != 0 {
            self.sender
                .motion(t, mouse.lLastX as f64, mouse.lLastY as f64);
        }
        let (flags, data) = button_flags(mouse);
        if flags == 0 || self.mode < Mode::Click {
            return;
        }
        // SAFETY: a plain call.
        let swapped = self.mode != Mode::Hold && unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
        let ours = self.mode != Mode::Point || flags & ALL_DOWN == 0 || self.over_game();
        for (button, (down, up)) in BUTTONS.into_iter().enumerate() {
            // Beside the system's pointer the buttons are what the player told the system.
            let button = if swapped && button % 2 == 0 && button < 4 { 2 - button } else { button };
            if flags & down != 0 && ours {
                self.sender.button(t, button as u8, true);
            }
            if flags & up != 0 {
                self.sender.button(t, button as u8, false);
            }
        }
        if flags & RI_MOUSE_WHEEL != 0 {
            self.sender.wheel(t, data as i16 as f64 / WHEEL_NOTCH);
        }
    }

    /// Remote desktops send positions as 0..65535 across the screen.
    fn absolute_motion(&mut self, t: u64, mouse: &RAWMOUSE) {
        self.absolute.store(true, Ordering::Relaxed);
        let whole = mouse.usFlags & MOUSE_VIRTUAL_DESKTOP != 0;
        let (w, h) = if whole {
            (SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN)
        } else {
            (SM_CXSCREEN, SM_CYSCREEN)
        };
        // SAFETY: plain calls.
        let (w, h) = unsafe { (GetSystemMetrics(w) as f64, GetSystemMetrics(h) as f64) };
        let at = (
            mouse.lLastX as f64 * w / 65535.0,
            mouse.lLastY as f64 * h / 65535.0,
        );
        if let Some(last) = self.last_absolute.replace(at) {
            self.sender.motion(t, at.0 - last.0, at.1 - last.1);
        }
    }

    /// Everything but raw input, which `take` takes.
    fn pump(&mut self) {
        // SAFETY: `message` is live. WM_INPUT is stepped over, not removed,
        // since removing it would lose the report.
        unsafe {
            let mut message: MSG = zeroed();
            for (first, last) in [(0, WM_INPUT - 1), (WM_INPUT + 1, u32::MAX)] {
                while PeekMessageW(&mut message, null_mut(), first, last, PM_NOREMOVE) != 0 {
                    PeekMessageW(&mut message, null_mut(), first, last, PM_REMOVE);
                    DispatchMessageW(&message);
                }
            }
        }
    }
}

impl Queue for Reader {
    fn forget_new(&mut self) {
        // SAFETY: plain calls.
        let queued = unsafe { GetQueueStatus(QS_ALLINPUT) } >> 16;
        if queued & !QS_RAWINPUT != 0 {
            // Rare, and it may touch the flags, so before the last word on them.
            self.pump();
            // SAFETY: as above.
            unsafe { GetQueueStatus(QS_RAWINPUT) };
        }
    }

    fn take(&mut self) -> bool {
        let mut bytes = (BUFFER_WORDS * 8) as u32;
        // SAFETY: the buffer is 8-byte aligned, as the call requires, and
        // `bytes` is its size.
        let count = unsafe {
            GetRawInputBuffer(
                self.buffer.as_mut_ptr().cast(),
                &mut bytes,
                size_of::<RAWINPUTHEADER>() as u32,
            )
        };
        if count == 0 || count == u32::MAX {
            return false;
        }
        self.batch(count as usize, now_ns());
        true
    }
}
