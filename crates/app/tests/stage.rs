//! A whole game without a window: the mouse and the keys go in as the window would hand them over.

use aim_input::{LEFT, RIGHT, Sender};
use aim_rt::clock::now_ns;
use aim_ui::input::{Code, Event, KeyPress, NamedKey};
use ig_net::Status;
use ig_net::message::Mode;
use instagib::bots::Stand;
use instagib::menu::{Ask, Page};
use instagib::picture;
use instagib::play::{News, Who};
use instagib::settings::Settings;
use instagib::stage::{Stage, Wish};

const FRAME: f64 = 1.0 / 240.0;
/// Until the first shot of a match alone.
const WARM_UP: f64 = 3.05;

struct Table {
    stage: Stage,
    mouse: Sender,
    now: u64,
}

impl Table {
    fn new() -> Table {
        // The plain picture: this is about the game, and other tests want the machine, too.
        // And no server: nobody plays on the real one from here.
        let server = "ws://127.0.0.1:9/ws/instagib".into();
        let settings = Settings { server, fine: false, map: "causeway".into(), bots: 3.0, ..Settings::default() };
        let (stage, mouse) = picture::stage(settings, (640, 360)).expect("a graphics card");
        Table { stage, mouse, now: now_ns() }
    }

    fn frames(&mut self, seconds: f64) {
        for _ in 0..(seconds / FRAME).ceil() as u32 {
            self.now += (FRAME * 1e9) as u64;
            self.stage.read_mouse(self.now);
            self.stage.step(FRAME, self.now).unwrap();
        }
    }

    fn key(&mut self, code: Code, down: bool) {
        let named = if code == Code::Escape { NamedKey::Escape } else { NamedKey::Unidentified };
        self.stage.event(Event::Key(KeyPress { code, down, ..KeyPress::named(named) }));
    }

    fn tap(&mut self, code: Code) {
        self.key(code, true);
        self.key(code, false);
    }

    fn holds(&mut self) -> Vec<bool> {
        let held = self.stage.wishes.iter().filter_map(|w| if let Wish::Hold(on) = w { Some(*on) } else { None });
        let held = held.collect();
        self.stage.wishes.clear();
        held
    }
}

#[test]
fn a_match_from_the_menu_and_back() {
    let mut t = Table::new();
    t.frames(0.2);
    assert_eq!(t.stage.menu.page, Page::Home);
    // Behind the menu the mouse turns nobody and shoots nobody.
    let before = t.stage.game.me.yaw;
    t.mouse.motion(t.now, 500.0, 0.0);
    t.mouse.button(t.now, LEFT, true);
    t.mouse.button(t.now, LEFT, false);
    t.frames(0.1);
    assert_eq!(t.stage.game.me.yaw, before);

    t.stage.with_bots(Mode::Ffa).unwrap();
    assert_eq!((t.stage.menu.page, t.holds()), (Page::Match, vec![true]));
    t.stage.game.solo.as_mut().unwrap().away(1e9);
    t.frames(WARM_UP);

    // A thousand counts to the right at 2.5 are 55 degrees, however many reports they came in.
    let before = t.stage.game.me.yaw;
    for _ in 0..1000 {
        t.mouse.motion(t.now, 1.0, 0.0);
    }
    t.frames(FRAME);
    let turned = (t.stage.game.me.yaw - before).to_degrees();
    assert!((turned + 55.0).abs() < 1e-6, "{turned}");

    // Walking, and a jump shorter than a tick. From a place with room before it.
    let from = t.stage.game.world.map.head.spawn;
    t.stage.game.put(from);
    t.stage.game.me.yaw = before - 55f64.to_radians();
    t.key(Code::KeyW, true);
    t.frames(0.5);
    t.tap(Code::Space);
    t.frames(0.1);
    assert!(t.stage.game.me.pos[1] > from[1] + 0.3, "it jumped");
    t.key(Code::KeyW, false);
    t.frames(1.5);
    let to = t.stage.game.me.pos;
    assert!((to[0] - from[0]).hypot(to[2] - from[2]) > 2.0, "{from:?} to {to:?}");
    t.frames(0.3);
    assert_eq!(t.stage.game.me.pos, to, "and it stands again");

    // The pause lets go of the mouse and of the keys.
    t.key(Code::KeyW, true);
    t.tap(Code::Escape);
    assert_eq!((t.stage.menu.page, t.holds()), (Page::Pause, vec![false]));
    t.frames(0.4);
    let stood = t.stage.game.me.pos;
    t.frames(0.4);
    assert_eq!(t.stage.game.me.pos, stood);
    t.tap(Code::Escape);
    t.frames(0.1);
    assert_eq!((t.stage.menu.page, t.holds()), (Page::Match, vec![true]));
    // Another window took the mouse.
    t.stage.lost_hold();
    assert_eq!(t.stage.menu.page, Page::Pause);
}

