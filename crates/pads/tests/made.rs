//! Controllers made of code, through SDL, its thread and everything after it, as real ones come.

use std::time::{Duration, Instant};

use aim_pad::{Axis, Button as Real, Id};
use aim_rt::clock::now_ns;
use aim_sdl::made;
use ig_pads::assist::Near;
use ig_pads::{Act, Button, Controllers, Family, Feel, For, Kind, Laid, Look, Move, News, Play, Press, Way};
use serde_json::json;

const SONY: (u16, u16) = (0x054c, 0x0ce6);
const XBOX: (u16, u16) = (0x045e, 0x0b13);

/// A match that writes down what the hands do.
#[derive(Default)]
struct Match {
    yaw: f64,
    pitch: f64,
    way: [f64; 2],
    did: Vec<(Press, bool, u64, f64)>,
    acts: Vec<Act>,
}

impl Play for Match {
    fn look(&self) -> Look {
        Look { pitch: self.pitch, scale: 1.0, ..Look::default() }
    }
    fn near(&self, _: &mut dyn FnMut(&Near)) {}
    fn turn(&mut self, right: f64, down: f64) {
        (self.yaw, self.pitch) = (self.yaw - right, self.pitch - down);
    }
    fn walk(&mut self, way: [f64; 2]) {
        self.way = way;
    }
    fn press(&mut self, what: Press, down: bool, at: u64) {
        self.did.push((what, down, at, self.yaw));
    }
    fn act(&mut self, what: Act) {
        self.acts.push(what);
    }
    fn let_go(&mut self) {}
}

struct Town {
    pads: Controllers,
    game: Match,
    what: For,
    moves: Vec<Move>,
    news: Vec<News>,
}

impl Town {
    fn frame(&mut self) {
        std::thread::sleep(Duration::from_millis(4));
        self.pads.hear(now_ns(), self.what);
        self.news.extend(self.pads.news());
        if self.what == For::Play {
            self.pads.play(&mut self.game);
        } else {
            self.moves.extend(self.pads.moves());
        }
    }

    fn until(&mut self, what: &str, mut done: impl FnMut(&mut Town) -> bool) {
        let begun = Instant::now();
        while !done(self) {
            assert!(begun.elapsed() < Duration::from_secs(4), "{what}");
            self.frame();
        }
    }

    fn go_on(&mut self, frames: usize) {
        (0..frames).for_each(|_| self.frame());
    }

    fn plug(&mut self, name: &str, (vendor, product): (u16, u16), gyro: bool) -> Id {
        let begun = Instant::now();
        loop {
            if let Some(id) = made::plug(name, vendor, product, gyro) {
                // It can be moved once SDL's own thread has opened it.
                self.go_on(60);
                return id;
            }
            assert!(begun.elapsed() < Duration::from_secs(4), "SDL does not start");
            self.frame();
        }
    }

    fn tap(&mut self, pad: Id, button: Real) {
        assert!(made::button(pad, button, true));
        self.go_on(8);
        assert!(made::button(pad, button, false));
        self.go_on(8);
    }
}

