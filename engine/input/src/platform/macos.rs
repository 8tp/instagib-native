//! GameController's mouse, whose deltas come straight from the device, on a
//! queue of its own. Until one connects, NSEvent's unaccelerated deltas.
//!
//! In [`Mode::Point`] places and buttons are NSEvent's: each says where the
//! pointer was at its own time, which GameController does not know.

use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use aim_rt::clock::now_ns;
use block2::RcBlock;
use dispatch2::{DispatchQoS, DispatchQueue, DispatchQueueAttr, DispatchRetained};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2_app_kit::{NSEvent, NSEventMask, NSEventType, NSView};
use objc2_core_graphics::{CGEvent, CGEventField};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSObjectProtocol, NSPoint};
use objc2_game_controller::{
    GCControllerButtonInput, GCDevice, GCMouse, GCMouseDidConnectNotification,
    GCMouseDidDisconnectNotification, GCMouseInput,
};

use raw_window_handle::RawWindowHandle;

use super::{Capture, InputError, Mode};
use crate::queue::Sender;
use crate::{LEFT, MIDDLE, RIGHT};

/// Public since macOS 14; not yet named by the bindings.
const UNACCELERATED_X: CGEventField = CGEventField(170);
const UNACCELERATED_Y: CGEventField = CGEventField(171);

struct Shared {
    /// Taken by one serial queue or by the main thread, never both at once
    /// for long: the lock only makes that sound.
    sender: Mutex<Sender>,
    /// A `Mode`.
    mode: AtomicU8,
    /// Mice GameController is reading for us.
    mice: AtomicU32,
    accelerated: AtomicBool,
}

impl Shared {
    /// The sender, when at least that much is wanted.
    fn sender(&self, least: Mode) -> Option<MutexGuard<'_, Sender>> {
        let on = self.mode.load(Ordering::Acquire) >= least as u8;
        on.then(|| self.sender.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn points(&self) -> bool {
        self.mode.load(Ordering::Acquire) == Mode::Point as u8
    }
}

pub struct AppleMouse {
    shared: Arc<Shared>,
    queue: DispatchRetained<DispatchQueue>,
    observers: Vec<Retained<ProtocolObject<dyn NSObjectProtocol>>>,
    monitor: Option<Retained<AnyObject>>,
}

impl AppleMouse {
    pub fn start(window: RawWindowHandle, sender: Sender) -> Result<AppleMouse, InputError> {
        let RawWindowHandle::AppKit(window) = window else {
            return Err(InputError("this is no window of macOS".into()));
        };
        // SAFETY: the window's own live view, on the main thread.
        let view = unsafe { Retained::retain(window.ns_view.as_ptr().cast::<NSView>()) };
        let view = view.ok_or_else(|| InputError("the window has no view".into()))?;
        let shared = Arc::new(Shared {
            sender: Mutex::new(sender),
            mode: AtomicU8::new(Mode::Off as u8),
            mice: AtomicU32::new(0),
            accelerated: AtomicBool::new(false),
        });
        let attr = DispatchQueueAttr::with_qos_class(
            DispatchQueueAttr::SERIAL,
            DispatchQoS::UserInteractive,
            0,
        );
        let queue = DispatchQueue::new("com.aimperion.mouse", Some(&attr));
        let mut mouse = AppleMouse {
            shared,
            queue,
            observers: Vec::new(),
            monitor: None,
        };
        // SAFETY: plain class calls with live arguments, on the main thread.
        unsafe {
            for m in GCMouse::mice().iter() {
                attach(&m, &mouse.queue, &mouse.shared);
            }
        }
        NSEvent::setMouseCoalescingEnabled(false);
        mouse.watch_connections();
        mouse.watch_events(view);
        Ok(mouse)
    }