/// The button goes down in the middle of a flick: the shot goes where the mouse was then, not
/// where the frame found it later.
#[test]
fn a_shot_goes_where_the_mouse_was() {
    let mut t = Table::new();
    t.stage.with_bots(Mode::Ffa).unwrap();
    t.stage.game.solo.as_mut().unwrap().away(1e9);
    t.frames(WARM_UP);
    let yaw = t.stage.game.me.yaw;
    t.mouse.motion(t.now, 200.0, 0.0);
    t.mouse.button(t.now, LEFT, true);
    t.mouse.motion(t.now, 300.0, 0.0);
    t.mouse.button(t.now, LEFT, false);
    t.now += 1;
    t.stage.read_mouse(t.now);
    let shots: Vec<_> = t.stage.game.news.iter().filter(|n| matches!(n, News::Shot { by: Who::Me, .. })).collect();
    let [News::Shot { from, to, .. }] = shots[..] else { panic!("{shots:?}") };
    let shot = (from[0] - to[0]).atan2(from[2] - to[2]);
    let off = |a: f64, b: f64| {
        ((a - b + 9.0 * std::f64::consts::PI) % std::f64::consts::TAU - std::f64::consts::PI).to_degrees()
    };
    assert!((off(shot, yaw) + 11.0).abs() < 1e-3, "{}", off(shot, yaw));
    assert!((off(t.stage.game.me.yaw, yaw) + 27.5).abs() < 1e-6);
    // The gun is empty now, and holding the button does nothing more.
    t.mouse.button(t.now, LEFT, true);
    t.frames(2.0);
    assert!(t.stage.game.reload <= 0.0, "it shot by itself");
    t.mouse.button(t.now, RIGHT, true);
    t.frames(0.1);
}

/// A mouse that reports 8000 times a second: more than thirty reports in a frame, a click in the
/// middle of them, and not one is lost or late.
#[test]
fn eight_thousand_reports_a_second() {
    let mut t = Table::new();
    t.stage.with_bots(Mode::Ffa).unwrap();
    t.stage.game.solo.as_mut().unwrap().away(1e9);
    t.frames(WARM_UP);
    let turn = t.stage.settings.turn();
    let from = t.stage.game.me.yaw;
    let (mut at, mut sent, mut shots) = (0.0, 0u64, 0);
    for frame in 0..720 {
        let begun = t.now;
        t.now += (FRAME * 1e9) as u64;
        let mut clicked = None;
        while begun + sent % 33 * 125_000 < t.now && sent < (frame + 1) * 33 {
            let dx = ((sent as f64 * 0.001).sin() * 9.0).round();
            at += dx;
            let when = begun + sent % 33 * 125_000;
            t.mouse.motion(when, dx, 0.0);
            sent += 1;
            if frame % 300 == 7 && sent % 33 == 15 {
                t.mouse.button(when, LEFT, true);
                t.mouse.button(when, LEFT, false);
                clicked = Some(at);
            }
        }
        t.stage.read_mouse(t.now);
        if let Some(at) = clicked {
            let (yaw, _) = t.stage.game.shot.take().expect("a shot");
            assert!((yaw - (from - at * turn)).abs() < 1e-9, "{yaw}");
            shots += 1;
        }
        t.stage.step(FRAME, t.now).unwrap();
    }
    assert!((t.stage.game.me.yaw - (from - at * turn)).abs() < 1e-9);
    assert_eq!((sent, shots), (720 * 33, 3));
    assert!(t.stage.menu.mouse_hz.is_some_and(|hz| hz == 8000.0), "{:?}", t.stage.menu.mouse_hz);
}

