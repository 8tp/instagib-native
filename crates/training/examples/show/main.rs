//! Plays in the range without a window and saves pictures of what stands on the screen, by a script:
//!
//!     cargo run -p ig-training --example show -- 1440x810 <folder> < script
//!
//! `enter hub|first|weekly|<drill>`, `seed 7`, `press KeyR`, `play 5 steady|idle|wild|late|short|course`,
//! `drill steady` (to its end), `gone 0.3` (time without a tick), `shot name` (with a `name.json`: the same
//! state as the web's `TrainingHud` takes it), `page name` (the page that leads there), `calm`, `line 2`
//! (a controller is on that line), `bests [file]` (somebody has played before), `clock 1798778582351`, `town 200 {…}` (from now on there
//! is a server, and this is what it says to a run), `own {…}` (and that is our place on its board from the next
//! `town` on), `wait` (until it has answered everything).

#[path = "../../tests/app/mod.rs"]
mod app;
mod web;

use std::path::PathBuf;

use aim_ui::headless::Headless;
use aim_ui::prelude::*;
use aim_ui::{Options, Ui};
use app::server::server;
use app::{App, idle, played, short, steady};
use ig_desk::Desk;
use ig_shell::pictures::Pictures;
use ig_shell::{Keep, Page, kit};
use ig_sim::constants::TICK_DT;
use ig_sim::{Input, Player};
use ig_training::range::{Range, Way};
use ig_training::runs::WeekNews;
use serde_json::Value;

/// In the week of this clock it is the course.
const CLOCK: f64 = 1_798_778_582_351.0;

fn way(name: &str) -> Way {
    match name {
        "hub" => Way::Hub,
        "first" => Way::First,
        "weekly" => Way::Weekly,
        _ => Way::Drill(serde_json::from_value(Value::String(name.into())).expect("a drill")),
    }
}

/// Shoots at whatever is there, and mostly beside it.
fn wild() -> impl app::Hands {
    let mut n = 0u32;
    move |range: &Range, me: &mut Player, input: &mut Input| {
        let there = steady(range, me, input);
        n += 1;
        let off = [0.06, -0.02, 0.0, 0.11, -0.3, 0.05][(n / 90) as usize % 6];
        (me.yaw, me.pitch) =
            (me.yaw + if there { off } else { 0.0 }, me.pitch + off.abs() * 0.3 * f64::from(u8::from(there)));
        there
    }
}

/// Always behind the one who runs.
fn late() -> impl app::Hands {
    move |range: &Range, me: &mut Player, input: &mut Input| {
        let there = steady(range, me, input);
        let robot = range.robots().next().map(|r| (r.yaw - me.yaw).sin().signum());
        me.yaw += if there { robot.unwrap_or(1.0) * 0.045 } else { 0.0 };
        there
    }
}

struct Show {
    app: App,
    ui: Ui,
    pictures: Pictures,
    headless: Headless,
    folder: PathBuf,
    calm: bool,
}

impl Show {
    fn draw(&mut self, page: Page) {
        loop {
            self.pictures.deliver(&mut self.ui, true);
            self.ui.invalidate();
            let now = self.app.now + 100.0;
            let app = &mut self.app;
            self.ui.frame(now, |ui| app.draw(page, ui));
            self.pictures.collect(&mut self.ui);
            if !self.pictures.waiting() {
                return;
            }
        }
    }

