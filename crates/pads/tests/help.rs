//! What the aim assist must never do: the promises of `docs/controllers.md` of the web game, as
//! `tests/pad-assist.test.ts` keeps them there.

use ig_pads::assist::{Assist, FASTEST, Mark, Moment, NO_PULL, Near, PULL, Part, may_help};

const DEG: f64 = std::f64::consts::PI / 180.0;

struct Run<'a> {
    who: &'a dyn Fn(f64) -> Vec<Mark>,
    eye: &'a dyn Fn(f64) -> [f64; 3],
    /// Where the hands point the view, on top of what the help does.
    view: &'a dyn Fn(f64) -> f64,
    sees: &'a dyn Fn(f64) -> bool,
    aim: f64,
    walk: f64,
    secs: f64,
    fps: f64,
}

impl Default for Run<'_> {
    fn default() -> Self {
        let eye = &|_| [0.0, 1.6, 0.0];
        Run { who: &|_| vec![], eye, view: &|_| 0.0, sees: &|_| true, aim: 1.0, walk: 0.0, secs: 1.0, fps: 144.0 }
    }
}

impl Run<'_> {
    /// What the help alone turned in each frame, to the right, and all of it down.
    fn go(&self) -> (Vec<f64>, f64) {
        let (mut help, mut each, mut down) = (Assist::default(), Vec::new(), 0.0);
        let (mut yaw, mut pitch, mut was) = (0.0, 0.0, 0.0);
        for f in 0..(self.secs * self.fps) as usize {
            let t = f as f64 / self.fps;
            let marks = (self.who)(t);
            let sees = |_| (self.sees)(t);
            let near = Near { eye: (self.eye)(t), yaw, pitch, marks: &marks, strength: PULL, sees: &sees };
            let hand = (self.view)(t) - was;
            was += hand;
            let turned = help.step(&near, [hand, 0.0], self.aim, self.walk, Part::all(1.0 / self.fps));
            each.push(turned[0] - hand);
            down += turned[1];
            yaw -= turned[0];
            pitch -= turned[1];
        }
        (each, down)
    }

    fn right(&self) -> f64 {
        self.go().0.iter().sum()
    }
}

fn at(deg: f64, far: f64, who: u64) -> Mark {
    let way = deg * DEG;
    Mark { who, feet: [way.sin() * far, 0.0, -way.cos() * far] }
}

#[test]
fn a_fifth_of_how_they_move_and_only_while_they_are_there() {
    let turn = |way: f64| {
        let view = move |t: f64| way * (-1.0 + 12.0 * t) * DEG * 0.8;
        let who = move |t: f64| vec![at(way * (-1.0 + 12.0 * t), 15.0, 1)];
        Run { who: &who, view: &view, secs: 0.8, ..Run::default() }.right()
    };
    let right = turn(1.0);
    assert!(right > 0.8 * 12.0 * 0.8 * DEG * 0.12 && right < 0.8 * 12.0 * DEG * 0.2, "{}°", right / DEG);
    assert!((right + turn(-1.0)).abs() < 1e-3, "to the left as to the right");
    // They run through and off: it stops, and nothing brings the view back to them.
    let through = Run { who: &|t| vec![at(-2.0 + 30.0 * t, 15.0, 1)], ..Run::default() };
    assert!(through.right() < 1.5 * DEG);
    assert!(through.go().0.iter().rev().take(40).all(|v| *v == 0.0));
}

#[test]
fn nothing_turns_by_itself() {
    let runs = |t: f64| vec![at(-1.0 + 12.0 * t, 15.0, 1)];
    let follow = |aim, walk| Run { who: &runs, aim, walk, secs: 0.3, ..Run::default() }.right();
    assert_eq!(follow(0.0, 0.0), 0.0, "both sticks at rest");
    let (walking, aiming) = (follow(0.0, 1.0), follow(1.0, 0.0));
    assert!(walking > 0.0 && walking < aiming * 0.5, "with the left one less than half: {walking} {aiming}");
    // Somebody who stands still, however one runs past, turns or jumps.
    let eye = |t: f64| [3.0 * (t * 2.0).sin(), 1.6 + (t * 5.0).sin().abs(), -2.0 * t];
    let view = |t: f64| 0.05 * (t * 9.0).sin();
    let still =
        Run { who: &|_| vec![at(0.0, 15.0, 1)], eye: &eye, view: &view, walk: 1.0, secs: 2.0, ..Run::default() };
    let (each, down) = still.go();
    assert!(each.iter().all(|v| *v == 0.0) && down == 0.0);
}