#[test]
fn a_kill_counts_and_is_shown() {
    let mut t = Table::new();
    t.stage.with_bots(Mode::Ffa).unwrap();
    t.frames(WARM_UP);
    let game = &mut t.stage.game;
    game.solo.as_mut().unwrap().only(1);
    // Right in front of us, seen before it is shot at.
    let me = game.me.pos;
    let dir = ig_sim::view_dir(game.me.yaw, 0.0);
    let feet = [me[0] + dir[0] * 1.5, me[1], me[2] + dir[2] * 1.5];
    game.solo.as_mut().unwrap().put(0, Stand { feet, ..Stand::default() });
    t.stage.game.step_time(0.0, t.now, &mut Default::default);
    t.mouse.button(t.now, LEFT, true);
    t.now += 1;
    t.stage.read_mouse(t.now);
    let news = &t.stage.game.news;
    assert!(news.iter().any(|n| matches!(n, News::Kill { killer: Who::Me, victim: Who::Bot(0), .. })), "{news:?}");
    assert!(news.iter().any(|n| matches!(n, News::Medal(instagib::medals::Medal::FirstBlood, 1))), "{news:?}");
    assert_eq!(t.stage.game.frags, 1);
    t.frames(0.1);
    assert!(t.stage.game.people().is_empty(), "it is gone until it comes back");
    t.frames(3.0);
    assert_eq!(t.stage.game.people().len(), 1);
}

/// Presses whatever has these words on it.
fn press_words(t: &mut Table, words: &str) {
    t.frames(0.3);
    let written = t.stage.ui.written();
    let at = written.iter().find(|w| w.0 == words).unwrap_or_else(|| panic!("no {words} in {written:?}")).1;
    t.stage.event(Event::PointerMoved(aim_ui::prelude::vec2(at.x + 9.0, at.y + 4.0)));
    t.frames(FRAME);
    t.stage.event(Event::PointerDown(aim_ui::input::MouseButton::Left));
    t.frames(FRAME);
    t.stage.event(Event::PointerUp(aim_ui::input::MouseButton::Left));
    t.frames(0.1);
}

/// Alone there is no vote: the page waits, and "Play again" is the same once more.
#[test]
fn a_match_alone_ends_on_its_page_and_can_be_played_again() {
    let mut t = Table::new();
    t.stage.with_bots(Mode::Ffa).unwrap();
    t.frames(WARM_UP);
    let map = t.stage.game.world.map.head.id.clone();
    t.stage.game.frags = 24;
    t.stage.game.over(Who::Me);
    t.frames(0.1);
    assert!(t.stage.game.vote.as_ref().is_some_and(|v| v.won && v.maps.is_empty()));
    assert_eq!(t.stage.menu.page, Page::Results);
    t.frames(20.0);
    assert_eq!(t.stage.menu.page, Page::Results, "nobody is sent anywhere");
    t.stage.resize(1440, 810, 1.0);
    t.stage.ui.written();
    press_words(&mut t, "Play again");
    let game = &t.stage.game;
    assert!(game.vote.is_none() && game.world.map.head.id == map, "{}", game.world.map.head.id);
    assert_eq!((game.frags, game.bots().len(), t.stage.menu.page), (0, 3, Page::Match));
    // And from there to the first page, where the same street always is.
    t.stage.page(Page::Pause);
    t.tap(Code::Escape);
    t.frames(0.1);
    assert_eq!(t.stage.menu.page, Page::Match);
}

