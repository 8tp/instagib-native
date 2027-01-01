//! `zwp_relative_pointer_v1`: unaccelerated counts with the compositor's
//! microsecond stamps. winit locks the pointer; this only listens, on its own
//! event queue of the same connection. The seat's pointer beside it says where
//! the pointer is, in the compositor's units, and which buttons are down.

use std::os::fd::{AsRawFd, BorrowedFd};

use aim_rt::clock::now_ns;
use raw_window_handle::{RawWindowHandle, WaylandDisplayHandle};
use wayland_backend::client::{Backend, WaylandError};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_pointer, wl_registry, wl_seat, wl_surface};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::wp::relative_pointer::zv1::client::zwp_relative_pointer_manager_v1::ZwpRelativePointerManagerV1;
use wayland_protocols::wp::relative_pointer::zv1::client::zwp_relative_pointer_v1::{
    self, ZwpRelativePointerV1,
};

use super::super::{Capture, InputError};
use super::{IDLE_MS, Output, Reader, checked_stamp, poll, readable};
use crate::queue::Sender;

const BTN_LEFT: u32 = 0x110;
/// The kernel's order is left, right, middle, side, extra.
const CODES: [u8; 5] = [crate::LEFT, crate::RIGHT, crate::MIDDLE, 3, 4];

struct State {
    out: Output,
    manager: ZwpRelativePointerManagerV1,
    pointer: Option<(wl_pointer::WlPointer, ZwpRelativePointerV1)>,
    now: u64,
    /// The address of the game's surface, and whether the pointer is over that one.
    game: usize,
    over: bool,
    /// When the counts came that go with the next place.
    moved: u64,
}

pub fn start(
    window: RawWindowHandle,
    display: WaylandDisplayHandle,
    sender: Sender,
) -> Result<Box<dyn Capture>, InputError> {
    let RawWindowHandle::Wayland(window) = window else {
        return Err(InputError("this is no window of Wayland".into()));
    };
    let game = window.surface.as_ptr() as usize;
    // SAFETY: the window system's own live display. The app drops this reader
    // before its window.
    let backend = unsafe { Backend::from_foreign_display(display.display.as_ptr().cast()) };
    let connection = Connection::from_backend(backend);
    let failed = |what: &str, e: &dyn std::fmt::Display| InputError(format!("Wayland {what}: {e}"));
    let (globals, queue) =
        registry_queue_init::<State>(&connection).map_err(|e| failed("registry", &e))?;
    let handle = queue.handle();
    let manager: ZwpRelativePointerManagerV1 = globals
        .bind(&handle, 1..=1, ())
        .map_err(|e| failed("relative pointer", &e))?;
    let _: wl_seat::WlSeat = globals
        .bind(&handle, 1..=5, ())
        .map_err(|e| failed("seat", &e))?;
    connection.flush().map_err(|e| failed("flush", &e))?;
    Reader::spawn("Wayland relative pointer", true, sender, move |out| {
        run(
            connection,
            queue,
            State {
                out,
                manager,
                pointer: None,
                now: now_ns(),
                game,
                over: false,
                moved: 0,
            },
        );
    })
}

fn run(connection: Connection, mut queue: EventQueue<State>, mut state: State) {
    while !state.out.stopped() {
        state.now = now_ns();
        if queue.dispatch_pending(&mut state).is_err() || connection.flush().is_err() {
            return;
        }
        // None: events arrived meanwhile and wait in the queue.
        let Some(guard) = connection.prepare_read() else {
            continue;
        };
        let fd: BorrowedFd = guard.connection_fd();
        if !poll(&mut [readable(fd.as_raw_fd())], IDLE_MS) {
            continue;
        }
        match guard.read() {
            Ok(_) => {}
            Err(WaylandError::Io(e)) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(_) => return,
        }
    }
    if let Some((pointer, relative)) = state.pointer.take() {
        relative.destroy();
        if pointer.version() >= 3 {
            pointer.release();
        }
    }
    let _ = connection.flush();
}