#[test]
fn never_quick_and_never_up_to_the_head() {
    let close = |t: f64| vec![Mark { who: 1, feet: [-1.2 + 9.0 * t, 0.0, -3.0] }];
    let view = |t: f64| (-1.2 + 9.0 * t).atan2(3.0);
    let (each, _) = Run { who: &close, view: &view, secs: 0.27, ..Run::default() }.go();
    let most = each.iter().fold(0.0f64, |a, b| a.max(*b)) * 144.0;
    assert!(most <= FASTEST + 1e-9 && most > FASTEST * 0.8, "{}", most / DEG);
    let flat = |t: f64| vec![Mark { who: 1, feet: [-1.0 + 5.0 * t, 0.7, -15.0] }];
    assert!(Run { who: &flat, secs: 0.4, ..Run::default() }.go().1.abs() < 0.02 * DEG);
}

#[test]
fn whoever_runs_through_in_front_takes_nothing_along() {
    let slow = |t: f64| at(-1.0 + 5.0 * t, 15.0, 1);
    let alone = Run { who: &|t| vec![slow(t)], secs: 0.5, ..Run::default() }.right();
    let crossed = Run { who: &|t| vec![at(12.0 - 60.0 * t, 8.0, 2), slow(t)], secs: 0.5, ..Run::default() }.right();
    assert!((alone - crossed).abs() < 1e-9);
    // Somebody comes out somewhere else, through a door or at a spawn: no turn at all.
    let door = |t: f64| vec![at(if t < 0.25 { 0.0 } else { 9.0 }, 4.0, 1)];
    assert_eq!(Run { who: &door, secs: 0.5, ..Run::default() }.right(), 0.0);
}

#[test]
fn less_with_distance_and_nobody_behind_a_wall() {
    let far = |m: f64| Run { who: &move |t| vec![at(-0.5 + 5.0 * t, m, 1)], secs: 0.2, ..Run::default() }.right();
    assert!(far(45.0) > 0.0 && far(45.0) < far(15.0) * 0.7);
    assert_eq!(far(65.0), 0.0);
    let who = |t: f64| vec![at(-0.5 + 5.0 * t, 15.0, 1)];
    assert_eq!(Run { who: &who, sees: &|_| false, ..Run::default() }.right(), 0.0);
    // A wall in between for a moment, and then again: it starts from nothing.
    let (each, _) = Run { who: &who, sees: &|t| !(0.2..=0.3).contains(&t), secs: 0.4, ..Run::default() }.go();
    assert_eq!(each[36], 0.0);
    assert!(each[45] < each[27] * 0.4);
}

#[test]
fn the_same_help_at_any_frame_rate() {
    let who = |t: f64| vec![at(-1.0 + 12.0 * t, 15.0, 1)];
    let view = |t: f64| (-1.0 + 12.0 * t) * DEG * 0.8;
    let all = [30.0, 60.0, 144.0, 360.0]
        .map(|fps| Run { who: &who, view: &view, secs: 0.8, fps, ..Run::default() }.right() / DEG);
    assert!(all.iter().all(|v| (v - all[2]).abs() < 0.12 * all[2]), "{all:?}");
}

#[test]
fn not_in_ranked_not_for_a_best_and_not_right_after_the_mouse() {
    let yes = Moment { strength: PULL, by_pad: true, since_other: 3.0, ranked: false, counted: false, watching: false };
    assert!(may_help(&yes));
    for no in [
        Moment { strength: NO_PULL, ..yes },
        Moment { by_pad: false, ..yes },
        Moment { since_other: 2.99, ..yes },
        Moment { ranked: true, ..yes },
        Moment { counted: true, ..yes },
        Moment { watching: true, ..yes },
    ] {
        assert!(!may_help(&no), "{no:?}");
    }
}