/// Two bots behind each other, seen from us, which run nowhere and shoot nobody.
fn line_up(t: &mut Table) {
    let game = &mut t.stage.game;
    let solo = game.solo.as_mut().unwrap();
    solo.only(2);
    let me = game.me.pos;
    let dir = ig_sim::view_dir(game.me.yaw, 0.0);
    for (i, far) in [1.2, 2.2].into_iter().enumerate() {
        solo.squad.bots[i].alive = true;
        solo.put(i, Stand { feet: std::array::from_fn(|i| me[i] + dir[i] * far), ..Stand::default() });
    }
    t.stage.game.step_time(0.0, t.now, &mut Default::default);
}

#[test]
fn before_the_start_nobody_moves() {
    let mut t = Table::new();
    t.stage.with_bots(Mode::Ffa).unwrap();
    let game = &t.stage.game;
    let (from, bots) = (game.me.pos, game.bots().iter().map(|b| b.brain.pos).collect::<Vec<_>>());
    t.key(Code::KeyW, true);
    t.tap(Code::Space);
    t.mouse.motion(t.now, 300.0, 0.0);
    let yaw = t.stage.game.me.yaw;
    t.frames(2.5);
    let game = &t.stage.game;
    assert_eq!(game.me.pos, from);
    assert_eq!(game.bots().iter().map(|b| b.brain.pos).collect::<Vec<_>>(), bots);
    assert!(game.me.yaw != yaw, "but one may look around");
    t.frames(1.5);
    let game = &t.stage.game;
    assert!(game.me.pos != from && game.bots().iter().zip(&bots).any(|(b, from)| b.brain.pos != *from));
}

/// A press in the last moment of the reload counts, and goes where we look once the gun is ready.
#[test]
fn a_press_a_moment_too_early_still_shoots() {
    let mut t = Table::new();
    t.stage.with_bots(Mode::Ffa).unwrap();
    t.stage.game.solo.as_mut().unwrap().away(1e9);
    t.frames(WARM_UP);
    t.mouse.button(t.now, LEFT, true);
    t.mouse.button(t.now, LEFT, false);
    t.frames(FRAME);
    let first = t.stage.game.shots;
    assert_eq!(first, 1);
    // Half a second early is no press at all.
    t.frames(0.6);
    t.mouse.button(t.now, LEFT, true);
    t.mouse.button(t.now, LEFT, false);
    t.frames(0.48);
    assert_eq!(t.stage.game.shots, 1);
    t.mouse.button(t.now, LEFT, true);
    t.mouse.button(t.now, LEFT, false);
    t.mouse.motion(t.now, 400.0, 0.0);
    t.frames(0.2);
    let game = &t.stage.game;
    assert_eq!(game.shots, 2);
    assert!((game.shot.unwrap().0 - game.me.yaw).abs() < 1e-12, "where we look by then");
    t.frames(2.0);
    assert_eq!(t.stage.game.shots, 2, "and only once");
}

/// A key and the mouse in one frame: each finds what the other did before it.
#[test]
fn keys_and_mouse_keep_their_order() {
    let mut t = Table::new();
    t.stage.settings.keys.set(instagib::settings::Action::Fire, 1, Some(aim_ui::widgets::Bind::Key(Code::KeyF)));
    t.stage.with_bots(Mode::Ffa).unwrap();
    t.stage.game.solo.as_mut().unwrap().away(1e9);
    t.frames(WARM_UP);
    let (yaw, turn) = (t.stage.game.me.yaw, t.stage.settings.turn());
    let press = KeyPress { code: Code::KeyF, down: true, ..KeyPress::named(NamedKey::Unidentified) };
    t.mouse.motion(t.now + 1_000, 100.0, 0.0);
    t.stage.hear(Event::Key(press), t.now + 2_000);
    t.mouse.motion(t.now + 3_000, 100.0, 0.0);
    t.now += 4_000;
    t.stage.read_mouse(t.now);
    let (shot, now) = t.stage.game.shot.expect("a shot");
    assert!((yaw - shot - 100.0 * turn).abs() < 1e-9 && (yaw - now - 200.0 * turn).abs() < 1e-9);
}

