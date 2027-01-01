//! The range as the app has it: through [`ig_training::Link`] and nothing else, with a player, a gun and
//! keys of its own.

mod app;

use std::collections::HashMap;

use aim_ui::input::Code;
use app::{App, folder, idle, played, short, steady};
use ig_desk::Desk;
use ig_shell::{Keep, Page};
use ig_sim::Player;
use ig_training::Keys;
use ig_training::bests::Store;
use ig_training::range::{News, Range, Way};
use ig_training::session::Phase;
use ig_training::shots::aim_at;
use ig_training::tables::{Drill, SignId, Step, tables};
use serde_json::Value;

/// A Wednesday.
const CLOCK: f64 = 1_798_761_600_000.0;

fn app(name: &str) -> App {
    App::new(Desk::pretend(HashMap::new()), folder(name), CLOCK)
}

/// A run over the whole course with real keys, from the web's own tests: the keys and its times.
fn course() -> (Vec<i64>, Vec<f64>) {
    let all: Value = serde_json::from_str(include_str!("runs.json")).expect("the exporter writes JSON");
    let run = all["runs"].as_array().unwrap().iter().find(|r| r["id"] == "course").unwrap();
    let read = |v: &Value| serde_json::from_value(v.clone()).unwrap();
    (read(&run["keys"]), serde_json::from_value(run["end"]["splits"].clone()).unwrap())
}

fn kept(keep: &Keep) -> Store {
    Store::load(keep)
}

#[test]
fn every_drill_is_played_from_the_list_to_its_medal() {
    let mut app = app("drills");
    app.open(Page::Training);
    assert!(app.link.range().is_none(), "the page lets us choose");
    app.link.enter_for(Way::Hub, &app.map, &mut app.me, &mut app.gun);
    app.link.range().unwrap().seed = Some(7);
    assert_eq!((app.me.pos, app.me.yaw), Range::start_of(Way::Hub));
    for (i, drill) in Drill::ALL.into_iter().enumerate().filter(|(_, d)| *d != Drill::Course) {
        assert!(!app.press(digit(i + 1)), "no list, and the digit is the match's");
        assert!(app.press(Code::Tab) && app.press(digit(i + 1)));
        assert_eq!(app.link.range().unwrap().drill(), Some(drill));
        (app.news, app.kills) = (Vec::new(), Vec::new());
        app.drill(&mut steady);
        let range = app.link.range().unwrap();
        let end = range.result().unwrap().clone();
        assert!(!range.may_fire(), "a click at the end is none for the next one");
        drop(range);
        assert_eq!((app.sounds("uiConfirm"), end.is_best), (1, true), "{drill:?}");
        assert_eq!(app.sounds("sting.victory"), 1, "{drill:?}");
        if drill == Drill::Duel {
            let (fought, next) = end.level.unwrap();
            assert!(end.score > end.against.into() && next == fought + 1, "{end:?}");
            assert!(app.news.iter().any(|n| matches!(n, News::Beam { .. })), "it shoots back");
        } else {
            assert!(end.score > 5.0 && end.per_hit.is_some() == (drill != Drill::Warmup), "{drill:?}");
            assert!(app.kills.len() >= end.score as usize, "{drill:?}");
        }
        app.frame();
        let store = kept(&app.keep);
        assert_eq!(store.best[&drill].score, if let Some((fought, _)) = end.level { fought.into() } else { end.score });
        // Once the gun is loaded, the click that ends the look at the result goes back to free practice.
        let ticks = (0..).take_while(|_| {
            app.tick(&mut |_: &Range, _: &mut Player, _: &mut _| true);
            app.link.range().unwrap().drill().is_some()
        });
        assert!((30..160).contains(&ticks.count()));
    }
}

#[test]
fn flicks_that_stop_short_make_a_tip_that_can_be_tried_and_taken_back() {
    let mut app = app("tip");
    app.link.settings(Keys::default(), 1.5);
    app.link.enter_for(Way::Drill(Drill::Flick), &app.map, &mut app.me, &mut app.gun);
    let mut tip = None;
    for _ in 0..8 {
        app.drill(&mut short());
        let end = app.link.range().unwrap().result().unwrap().clone();
        tip = end.tip;
        if tip.is_some() {
            break;
        }
        app.press(Code::KeyR);
    }
    let tip = tip.expect("most of them stopped short");
    assert!((0.05..0.2).contains(&tip), "{tip}");
    let turned = |app: &mut App| {
        app.news.clear();
        assert!(app.press(Code::Enter));
        app.tick(&mut idle);
        app.news.iter().find_map(|n| if let News::Sensitivity(s) = n { Some(*s) } else { None })
    };
    let faster = (1.5 * (1.0 + tip) * 100.0).round() / 100.0;
    assert_eq!((turned(&mut app), turned(&mut app)), (Some(faster), Some(1.5)));
    assert_eq!(app.link.range().unwrap().sensitivity, 1.5);
}