    fn watch_connections(&mut self) {
        let center = NSNotificationCenter::defaultCenter();
        let (queue, shared) = (self.queue.clone(), self.shared.clone());
        let connected = RcBlock::new(move |n: NonNull<NSNotification>| {
            // SAFETY: the notification is live for the call.
            let object = unsafe { n.as_ref() }.object();
            if let Some(mouse) = object.and_then(|o| o.downcast::<GCMouse>().ok()) {
                attach(&mouse, &queue, &shared);
            }
        });
        let shared = self.shared.clone();
        let gone = RcBlock::new(move |_: NonNull<NSNotification>| {
            let one_less = |n: u32| n.checked_sub(1);
            let _ = shared
                .mice
                .try_update(Ordering::Relaxed, Ordering::Relaxed, one_less);
        });
        // SAFETY: the names are framework constants and the blocks have the
        // signature the call documents; both observers are removed on drop.
        unsafe {
            let add = |name, block: &RcBlock<dyn Fn(NonNull<NSNotification>)>| {
                center.addObserverForName_object_queue_usingBlock(Some(name), None, None, block)
            };
            self.observers = vec![
                add(GCMouseDidConnectNotification, &connected),
                add(GCMouseDidDisconnectNotification, &gone),
            ];
        }
    }

    /// This app's own mouse events, before AppKit handles them: the way of the
    /// pointer, and the fallback path of the counts.
    fn watch_events(&mut self, view: Retained<NSView>) {
        let shared = self.shared.clone();
        let handler = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
            // SAFETY: the event is live for the call.
            let seen = unsafe { event.as_ref() };
            let points = shared.points();
            let at = if points { place(seen, &view) } else { None };
            if let (Some([x, y]), Some(mut sender)) = (at, shared.sender(Mode::Point)) {
                sender.place(stamp(seen), x, y);
            }
            // A press on another window is none of the board's.
            if at.is_some() || !points && shared.mice.load(Ordering::Relaxed) == 0 {
                event_report(seen, &shared);
            }
            event.as_ptr()
        });
        let mask = NSEventMask::MouseMoved
            | NSEventMask::LeftMouseDragged
            | NSEventMask::RightMouseDragged
            | NSEventMask::OtherMouseDragged
            | NSEventMask::LeftMouseDown
            | NSEventMask::LeftMouseUp
            | NSEventMask::RightMouseDown
            | NSEventMask::RightMouseUp
            | NSEventMask::OtherMouseDown
            | NSEventMask::OtherMouseUp;
        // SAFETY: the handler returns the event it was given; removed on drop.
        self.monitor =
            unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &handler) };
    }
}

/// Hook one GameController mouse up to the queue.
fn attach(mouse: &GCMouse, queue: &DispatchQueue, shared: &Arc<Shared>) {
    // SAFETY: every block matches the signature its setter documents, and the
    // framework copies them. Handlers run one at a time on `queue`.
    unsafe {
        let Some(input) = mouse.mouseInput() else {
            return;
        };
        mouse.setHandlerQueue(queue);
        static MICE: AtomicU8 = AtomicU8::new(0);
        let place = MICE.fetch_add(1, Ordering::Relaxed);
        let s = shared.clone();
        let moved = RcBlock::new(move |_: NonNull<GCMouseInput>, dx: f32, dy: f32| {
            let t = now_ns();
            if let Some(mut sender) = s.sender(Mode::Watch) {
                sender.from(place);
                // GameController counts up as positive.
                sender.motion(t, dx as f64, -dy as f64);
            }
        });
        input.setMouseMovedHandler(RcBlock::as_ptr(&moved));
        let watch = |button: &GCControllerButtonInput, code: u8| {
            let s = shared.clone();
            let pressed = RcBlock::new(
                move |_: NonNull<GCControllerButtonInput>, _: f32, down: objc2::runtime::Bool| {
                    let t = now_ns();
                    if !s.points()
                        && let Some(mut sender) = s.sender(Mode::Click)
                    {
                        sender.button(t, code, down.as_bool());
                    }
                },
            );
            button.setPressedChangedHandler(RcBlock::as_ptr(&pressed));
        };
        watch(&input.leftButton(), LEFT);
        if let Some(button) = input.rightButton() {
            watch(&button, RIGHT);
        }
        if let Some(button) = input.middleButton() {
            watch(&button, MIDDLE);
        }
    }
    shared.mice.fetch_add(1, Ordering::Relaxed);
}