#[test]
fn a_shot_goes_through_everybody() {
    let mut t = Table::new();
    t.stage.with_bots(Mode::Ffa).unwrap();
    t.frames(WARM_UP);
    line_up(&mut t);
    t.mouse.button(t.now, LEFT, true);
    t.stage.read_mouse(t.now);
    let game = &t.stage.game;
    assert_eq!((game.frags, game.shots, game.hits), (2, 1, 1));
    assert_eq!(game.news.iter().filter(|n| matches!(n, News::Hit { .. })).count(), 1);
}

#[test]
fn alone_the_match_waits_behind_a_page() {
    let mut t = Table::new();
    t.stage.with_bots(Mode::Ffa).unwrap();
    t.frames(WARM_UP + 1.0);
    t.tap(Code::Escape);
    let places = |t: &Table| t.stage.game.bots().iter().map(|b| b.brain.pos).collect::<Vec<_>>();
    let before = places(&t);
    t.frames(1.0);
    assert_eq!(places(&t), before);
    t.tap(Code::Escape);
    t.frames(0.5);
    assert_ne!(places(&t), before);
}

/// `PICTURES=folder` keeps what is seen on the way.
fn table_with_pictures() -> (Table, impl Fn(&mut Table, &str)) {
    let folder = std::env::var("PICTURES").ok();
    let mut t = Table::new();
    if folder.is_some() {
        t.stage.resize(1440, 810, 1.0);
        t.stage.complete = true;
    }
    let picture = move |t: &mut Table, name: &str| {
        let Some(folder) = &folder else { return };
        let frame = t.stage.presenter.begin().unwrap().unwrap();
        t.stage.draw(frame);
        let to = std::path::Path::new(folder).join(name);
        t.stage.presenter.offscreen_target().unwrap().save_png(&t.stage.gpu, &to).unwrap();
    };
    (t, picture)
}

/// Alone with bots until `frags` of them have fallen to us one after the other, and with the last of them
/// the match is over.
fn fight(frags: u16) -> (Table, impl Fn(&mut Table, &str)) {
    let (mut t, picture) = table_with_pictures();
    t.stage.with_bots(Mode::Ffa).unwrap();
    t.frames(WARM_UP);
    t.stage.game.spared = true;
    t.frames(4.0);
    t.stage.game.frags = 25 - frags;
    for _ in 0..frags {
        t.frames(1.3);
        let alive = t.stage.game.bots().iter().position(|b| b.alive).expect("one of three is back");
        let game = &mut t.stage.game;
        let (feet, yaw) = (game.me.pos, game.me.yaw);
        let at = [feet[0] - yaw.sin() * 6.0, feet[1], feet[2] - yaw.cos() * 6.0];
        // It has stood there for a moment: what was written down has to show that.
        for _ in 0..40 {
            let solo = t.stage.game.solo.as_mut().unwrap();
            solo.put(alive, Stand { feet: at, yaw: yaw + 2.6, pitch: 0.0 });
            t.frames(FRAME);
        }
        t.stage.game.me.pitch = -0.1;
        t.frames(FRAME);
        assert!(t.stage.game.fire(), "the gun is ready");
    }
    (t, picture)
}

#[test]
fn a_match_ends_with_its_last_kill_the_winner_and_the_play() {
    let (mut t, picture) = fight(3);
    t.frames(FRAME);
    assert!(t.stage.game.vote.is_some() && t.stage.game.filming(), "{} kills", t.stage.game.frags);
    let (mut parts, mut seconds) = (Vec::new(), 0.0);
    let (mut hit, mut outside) = (0, false);
    while t.stage.menu.page == Page::Match && seconds < 30.0 {
        t.frames(0.05);
        seconds += 0.05;
        let Some(s) = t.stage.game.showing() else { continue };
        if parts.last() != Some(&s.part) {
            parts.push(s.part);
        }
        (hit, outside) = (hit.max(s.hit), outside | s.outside);
        assert_eq!(s.star, Who::Me);
        if t.stage.complete && ((seconds / 0.05) as u32).is_multiple_of(8) {
            picture(&mut t, &format!("reel-{:04.1}-{:?}.png", seconds, s.part));
        }
    }
    use ig_replay::finish::Part::*;
    assert_eq!(parts, [Final, Winner, Intro, Play]);
    assert!(hit == 3 && outside, "all three fell again: {hit}, {outside}");
    assert!((8.0..16.0).contains(&seconds), "{seconds}");
    assert_eq!(t.stage.menu.page, Page::Results);
}

