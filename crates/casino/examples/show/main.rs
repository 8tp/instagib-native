//! Plays a machine without a window and saves pictures of it, by a script:
//!
//!     cargo run -p ig-casino --example show -- popcorn 1440x810 <folder> [ground.webp] < script
//!
//! `act big` presses the big button and answers with that round of rounds.json, which the server's own
//! rules have played. `step 0.5`, `shot name`, `click x,y`, `hover x,y` (in the machine's 1440x810),
//! `key Enter|Escape|Tab|ArrowLeft|1`, `calm`, `low`, `no limit` (so the next bet is refused),
//! `clock 1767200000000` (milliseconds since 1970), `purse 30 2000` (coins, and what is left today),
//! `sounds` (prints what was to be heard, and how long after the last `act`). A `past.json` in the folder
//! is what `/api/casino` says, and what is written down about promises lies there too.

mod lab;

use std::io::BufRead;
use std::path::PathBuf;

use aim_ui::headless::Headless;
use aim_ui::prelude::*;
use ig_casino::{Casino, Game};
use ig_desk::Desk;
use ig_shell::Keep;
use ig_shell::pictures::Pictures;
use serde_json::{Value, json};

use self::lab::{House, Lab, said};

fn two(words: &str) -> (f32, f32) {
    let (x, y) = words.split_once(',').expect("x,y");
    (x.trim().parse().unwrap(), y.trim().parse().unwrap())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [game, size, folder, ground @ ..] = &args[..] else { panic!("game, size, folder") };
    let game: Game = serde_json::from_value(Value::String(game.clone())).expect("a game");
    let (w, h) = size.split_once('x').expect("1440x810");
    let size = (w.parse().unwrap(), h.parse().unwrap());
    let folder = PathBuf::from(folder);

    let past =
        std::fs::read(folder.join("past.json")).ok().map_or(Value::Null, |b| serde_json::from_slice(&b).unwrap());
    let mut lab = Lab::new(Casino::pretend(game), House::new(game), size, Desk::pretend(said(past)));
    lab.keep = Keep(Some(folder.clone()));
    lab.pictures = Some(Pictures::default());
    if let Some(file) = ground.first() {
        let data = std::fs::read(file).ok().and_then(|b| ImageData::decode(&b).ok());
        lab.ui.res.images.set("ground", data);
        lab.ground = true;
    }
    let pots = json!({ "popcorn": 1842, "overcharge": 1842, "double": 1842 });
    lab.hear(&json!({ "type": "hub-corner", "open": true, "seats": [], "pots": pots }));
    lab.open();
    let mut headless = Headless::new().expect("a graphics card");

    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let (what, rest) = line.split_once(' ').unwrap_or((&line, ""));
        match what {
            "" | "#" => {}
            "step" => (0..(rest.parse::<f64>().unwrap() * 60.0).round() as u32).for_each(|_| lab.step(1.0 / 60.0)),
            "act" => {
                lab.line.next.extend((!rest.is_empty()).then(|| rest.to_owned()));
                lab.go();
            }
            "click" => {
                let (x, y) = two(rest);
                lab.click(x, y);
            }
            "hover" => {
                let (x, y) = two(rest);
                lab.hover(x, y);
            }
            "key" => lab.key(rest),
            "clock" => lab.clock = rest.parse().unwrap(),
            "calm" => lab.calm = true,
            "low" => lab.fine = false,
            "no" => lab.line.no = Some(rest.to_owned()),
            "purse" => {
                let (coins, left) = rest.split_once(' ').expect("coins left");
                (lab.line.coins, lab.line.left) = (coins.parse().unwrap(), left.parse().unwrap());
                let state = lab.line.state();
                lab.hear(&state);
            }
            "shot" => {
                lab.draw();
                let picture = headless.draw(&mut lab.ui, Color::hex(0x141019));
                picture.save(&folder.join(format!("{rest}.png"))).unwrap();
            }
            "sounds" => {
                for (t, name, d) in std::mem::take(&mut lab.sounds) {
                    println!("{t:.2} {} {d:.2}", name);
                }
            }
            "told" => println!("{:?}", std::mem::take(&mut lab.told)),
            other => panic!("what is {other}?"),
        }
    }
}