    fn save(&mut self, page: Page, name: &str) {
        self.ui.set_reduced_motion(self.calm);
        self.draw(page);
        // Whatever comes in has come in.
        self.app.now += 0.3;
        self.draw(page);
        let picture = self.headless.draw(&mut self.ui, Color::hex(0x56606E));
        picture.save(&self.folder.join(format!("{name}.png"))).expect("a picture");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [size, folder] = &args[..] else { panic!("size, folder") };
    let (w, h) = size.split_once('x').expect("1440x810");
    let (w, h) = (w.parse().unwrap(), h.parse().unwrap());
    let folder = PathBuf::from(folder);
    let mut ui = Ui::new(Options { system_fonts: false });
    ui.set_theme(kit::theme());
    ui.set_window(w, h, kit::scale(w, h));
    let board = include_str!("week.json");
    let desk = Desk::pretend([("/weekly".to_owned(), serde_json::from_str(board).unwrap())].into());
    let app = App::new(desk, Keep(None), CLOCK);
    let headless = Headless::new().expect("a graphics card");
    let mut show = Show { app, ui, pictures: Pictures::default(), headless, folder, calm: false };
    let (mut seed, mut own) = (7, "null".to_owned());
    let mut course = Vec::new();
    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        let (what, rest) = line.split_once(' ').unwrap_or((&line, ""));
        let app = &mut show.app;
        match what {
            "" | "#" => {}
            "clock" => app.clock = rest.parse().unwrap(),
            "seed" => seed = rest.parse().unwrap(),
            "bests" => {
                let at = show.folder.join("kept");
                std::fs::create_dir_all(&at).unwrap();
                let all = if rest.is_empty() {
                    include_str!("kept.json").into()
                } else {
                    std::fs::read_to_string(rest).unwrap()
                };
                std::fs::write(at.join("training.json"), all).unwrap();
                app.keep = Keep(Some(at));
            }
            "enter" => {
                app.frame();
                app.link.enter_for(way(rest), &app.map, &mut app.me, &mut app.gun);
                app.link.range().unwrap().seed = Some(seed);
                if rest != "hub" && rest != "first" {
                    // Once more, with that seed.
                    app.link.range().unwrap().restart();
                }
                app.link.range().unwrap().settle(&mut app.me, &mut app.gun);
                course = web::course();
            }
            "press" => assert!(app.press(rest.parse().unwrap()), "{line}"),
            "gone" => app.now += rest.parse::<f64>().unwrap(),
            "line" => app.link.range().unwrap().step_list(rest.parse().unwrap()),
            "calm" => show.calm = true,
            "town" => {
                let (status, said) = rest.split_once(' ').unwrap();
                let board = include_str!("week.json").replace(r#""me":null"#, &format!(r#""me":{own}"#));
                let (at, heard) = server(board, (status.parse().unwrap(), said));
                // It goes on for as long as we do.
                std::mem::forget(heard);
                app.link.leave();
                app.desk = Desk::new(&at, None);
            }
            "own" => own = rest.to_owned(),
            "wait" => {
                app.frame();
                let saving = |app: &App| app.link.range().unwrap().week_news() == Some(&WeekNews::Saving);
                while !app.desk.idle() || saving(app) {
                    std::thread::sleep(std::time::Duration::from_millis(2));
                    app.now += 0.1;
                    app.frame();
                }
                app.frame();
            }
            "play" => {
                let (seconds, how) = rest.split_once(' ').unwrap();
                let ticks = (seconds.parse::<f64>().unwrap() / TICK_DT) as u32;
                let (mut wild, mut late, mut short) = (wild(), late(), short());
                let mut keys = played(course.clone());
                for _ in 0..ticks {
                    match how {
                        "steady" => app.tick(&mut steady),
                        "wild" => app.tick(&mut wild),
                        "late" => app.tick(&mut late),
                        "short" => app.tick(&mut short),
                        "course" => app.tick(&mut keys),
                        _ => app.tick(&mut idle),
                    }
                }
            }
            "drill" => match rest {
                "steady" => app.drill(&mut steady),
                "wild" => app.drill(&mut wild()),
                "late" => app.drill(&mut late()),
                "short" => app.drill(&mut short()),
                "course" => app.drill(&mut played(course.clone())),
                _ => app.drill(&mut idle),
            },
            "shot" => {
                let state = web::state(&app.link.range().unwrap());
                std::fs::write(show.folder.join(format!("{rest}.json")), state.to_string()).unwrap();
                show.save(Page::Match, rest);
            }
            "page" => {
                app.frame();
                show.save(Page::Training, rest);
            }
            other => panic!("what is {other}?"),
        }
    }
}