/// The camera leaves our eyes, comes to them and stays there; in a ranked match it goes to where they
/// fired from, and nobody is to be seen there but a stand-in.
#[test]
fn the_camera_flies_to_whoever_got_us() {
    for ranked in [false, true] {
        let (mut t, picture) = table_with_pictures();
        t.stage.with_bots(Mode::Ffa).unwrap();
        t.stage.game.ranked = ranked;
        t.frames(WARM_UP + 1.0);
        let us = t.stage.game.me.pos;
        let eye = t.stage.game.eye();
        // It fires from behind a corner of ours, ten metres on, and walks away.
        let yaw = t.stage.game.me.yaw;
        let stood = [us[0] - yaw.sin() * 9.0, us[1], us[2] - yaw.cos() * 9.0];
        t.stage.game.solo.as_mut().unwrap().put(0, Stand { feet: stood, yaw: yaw + 3.1, pitch: 0.0 });
        t.frames(FRAME);
        t.stage.game.deaths = 0;
        t.stage.game.fall_to(Who::Bot(0));
        t.frames(FRAME);
        let far = |a: [f64; 3], b: [f64; 3]| (a[0] - b[0]).hypot(a[2] - b[2]);
        let first = t.stage.game.lens().expect("it has set out");
        assert!(far(first.eye, eye) < 0.2, "from our own eyes: {first:?}");
        let (mut last, mut most) = (first.eye, 0.0_f64);
        for i in 1..=9 {
            t.frames(0.25);
            let Some(lens) = t.stage.game.lens() else { break };
            most = most.max(far(last, lens.eye));
            last = lens.eye;
            picture(&mut t, &format!("chase-{}-{i}.png", if ranked { "ranked" } else { "live" }));
            if ranked {
                let people = t.stage.game.people();
                assert_eq!(people.len(), 1, "nobody's live body is drawn");
                assert!(far(people[0].feet, stood) < 0.4, "{:?} is not where they fired from", people[0].feet);
            }
        }
        let them = t.stage.game.people().iter().find(|p| p.who == Who::Bot(0)).expect("still there").feet;
        assert!((1.0..5.0).contains(&far(last, them)), "{last:?} is not with {them:?}");
        t.frames(0.5);
        assert!(t.stage.game.lens().is_none() && t.stage.game.alive());
    }
}

/// We see ourselves for once, and then our gun again.
#[test]
fn a_taunt_shows_ourselves() {
    let (mut t, picture) = table_with_pictures();
    t.stage.with_bots(Mode::Ffa).unwrap();
    t.stage.game.solo.as_mut().unwrap().away(1e9);
    t.frames(WARM_UP);
    t.stage.game.me.pitch = -0.1;
    assert!(t.stage.taunt());
    let mut seen = 0;
    for i in 0..14 {
        t.frames(0.25);
        picture(&mut t, &format!("taunt-{i:02}.png"));
        seen += u32::from(t.stage.game.ourselves().is_some_and(|us| us.1));
    }
    assert!(seen >= 5, "{seen}");
    assert!(!t.stage.game.taunting() && t.stage.game.lens().is_none() && t.stage.game.fire());
}

#[test]
fn a_press_skips_the_replays() {
    let (mut t, _) = fight(1);
    t.frames(1.5);
    assert!(t.stage.game.showing().is_some());
    t.tap(Code::Space);
    t.frames(1.0);
    let part = t.stage.game.showing().expect("the play comes next").part;
    assert_eq!(part, ig_replay::finish::Part::Intro);
    t.tap(Code::Space);
    t.frames(0.7);
    assert_eq!(t.stage.menu.page, Page::Results);
}