fn digit(n: usize) -> Code {
    format!("Digit{n}").parse().unwrap()
}

#[test]
fn the_course_is_the_webs_and_our_best_runs_along_the_next_time() {
    let (keys, splits) = course();
    let mut app = app("course");
    app.link.enter_for(Way::Drill(Drill::Course), &app.map, &mut app.me, &mut app.gun);
    app.press(Code::F35);
    assert!(app.link.range().unwrap().spirit(app.me.pos).is_none());
    app.drill(&mut played(keys));
    let end = app.link.range().unwrap().result().unwrap().clone();
    assert_eq!(app.sounds("sting.objective"), tables().course.gates.len());
    assert_eq!(kept(&app.keep).ghost.unwrap().splits, splits, "to the last bit");
    // Each part ends at its last gate, and after the last of all it is still some way to the line.
    assert_eq!(end.splits.iter().map(|s| s.time).sum::<f64>(), splits[10]);
    assert_eq!((end.splits.len(), end.score > splits[10]), (6, true));

    assert!(app.press(Code::KeyR), "again");
    let range = app.link.range().unwrap();
    assert_eq!((range.phase(), range.drill()), (Phase::Ready, Some(Drill::Course)));
    assert!(range.arrow().is_some());
    drop(range);
    let (mut walk, mut seen) = (played(course().0), 0);
    for _ in 0..400 {
        // A little behind, so that it is not inside us.
        let late = app.link.range().unwrap().score() < 0.5;
        app.tick(&mut |r: &Range, me: &mut Player, i: &mut _| {
            let fire = walk(r, me, i);
            if late {
                i.dash = false
            }
            fire
        });
        seen += usize::from(app.link.range().unwrap().spirit([0.0; 3]).is_some());
    }
    assert!(seen > 300);
}

#[test]
fn the_first_minute_leads_into_a_match() {
    let mut app = app("first");
    app.keep.write("training-way", &"first");
    app.open(Page::Training);
    let first = &tables().first;
    assert_eq!(app.me.pos, first.start.at);
    let turn = |app: &App| app.link.range().unwrap().board_turn().map(|t| (t.0, t.1));
    assert_eq!(turn(&app), Some((Step::Look, 0)));
    for _ in 0..200 {
        app.tick(&mut steady);
    }
    assert_eq!((app.kills.len(), turn(&app)), (2, Some((Step::Jump, 1))));
    // Over the blocks it goes with feet put there: a run with real keys is in the web's own recordings.
    for (to, step) in
        [([10.5, 7.0, 30.5], Step::Boost), ([20.0, 12.5, 30.5], Step::Dash), ([37.0, 12.5, 30.5], Step::Go)]
    {
        app.me.pos = to;
        for _ in 0..64 {
            app.tick(&mut idle);
        }
        assert_eq!(turn(&app).map(|t| t.0), Some(step), "{:?}", app.me.pos);
    }
    let board = app.link.range().unwrap().board().unwrap().at;
    app.news.clear();
    let feet = [board[0], board[1] - 1.6, board[2]];
    app.tick(&mut |_: &Range, me: &mut Player, _: &mut _| {
        let to = aim_at(me.pos, feet);
        (me.yaw, me.pitch) = (to.yaw, to.pitch);
        true
    });
    assert!(app.news.contains(&News::Play), "{:?}", app.news);
    app.link.leave();
    app.frame();
    assert!(kept(&app.keep).first);
}

#[test]
fn a_shot_at_a_sign_changes_free_practice() {
    let mut app = app("free");
    app.link.enter_for(Way::Hub, &app.map, &mut app.me, &mut app.gun);
    let signs = |app: &App| {
        app.link.range().unwrap().signs().map(|s| (s.0.id, s.1 as *const _)).collect::<HashMap<SignId, _>>()
    };
    let at = |app: &App, id| app.link.range().unwrap().signs().find(|s| s.0.id == id).unwrap().0.at;
    let shoot = |app: &mut App, at: [f64; 3]| {
        app.gun = 0.0;
        app.tick(&mut |_: &Range, me: &mut Player, _: &mut _| {
            let to = aim_at(me.pos, [at[0], at[1] - 1.0, at[2]]);
            (me.yaw, me.pitch) = (to.yaw, to.pitch);
            true
        });
    };
    let to = at(&app, SignId::Range);
    shoot(&mut app, to);
    app.tick(&mut idle);
    let mark = tables().range.mark.at;
    assert_eq!([app.me.pos[0], app.me.pos[2]], [mark[0], mark[2]]);
    let before = signs(&app);
    let to = at(&app, SignId::Robots);
    shoot(&mut app, to);
    assert_ne!(signs(&app)[&SignId::Robots], before[&SignId::Robots], "another number");
    for _ in 0..128 {
        app.tick(&mut idle);
    }
    assert!(app.link.range().unwrap().robots().count() > 0);
    let to = at(&app, SignId::Gun);
    shoot(&mut app, to);
    assert!(app.link.range().unwrap().free_fire());
}
