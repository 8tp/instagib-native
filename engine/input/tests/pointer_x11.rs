//! The pointer mode against a real X server that nobody sees: every report has the place the server
//! gave the pointer, and a press counts only over the game's own window. Linux with Xvfb only.

#![cfg(target_os = "linux")]

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use aim_input::{Backend, Capture, Kind, Mode, Receiver, Report};
use aim_rt::clock::now_ns;
use raw_window_handle::{RawDisplayHandle, RawWindowHandle, XlibDisplayHandle, XlibWindowHandle};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{self, ConnectionExt as _, CreateWindowAux, Window, WindowClass};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

struct Screen {
    server: Child,
    x: RustConnection,
    root: Window,
}

impl Drop for Screen {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}

impl Screen {
    fn start() -> Option<Screen> {
        let mut command = Command::new("Xvfb");
        command.args(["-displayfd", "1", "-screen", "0", "1280x800x24", "-nolisten", "tcp"]);
        let Ok(mut server) = command.stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else {
            eprintln!("skipped: no Xvfb");
            return None;
        };
        let mut number = String::new();
        BufReader::new(server.stdout.take()?).read_line(&mut number).unwrap();
        let name = format!(":{}", number.trim());
        // SAFETY: the only test of this program, before any other thread is there.
        unsafe { std::env::set_var("DISPLAY", &name) };
        let (x, screen) = x11rb::connect(Some(&name)).unwrap();
        let root = x.setup().roots[screen].root;
        Some(Screen { server, x, root })
    }

    fn window(&self, inside: Window, [x, y]: [i16; 2], [width, height]: [u16; 2]) -> Window {
        let id = self.x.generate_id().unwrap();
        let (depth, visual) = (x11rb::COPY_DEPTH_FROM_PARENT, x11rb::COPY_FROM_PARENT);
        let (kind, plain) = (WindowClass::INPUT_OUTPUT, CreateWindowAux::new().override_redirect(1));
        self.x.create_window(depth, id, inside, x, y, width, height, 0, kind, visual, &plain).unwrap();
        self.x.map_window(id).unwrap();
        self.x.flush().unwrap();
        id
    }

    fn fake(&self, kind: u8, detail: u8, [x, y]: [i16; 2]) {
        self.x.xtest_fake_input(kind, detail, 0, self.root, x, y, 0).unwrap();
        self.x.flush().unwrap();
    }

    fn by(&self, by: [i16; 2]) {
        self.fake(xproto::MOTION_NOTIFY_EVENT, 1, by);
    }

    fn click(&self) {
        self.fake(xproto::BUTTON_PRESS_EVENT, 1, [0, 0]);
        self.fake(xproto::BUTTON_RELEASE_EVENT, 1, [0, 0]);
    }

    /// Where the server has the pointer, from the corner of a window.
    fn truth(&self, window: Window) -> [f32; 2] {
        let there = self.x.query_pointer(window).unwrap().reply().unwrap();
        [there.win_x.into(), there.win_y.into()]
    }
}

struct Mouse {
    _capture: Box<dyn Capture>,
    reports: Receiver,
}

impl Mouse {
    fn all(&mut self) -> Vec<Report> {
        std::thread::sleep(Duration::from_millis(60));
        let mut all = Vec::new();
        self.reports.drain(now_ns(), |report| all.push(report));
        all
    }
}

fn mouse(window: Window) -> Mouse {
    let window = RawWindowHandle::Xlib(XlibWindowHandle::new(window.into()));
    let display = RawDisplayHandle::Xlib(XlibDisplayHandle::new(None, 0));
    let (mut capture, reports) = aim_input::open(window, display, Backend::Auto).unwrap();
    capture.set_mode(Mode::Point).unwrap();
    Mouse { _capture: capture, reports }
}

fn places(all: &[Report]) -> Vec<[f32; 2]> {
    let place = |r: &Report| if let Kind::Place { x, y } = r.kind { Some([x, y]) } else { None };
    all.iter().filter_map(place).collect()
}