/// What comes next is chosen with the mouse, too, so it is a pointer until then.
#[test]
fn the_end_gives_the_pointer_back() {
    let mut t = Table::new();
    t.stage.with_bots(Mode::Ffa).unwrap();
    t.frames(WARM_UP);
    t.holds();
    t.stage.game.over(Who::Me);
    t.frames(0.1);
    assert_eq!((t.stage.menu.page, t.holds()), (Page::Results, vec![false]));
    t.stage.obey(Ask::Bots(Mode::Ffa)).unwrap();
    t.frames(0.1);
    assert_eq!((t.stage.menu.page, t.holds()), (Page::Match, vec![true]));
    assert!(t.stage.game.countdown() > 0.5, "and nothing of it is missed");
}

/// Whoever looks at the settings as it ends sees what came of it, and nobody gets to an empty street.
#[test]
fn no_page_hides_the_end_of_a_match() {
    let mut t = Table::new();
    t.stage.with_bots(Mode::Ffa).unwrap();
    t.frames(WARM_UP);
    t.stage.page(Page::Pause);
    t.stage.obey(Ask::Open(Page::Settings)).unwrap();
    t.stage.game.over(Who::Me);
    t.frames(0.2);
    assert_eq!(t.stage.menu.page, Page::Results, "out of the settings, which are kept as they are");
    t.stage.obey(Ask::Leave).unwrap();
    // Only who writes their password is not torn out of that.
    t.stage.with_bots(Mode::Ffa).unwrap();
    t.frames(WARM_UP);
    t.stage.obey(Ask::Open(Page::Account)).unwrap();
    t.stage.game.over(Who::Me);
    t.frames(0.2);
    assert_eq!(t.stage.menu.page, Page::Account);
    t.stage.obey(Ask::Back).unwrap();
    assert_eq!(t.stage.menu.page, Page::Results);
    t.stage.obey(Ask::Leave).unwrap();
    t.frames(0.1);
    assert_eq!(t.stage.menu.page, Page::Home);
    t.stage.with_bots(Mode::Ffa).unwrap();
    assert_eq!(t.stage.menu.page, Page::Match, "and nothing of it is left");
}

/// A ranked match that was made waits for us, and nothing else gets in before it.
#[test]
fn nothing_gets_between_us_and_a_ranked_match() {
    let mut t = Table::new();
    t.stage.obey(Ask::Duel("r1".into())).unwrap();
    for ask in [Ask::Join("r2".into()), Ask::Watch("r2".into()), Ask::Online(None), Ask::Bots(Mode::Ffa), Ask::Leave] {
        t.stage.obey(ask).unwrap();
        assert!(t.stage.menu.waiting && t.stage.menu.page == Page::Home);
    }
    t.stage.follow(instagib::link::Link::Join("r3".into())).unwrap();
    t.frames(1.0);
    assert!(t.stage.menu.waiting && t.stage.menu.trouble.is_none(), "{:?}", t.stage.menu.trouble);
    // Nobody waits for ever, and there is no server at all here.
    t.frames(51.0);
    // Windows tries a dead address for seconds of its own before it says so.
    let begin = std::time::Instant::now();
    while t.stage.menu.waiting && begin.elapsed().as_secs() < 15 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        t.frames(0.02);
    }
    assert!(!t.stage.menu.waiting && t.stage.menu.trouble.is_some());
    t.stage.with_bots(Mode::Ffa).unwrap();
    assert_eq!(t.stage.menu.page, Page::Match);
}

/// What is playing stands on the first page and in the pause, and in a match for as long as it is new.
#[test]
fn the_song_is_named() {
    let (mut t, picture) = table_with_pictures();
    let song = |since| instagib::menu::Song { name: "Loose Bolts".into(), on: true, since };
    t.stage.resize(1440, 810, 1.0);
    t.stage.ui.written();
    let named = |t: &mut Table, since: f32, name: &str| {
        t.stage.menu.song = Some(song(since));
        t.frames(0.1);
        picture(t, name);
        t.stage.ui.written().iter().any(|w| w.0 == "Loose Bolts")
    };
    assert!(named(&mut t, 60.0, "song-home.png"));
    t.stage.with_bots(Mode::Ffa).unwrap();
    t.frames(WARM_UP);
    assert!(named(&mut t, 1.0, "song-match.png") && !named(&mut t, 4.0, "song-later.png"));
    t.stage.page(Page::Pause);
    assert!(named(&mut t, 60.0, "song-pause.png"));
}

