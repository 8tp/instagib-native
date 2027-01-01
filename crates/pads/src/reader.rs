//! The thread that reads controllers. It hears of everything within a millisecond while somebody plays
//! and writes down when, so that the game can put a shot where it belongs inside of a frame. Looking for
//! new controllers can take SDL many milliseconds, which is why the game does not do it itself: see the
//! measurements in `tests/delay.rs`.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::thread::{JoinHandle, Thread};
use std::time::Duration;

use aim_pad::{AXES, Axis, Event, What};
use aim_rt::clock::now_ns;
use aim_rt::spsc::{Consumer, Producer, channel};
use aim_rt::thread::{Role, prioritize};
use aim_sdl::Pads;

use crate::kind::{Make, Model};
use crate::rumble::Shake;
use crate::setup::Button;

/// How often it looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Pace {
    /// Somebody plays with it, or tries it out.
    Play,
    Menus,
    /// Another window is in front, or the match is played with the mouse.
    Beside,
}

impl Pace {
    fn wait(self) -> Duration {
        Duration::from_millis(match self {
            Pace::Play => 1,
            Pace::Menus => 4,
            Pace::Beside => 20,
        })
    }
}

/// In place of a pace: it is over.
const STOP: u8 = u8::MAX;
/// With none connected.
const NOBODY: Duration = Duration::from_millis(100);
/// What a second of a controller with a quick sensor says, twice.
const ROOM: usize = 4096;
const G: f32 = 9.80665;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Said {
    Here(Make),
    Gone,
    Button(Button, bool),
    /// Sticks from -1 to 1, triggers from 0 to 1, by their place in [`AXES`].
    Axis(u8, f32),
    /// Degrees a second about its own axes, what it feels in g, and seconds since it last said so.
    Turned {
        gyro: [f32; 3],
        accel: [f32; 3],
        dt: f32,
    },
    /// Nobody listened for so long that something was lost: this is how it stands.
    All {
        down: u32,
        axes: [f32; 6],
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heard {
    /// On [`now_ns`].
    pub at: u64,
    pub pad: u32,
    pub what: Said,
}

#[derive(Clone, Copy, Debug)]
pub enum Order {
    Sensors(u32, bool),
    Shake(u32, Shake),
}

/// The game's end.
pub struct Reader {
    heard: Consumer<Heard>,
    orders: Producer<Order>,
    pace: Arc<AtomicU8>,
    thread: Thread,
    join: Option<JoinHandle<()>>,
}

impl Reader {
    pub fn start() -> Option<Reader> {
        let (tell, heard) = channel(ROOM);
        let (orders, asked) = channel(64);
        let pace = Arc::new(AtomicU8::new(Pace::Menus as u8));
        let theirs = pace.clone();
        let work = move || match Pads::new() {
            Ok(pads) => {
                Work { pads, tell, asked, pace: theirs, known: Vec::new(), gone: Vec::new(), behind: false, offset: 0 }
                    .go()
            }
            // No reason not to play.
            Err(why) => eprintln!("No controllers: {why}"),
        };
        let join = std::thread::Builder::new().name("controllers".into()).spawn(work).ok()?;
        Some(Reader { heard, orders, pace, thread: join.thread().clone(), join: Some(join) })
    }

    pub fn next(&mut self) -> Option<Heard> {
        self.heard.pop()
    }

    pub fn pace(&mut self, pace: Pace) {
        if self.pace.swap(pace as u8, Ordering::Relaxed) != pace as u8 {
            self.thread.unpark();
        }
    }

    pub fn order(&mut self, order: Order) {
        // A shake too many is not missed.
        if self.orders.push(order).is_ok() {
            self.thread.unpark();
        }
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        // Not an order: those may have to wait for room.
        self.pace.store(STOP, Ordering::Relaxed);
        self.thread.unpark();
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

/// One that is plugged in, as it stands.
struct Known {
    id: u32,
    make: Make,
    down: u32,
    axes: [f32; 6],
    accel: [f32; 3],
    /// Its sensor's own clock. None: it has said nothing since it was asked to.
    turned: Option<u64>,
}

struct Work {
    pads: Pads,
    tell: Producer<Heard>,
    asked: Consumer<Order>,
    pace: Arc<AtomicU8>,
    known: Vec<Known>,
    /// They went while there was no room to say so.
    gone: Vec<u32>,
    /// The game did not listen, and there was no room left.
    behind: bool,
    /// From SDL's clock to ours.
    offset: i64,
}

impl Work {
    fn go(mut self) {
        prioritize(Role::Input);
        self.offset = now_ns() as i64 - self.pads.now() as i64;
        loop {
            let pace = self.pace.load(Ordering::Relaxed);
            if pace == STOP {
                return;
            }
            while let Some(order) = self.asked.pop() {
                match order {
                    Order::Sensors(pad, on) => {
                        if let Some(one) = self.known.iter_mut().find(|k| k.id == pad) {
                            one.turned = None;
                        }
                        self.pads.sensors(aim_pad::Id(pad), on);
                    }
                    Order::Shake(pad, s) => {
                        let long = Duration::from_millis(s.ms.into());
                        self.pads.rumble(aim_pad::Id(pad), s.heavy, s.light, long);
                    }
                }
            }
            while let Some(event) = self.pads.next() {
                self.hear(event);
            }
            self.catch_up();
            let all = [Pace::Play, Pace::Menus, Pace::Beside];
            let wait = all.into_iter().find(|p| *p as u8 == pace).unwrap_or(Pace::Menus).wait();
            std::thread::park_timeout(if self.known.is_empty() { NOBODY } else { wait });
        }
    }

    fn hear(&mut self, event: Event) {
        let ours = (event.at as i64).saturating_add(self.offset).max(0) as u64;
        let pad = event.pad.0;
        let place = self.known.iter().position(|k| k.id == pad);
        let what = match (event.what, place) {
            // Steam says late which one it is, and then it says it again.
            (What::Here, _) => {
                let Some(about) = self.pads.about(event.pad) else { return };
                let make = Make::of(&about);
                match place {
                    Some(i) => self.known[i].make = make,
                    None => {
                        let (axes, accel) = ([0.0; 6], [0.0; 3]);
                        self.known.push(Known { id: pad, make, down: 0, axes, accel, turned: None });
                    }
                }
                Said::Here(make)
            }
            (_, None) => return,
            (What::Gone, Some(i)) => {
                self.known.remove(i);
                self.say(Heard { at: ours.min(now_ns()), pad, what: Said::Gone });
                if self.behind {
                    self.gone.push(pad);
                }
                return;
            }
            (What::Button(button, down), Some(i)) => {
                let one = &mut self.known[i];
                let Some(button) = place_of(button, &one.make) else { return };
                one.down = if down { one.down | button.bit() } else { one.down & !button.bit() };
                Said::Button(button, down)
            }
            (What::Axis(axis, v), Some(i)) => {
                let n = AXES.iter().position(|a| *a == axis).unwrap_or(0);
                // A trigger that is not touched may say a little less than nothing.
                let v = if matches!(axis, Axis::LeftTrigger | Axis::RightTrigger) { v.max(0.0) } else { v };
                self.known[i].axes[n] = v;
                Said::Axis(n as u8, v)
            }
            (What::Tilt(v), Some(i)) => {
                let accel = v.map(|v| v / G);
                if sane(accel, FELT) {
                    self.known[i].accel = accel;
                }
                return;
            }
            (What::Gyro(v), Some(i)) => {
                let (one, gyro) = (&mut self.known[i], v.map(f32::to_degrees));
                // The first one only says what time it is there.
                let last = one.turned.replace(event.at);
                let dt = last.map_or(0.0, |last| event.at.saturating_sub(last) as f32 / 1e9);
                if !sane(gyro, TURNS) {
                    return;
                }
                let said = Said::Turned { gyro, accel: one.accel, dt };
                // The time in it is the controller's own.
                return self.say(Heard { at: now_ns(), pad, what: said });
            }
        };
        self.say(Heard { at: ours.min(now_ns()), pad, what });
    }

    fn say(&mut self, heard: Heard) {
        self.behind |= self.behind || self.tell.push(heard).is_err();
    }

    /// Something was lost. As soon as there is room, how all of them stand.
    fn catch_up(&mut self) {
        if !self.behind || self.tell.free() < ROOM / 2 {
            return;
        }
        self.behind = false;
        let at = now_ns();
        for pad in self.gone.drain(..) {
            let _ = self.tell.push(Heard { at, pad, what: Said::Gone });
        }
        for one in &self.known {
            for what in [Said::Here(one.make), Said::All { down: one.down, axes: one.axes }] {
                let _ = self.tell.push(Heard { at, pad: one.id, what });
            }
        }
    }
}

/// More than any sensor can say, in g and in degrees a second: a broken report. One of them would spoil
/// the view for good.
const FELT: f32 = 100.0;
const TURNS: f32 = 20_000.0;

fn sane(v: [f32; 3], most: f32) -> bool {
    v.iter().all(|v| v.is_finite() && v.abs() <= most)
}

/// From SDL's names for the buttons to the web game's. What is on the back is counted as each maker
/// counts it.
fn place_of(button: aim_pad::Button, make: &Make) -> Option<Button> {
    use crate::kind::Family;
    use aim_pad::Button as From;
    Some(match button {
        From::South => Button::A,
        From::East => Button::B,
        From::West => Button::X,
        From::North => Button::Y,
        From::Select => Button::View,
        From::Home => Button::Home,
        From::Start => Button::Menu,
        From::LeftStick => Button::Ls,
        From::RightStick => Button::Rs,
        From::LeftShoulder => Button::Lb,
        From::RightShoulder => Button::Rb,
        From::Up => Button::Up,
        From::Down => Button::Down,
        From::Left => Button::Left,
        From::Right => Button::Right,
        From::Touchpad => Button::Touch,
        // The microphone of a DualSense stays the computer's.
        From::Misc if make.family == Family::PlayStation => return None,
        From::Misc => Button::Touch,
        From::Misc2 if make.model == Model::Switch2 => Button::P3,
        From::Misc2 => return None,
        back => {
            use Button::{P1, P2, P3, P4};
            let (r1, l1, r2, l2) = match (make.model, make.family) {
                // Fn on the left and on the right, then the two on the back.
                (Model::Edge, _) => (P4, P3, P2, P1),
                (Model::Switch2, _) => (P2, P1, P2, P1),
                // SL and SR of the left one of a pair, then of the right one.
                (_, Family::Nintendo) => (P3, P2, P4, P1),
                // The upper right one, the lower right one, then the left ones.
                _ => (P1, P3, P2, P4),
            };
            match back {
                From::RightPaddle1 => r1,
                From::LeftPaddle1 => l1,
                From::RightPaddle2 => r2,
                _ => l2,
            }
        }
    })
}