/// The seat's stamp has whole milliseconds only: take its end, or the arrival
/// time if that came first.
fn button_stamp(ms: u32, now: u64) -> u64 {
    let age = ((now / 1_000_000) as u32).wrapping_sub(ms) as u64;
    if age > 1000 {
        now
    } else {
        ((now / 1_000_000 - age + 1) * 1_000_000).min(now)
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for State {
    fn event(
        state: &mut State,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        handle: &QueueHandle<State>,
    ) {
        let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(has),
        } = event
        else {
            return;
        };
        if !has.contains(wl_seat::Capability::Pointer) {
            state.pointer = None;
        } else if state.pointer.is_none() {
            let pointer = seat.get_pointer(handle, ());
            let relative = state.manager.get_relative_pointer(&pointer, handle, ());
            state.pointer = Some((pointer, relative));
        }
    }
}

impl Dispatch<ZwpRelativePointerV1, ()> for State {
    fn event(
        state: &mut State,
        _: &ZwpRelativePointerV1,
        event: zwp_relative_pointer_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<State>,
    ) {
        let zwp_relative_pointer_v1::Event::RelativeMotion {
            utime_hi,
            utime_lo,
            dx_unaccel,
            dy_unaccel,
            ..
        } = event
        else {
            return;
        };
        let stamp = ((utime_hi as u64) << 32 | utime_lo as u64).saturating_mul(1000);
        let t = checked_stamp(stamp, state.now);
        state.moved = t;
        if let Some(sender) = state.out.open() {
            sender.motion(t, dx_unaccel, dy_unaccel);
        }
    }
}

impl State {
    /// The pointer is here, in the compositor's units of the game's surface.
    fn place(&mut self, t: u64, x: f64, y: f64) {
        let scale = self.out.scale();
        if self.over
            && let Some(sender) = self.out.open_to_places()
        {
            sender.place(t, (x * scale) as f32, (y * scale) as f32);
        }
    }

    /// The seat's pointer moved or came to another surface.
    fn pointer(&mut self, event: &wl_pointer::Event) {
        match event {
            wl_pointer::Event::Enter { surface, surface_x, surface_y, .. } => {
                self.over = surface.id().as_ptr() as usize == self.game;
                self.place(self.now, *surface_x, *surface_y);
            }
            wl_pointer::Event::Leave { .. } => self.over = false,
            wl_pointer::Event::Motion { time, surface_x, surface_y } => {
                // The counts of the same report came just before, with a finer stamp.
                let rough = button_stamp(*time, self.now);
                let t = if rough.abs_diff(self.moved) <= 2_000_000 { self.moved } else { rough };
                self.place(t, *surface_x, *surface_y);
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for State {
    fn event(
        state: &mut State,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<State>,
    ) {
        let now = state.now;
        state.pointer(&event);
        let ours = state.over || state.out.open_to_places().is_none();
        let Some(sender) = state.out.open_to_buttons() else {
            return;
        };
        match event {
            wl_pointer::Event::Button {
                time,
                button,
                state,
                ..
            } => {
                let code = button
                    .checked_sub(BTN_LEFT)
                    .and_then(|i| CODES.get(i as usize));
                let down = state == WEnum::Value(wl_pointer::ButtonState::Pressed);
                if let Some(code) = code.filter(|_| ours || !down) {
                    sender.button(button_stamp(time, now), *code, down);
                }
            }
            wl_pointer::Event::AxisDiscrete {
                axis: WEnum::Value(wl_pointer::Axis::VerticalScroll),
                discrete,
            } => {
                sender.wheel(now, -discrete as f64);
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut State,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<State>,
    ) {
    }
}

delegate_noop!(State: ignore ZwpRelativePointerManagerV1);
delegate_noop!(State: ignore wl_surface::WlSurface);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_stamp_never_lies_in_the_future() {
        let now = 5_000_400_000;
        assert_eq!(button_stamp(5000, now), now);
        assert_eq!(button_stamp(4998, now), 4_999_000_000);
        assert_eq!(button_stamp(1, now), now);
    }
}