/// Into the range over its page: a drill is chosen, its robots fall, and out again.
#[test]
fn the_training_range_from_its_page_and_back() {
    let (mut t, picture) = table_with_pictures();
    t.stage.obey(Ask::Open(Page::Training)).unwrap();
    t.frames(0.5);
    picture(&mut t, "range-page.png");
    t.tap(Code::Digit1);
    t.frames(0.2);
    assert_eq!(t.stage.menu.page, Page::Match);
    assert_eq!(t.stage.game.world.map.head.id, "training");
    t.frames(4.0);
    let mut fell = 0;
    for i in 0..40 {
        // The nearest robot, right where the last tick left it.
        t.frames(0.25);
        let game = &mut t.stage.game;
        let eye = game.eye();
        let to = |p: &instagib::play::Person| -> [f64; 3] {
            std::array::from_fn(|i| p.feet[i] + [0.0, 1.0, 0.0][i] - eye[i])
        };
        let Some(d) = game.people().first().map(to) else { continue };
        (game.me.yaw, game.me.pitch) = ((-d[0]).atan2(-d[2]), d[1].atan2(d[0].hypot(d[2])));
        if i % 8 == 7 {
            t.frames(FRAME);
            picture(&mut t, &format!("range-{i:02}.png"));
        }
        if t.stage.game.fire() {
            fell += t.stage.game.news.iter().filter(|n| matches!(n, News::Out { .. })).count();
        }
    }
    assert!(fell >= 4, "{fell} robots");
    // Out of the drill again the signs are there, and the way through the first minute is shown.
    t.stage.others.range.range().unwrap().to_hub();
    t.stage.game.settle();
    for (i, yaw) in [0.0, 0.7, -0.7].into_iter().enumerate() {
        t.stage.game.me.yaw += yaw;
        t.frames(0.1);
        picture(&mut t, &format!("range-hub-{i}.png"));
    }
    t.stage.others.range.range().unwrap().begin();
    t.stage.game.settle();
    t.frames(0.5);
    picture(&mut t, "range-first.png");
    picture(&mut t, "range-end.png");
    t.tap(Code::Escape);
    t.frames(0.2);
    assert_eq!(t.stage.menu.page, Page::Pause);
    picture(&mut t, "range-pause.png");
    t.stage.obey(Ask::Leave).unwrap();
    t.frames(0.1);
    assert!(t.stage.menu.page == Page::Home && t.stage.game.range.is_none());
}

/// Whatever ends a match for us leads back to the first page, which says why.
#[test]
fn a_match_that_is_gone_ends_in_the_menu() {
    let mut t = Table::new();
    t.stage.with_bots(Mode::Ffa).unwrap();
    t.frames(0.5);
    t.stage.game.ended = Some("That match is gone".into());
    t.frames(0.1);
    assert_eq!(t.stage.menu.page, Page::Home);
    assert_eq!(t.stage.menu.trouble.as_deref(), Some("That match is gone"));
    assert!(t.stage.game.bots().is_empty());
}

/// The server answers with a room and does not say to what. The code of a private match must never be
/// taken for that of an open one, which Discord shows to everybody.
#[test]
fn whoever_asks_anew_does_it_on_a_new_line() {
    let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let server = format!("ws://{}/ws", silent.local_addr().unwrap());
    let (mut stage, _) =
        picture::stage(Settings { server, ..Settings::default() }, (640, 360)).expect("a graphics card");
    let map = "causeway".into();
    stage.obey(Ask::Create { map, mode: Mode::Ffa, public: false, capacity: 8, bots: false }).unwrap();
    stage.game.line.as_mut().unwrap().status = Status::Online;
    stage.step(0.01, now_ns()).unwrap();
    assert!(stage.game.line.as_ref().unwrap().owes());
    stage.obey(Ask::Online(None)).unwrap();
    let line = stage.game.line.as_ref().unwrap();
    assert!(!line.owes() && line.status == Status::Connecting);
}