/// One test, for there is one SDL.
#[test]
fn a_controller_plays_a_match_turns_a_page_and_is_pulled_out() {
    let mut t =
        Town { pads: Controllers::default(), game: Match::default(), what: For::Menus, moves: vec![], news: vec![] };
    t.pads.listen();
    let pad = t.plug("Xbox Wireless Controller", XBOX, false);
    assert!(!t.pads.is_on(), "it lies there, and nobody touched it");

    // --- a page. The first press only shows where you are.
    t.tap(pad, Real::South);
    assert!(t.pads.is_on() && t.pads.family() == Family::Xbox && t.pads.kind() == Kind::Xbox);
    assert_eq!(std::mem::take(&mut t.moves), [Move::Here]);
    t.tap(pad, Real::Down);
    t.tap(pad, Real::South);
    t.tap(pad, Real::RightShoulder);
    t.tap(pad, Real::East);
    let down = Move::Go { way: Way::Down, cross: true, held: false };
    assert_eq!(std::mem::take(&mut t.moves), [down, Move::Yes, Move::Tab(1), Move::No]);
    // Held it goes on, quicker and quicker.
    made::axis(pad, Axis::LeftY, 1.0);
    t.until("held, it goes on", |t| t.moves.len() > 4);
    made::axis(pad, Axis::LeftY, 0.0);
    t.go_on(10);
    let went = std::mem::take(&mut t.moves);
    assert!(matches!(went[0], Move::Go { way: Way::Down, cross: false, held: false }), "{went:?}");
    // How far it scrolls is the menu's own test: here it begins and ends.
    made::axis(pad, Axis::RightY, 1.0);
    t.until("the right stick scrolls", |t| t.moves.iter().any(|m| matches!(m, Move::Scroll(by) if *by > 0.0)));
    made::axis(pad, Axis::RightY, 0.0);
    t.until("and it stops", |t| {
        t.moves.clear();
        t.frame();
        t.moves.is_empty()
    });

    // --- a match. What was down when it began does nothing in it.
    made::button(pad, Real::South, true);
    t.go_on(8);
    t.what = For::Play;
    t.go_on(8);
    made::button(pad, Real::South, false);
    t.go_on(8);
    assert_eq!(t.game.did, [], "the A that said Play is no jump");
    t.tap(pad, Real::South);
    let did: Vec<_> = t.game.did.drain(..).map(|d| (d.0, d.1)).collect();
    assert_eq!(did, [(Press::Jump, true), (Press::Jump, false)]);
    made::axis(pad, Axis::LeftX, 1.0);
    t.until("the left stick walks", |t| t.game.way == [1.0, 0.0]);
    made::axis(pad, Axis::LeftX, 0.0);

    // A shot goes where the stick had turned the view by then, and knows when. A busy machine may
    // leave the thread that hears the controller waiting, so one that was heard late is fired again.
    let fired = (0..20).any(|_| {
        t.game.did.clear();
        made::axis(pad, Axis::RightX, 1.0);
        t.go_on(50);
        let before = now_ns();
        made::axis(pad, Axis::RightTrigger, 1.0);
        std::thread::sleep(Duration::from_millis(60));
        let after = now_ns();
        t.frame();
        t.until("the trigger fires", |t| !t.game.did.is_empty());
        let (what, down, at, yaw) = t.game.did[0];
        let (turned, read) = (yaw - t.game.yaw, now_ns());
        made::axis(pad, Axis::RightX, 0.0);
        made::axis(pad, Axis::RightTrigger, 0.0);
        t.go_on(8);
        assert!(what == Press::Fire && down && at >= before);
        if at >= before + 20_000_000 {
            return false;
        }
        // 260 degrees a second and 160 more against the edge, up to whenever the frame came to read it.
        let [least, most] = [after, read].map(|to| (420.0 * (to - at) as f64 / 1e9).to_radians());
        assert!((least * 0.65..most * 1.35).contains(&turned), "{turned} since the press, not {least} to {most}");
        true
    });
    assert!(fired, "no press is heard in time");
    t.game.did.clear();
    let sample = t.pads.took().expect("the server hears where the stick was");
    assert!(sample.x > 0.1 && sample.took > 0.1, "{sample:?}");

    // What is felt reaches the motors.
    t.pads.feel(Feel::Kill, 1.0);
    t.until("it shakes", |_| made::shakes()[0] > 0.5);

    // --- pulled out: to the pause menu, and the feet stop.
    made::axis(pad, Axis::LeftX, 1.0);
    t.until("it walks", |t| t.game.way[0] == 1.0);
    made::unplug(pad);
    t.until("it is missed", |t| t.news == [News::Gone]);
    assert!(!t.pads.is_on() && t.pads.words() == Some(("Controller disconnected", true)));
    t.frame();
    assert_eq!(t.game.way, [0.0; 2]);
    t.what = For::Menus;
    t.news.clear();
    // Another one, of another maker: one press goes on, and does nothing else.
    let pad = t.plug("DualSense Wireless Controller", SONY, true);
    assert_eq!(t.pads.words(), Some(("Press a button", true)));
    t.moves.clear();
    made::button(pad, Real::South, true);
    t.until("it goes on", |t| t.news == [News::Again]);
    assert!(t.moves.is_empty() && t.pads.words().is_none() && t.pads.family() == Family::PlayStation);
    t.what = For::Play;
    t.go_on(5);
    made::button(pad, Real::South, false);
    t.go_on(5);
    assert!(t.game.did.is_empty());

    // --- its own setup, and its sensor.
    t.pads.set(&json!({ "by": { "playstation": { "gyro": true, "gyroTurn": 2, "rumble": false } } }));
    assert!(t.pads.setup().gyro);
    let still = [0.0, 9.80665, 0.0];
    let mut clock = 1_000_000_000u64;
    let mut turn = |t: &mut Town, reports: usize, dps: f32| {
        for _ in 0..reports {
            clock += 4_000_000;
            made::turned(pad, clock, [0.0, dps.to_radians(), 0.0], still);
            t.frame();
        }
        t.go_on(5);
    };
    turn(&mut t, 30, 0.0);
    let yaw = t.game.yaw;
    // To the left at 90 degrees a second for 0.2 s, by the controller's own clock.
    turn(&mut t, 50, 90.0);
    let turned = (t.game.yaw - yaw).to_degrees();
    assert!((turned - 2.0 * 18.0).abs() < 1.5, "18 degrees in the hands are 36 in the match: {turned}");
    assert_eq!(t.pads.took(), None, "nothing is said about a stick while the hands turn the view");
    t.pads.calibrate();
    turn(&mut t, 240, 0.4);
    assert_eq!(t.pads.laid(), Laid::Done, "on the table it finds out what it says at rest");
    let yaw = t.game.yaw;
    turn(&mut t, 100, 0.4);
    assert!((t.game.yaw - yaw).abs() < 1e-4, "and then it says nothing");

    // --- the mouse takes over, from eight counts on.
    assert!(!t.pads.mouse(5.0) && t.pads.is_on());
    assert!(t.pads.mouse(5.0) && !t.pads.is_on());
    // And a question for a button gets the next one.
    t.what = For::Menus;
    t.go_on(3);
    t.pads.ask(Some(6.0));
    t.moves.clear();
    made::button(pad, Real::Touchpad, true);
    let mut asked = None;
    t.until("the question is answered", |t| {
        asked = asked.or(t.pads.asked());
        asked.is_some()
    });
    assert_eq!((asked, t.moves.len()), (Some(Button::Touch), 0));
}