fn presses(all: &[Report]) -> usize {
    all.iter().filter(|r| matches!(r.kind, Kind::Button { button: 0, down: true })).count()
}

#[test]
fn a_report_says_where_the_pointer_is_and_a_press_whose_it_is() {
    let Some(s) = Screen::start() else { return };
    // As a window manager has it: the game's window in one of its own.
    let frame = s.window(s.root, [100, 50], [800, 600]);
    let game = s.window(frame, [4, 24], [792, 570]);
    s.fake(xproto::MOTION_NOTIFY_EVENT, 0, [300, 300]);
    let mut mouse = mouse(game);
    // An idle reader looks up five times a second.
    std::thread::sleep(Duration::from_millis(250));
    assert_eq!(places(&mouse.all()), [s.truth(game)], "before anything moves");

    each_report_has_its_place(&s, game, &mut mouse);
    a_click_has_the_place_of_its_time(&s, game, &mut mouse);
    how_long_it_takes(&s, &mut mouse);

    // Something lies above the game.
    let above = s.window(s.root, [250, 250], [200, 200]);
    s.fake(xproto::MOTION_NOTIFY_EVENT, 0, [300, 300]);
    s.click();
    assert_eq!(presses(&mouse.all()), 0, "it went to the other window");
    s.x.destroy_window(above).unwrap();
    s.click();
    let all = mouse.all();
    assert_eq!(presses(&all), 1);
    let ups = all.iter().filter(|r| matches!(r.kind, Kind::Button { down: false, .. })).count();
    assert_eq!(ups, 1);
}

fn each_report_has_its_place(s: &Screen, game: Window, mouse: &mut Mouse) {
    let mut wanted = Vec::new();
    for i in 0..60i16 {
        s.by([i % 7 + 1, 2 - i % 5]);
        wanted.push(s.truth(game));
        std::thread::sleep(Duration::from_millis(1));
    }
    let all = mouse.all();
    let places = places(&all);
    assert_eq!(places.len(), 60);
    // Of two that were read together the first may be half a pixel off.
    let far = |(a, b): (&[f32; 2], &[f32; 2])| (a[0] - b[0]).abs().max((a[1] - b[1]).abs());
    assert!(places.iter().zip(&wanted).map(far).all(|far| far <= 1.0), "{places:?} {wanted:?}");
    let counts = all.iter().filter(|r| matches!(r.kind, Kind::Motion { .. })).count();
    assert_eq!(counts, 60, "the counts come too");
}

/// Movements and a click right behind each other: the reader takes them together.
fn a_click_has_the_place_of_its_time(s: &Screen, game: Window, mouse: &mut Mouse) {
    for _ in 0..20 {
        let before = s.truth(game);
        s.by([10, 0]);
        s.click();
        s.by([20, 5]);
        s.by([-30, -5]);
        assert_eq!(s.truth(game), before);
        let all = mouse.all();
        let down = all.iter().position(|r| matches!(r.kind, Kind::Button { down: true, .. })).unwrap();
        let place = places(&all[..down]).pop().unwrap_or(before);
        assert!((place[0] - before[0] - 10.0).abs() <= 1.0, "{before:?} {all:?}");
        assert!(all.windows(2).all(|w| w[0].t <= w[1].t), "in order");
        assert_eq!(places(&all).pop().unwrap_or(before), before);
    }
}

fn how_long_it_takes(s: &Screen, mouse: &mut Mouse) {
    let mut took = Vec::new();
    for i in 0..200 {
        let sent = now_ns();
        s.by([if i % 2 == 0 { 3 } else { -3 }, 0]);
        let mut came = None;
        while came.is_none() && now_ns() - sent < 50_000_000 {
            mouse.reports.drain(now_ns(), |r| {
                if matches!(r.kind, Kind::Place { .. }) {
                    came = Some(now_ns());
                }
            });
            std::hint::spin_loop();
        }
        took.push(came.expect("a place") - sent);
        std::thread::sleep(Duration::from_millis(1));
    }
    took.sort_unstable();
    println!("from the server to the queue: {} us, 1 in 100 more than {} us", took[100] / 1000, took[198] / 1000);
}