/// Seconds of uptime: the clock's own base.
fn stamp(event: &NSEvent) -> u64 {
    ((event.timestamp() * 1e9) as u64).min(now_ns())
}

/// Where the pointer was, in pixels of the view from its top left. None: it was over another window.
fn place(event: &NSEvent, view: &NSView) -> Option<[f32; 2]> {
    // Its own number, since the window itself is only the main thread's to ask for.
    let window = view.window()?;
    if event.windowNumber() != window.windowNumber() {
        return None;
    }
    let at = view.convertPoint_fromView(event.locationInWindow(), None);
    let height = (!view.isFlipped()).then(|| view.bounds().size.height);
    Some(pixels(at, height, window.backingScaleFactor()))
}

/// `height`: of a view that counts from below.
fn pixels(at: NSPoint, height: Option<f64>, scale: f64) -> [f32; 2] {
    let y = height.map_or(at.y, |height| height - at.y);
    [(at.x * scale) as f32, (y * scale) as f32]
}

fn event_report(event: &NSEvent, shared: &Shared) {
    let moved = matches!(
        event.r#type(),
        NSEventType::MouseMoved
            | NSEventType::LeftMouseDragged
            | NSEventType::RightMouseDragged
            | NSEventType::OtherMouseDragged
    );
    let Some(mut sender) = shared.sender(if moved { Mode::Watch } else { Mode::Click }) else {
        return;
    };
    let t = stamp(event);
    match event.r#type() {
        NSEventType::LeftMouseDown => sender.button(t, LEFT, true),
        NSEventType::LeftMouseUp => sender.button(t, LEFT, false),
        NSEventType::RightMouseDown => sender.button(t, RIGHT, true),
        NSEventType::RightMouseUp => sender.button(t, RIGHT, false),
        NSEventType::OtherMouseDown => sender.button(t, MIDDLE, true),
        NSEventType::OtherMouseUp => sender.button(t, MIDDLE, false),
        _ if shared.mice.load(Ordering::Relaxed) > 0 => {}
        _ => {
            let raw = event.CGEvent();
            let field = |f| CGEvent::double_value_field(raw.as_deref(), f);
            let (mut dx, mut dy) = (field(UNACCELERATED_X), field(UNACCELERATED_Y));
            let raw_counts = dx != 0.0 || dy != 0.0;
            if !raw_counts {
                (dx, dy) = (event.deltaX(), event.deltaY());
            }
            if dx == 0.0 && dy == 0.0 {
                return;
            }
            // By the newest motion, as a better mouse may have been plugged in.
            shared.accelerated.store(!raw_counts, Ordering::Relaxed);
            sender.motion(t, dx, dy);
        }
    }
}

impl Capture for AppleMouse {
    fn set_mode(&mut self, mode: Mode) -> Result<(), InputError> {
        self.shared.mode.store(mode as u8, Ordering::Release);
        let mut sender = self
            .shared
            .sender
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        sender.release_buttons(now_ns());
        Ok(())
    }

    fn name(&self) -> &'static str {
        if self.shared.mice.load(Ordering::Relaxed) > 0 {
            "GameController"
        } else {
            "NSEvent"
        }
    }

    fn is_raw(&self) -> bool {
        !self.shared.accelerated.load(Ordering::Relaxed)
    }
}

impl Drop for AppleMouse {
    fn drop(&mut self) {
        let center = NSNotificationCenter::defaultCenter();
        for observer in self.observers.drain(..) {
            // SAFETY: the token this center gave us.
            unsafe { center.removeObserver(observer.as_ref()) };
        }
        if let Some(monitor) = self.monitor.take() {
            // SAFETY: the token NSEvent gave us, removed once.
            unsafe { NSEvent::removeMonitor(&monitor) };
        }
        self.shared.mode.store(Mode::Off as u8, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_in_pixels_from_the_top() {
        let at = NSPoint { x: 100.25, y: 30.0 };
        assert_eq!(pixels(at, Some(600.0), 2.0), [200.5, 1140.0]);
        assert_eq!(pixels(at, None, 1.0), [100.25, 30.0]);
    }
}
