//! Plays the pages of the Drive-in without a window and saves pictures of them, by a script:
//!
//!     cargo run -p ig-plaza --example show -- 1440x810 <folder> [ground.webp] < script
//!
//! `near`, `asked trade|battle`, `trade good|many|less|nothing|limit|empty`, `they out|fell|swap|ready|
//! unready|sure|add`, `battle battle|in|no|new|show|won|lost|even|long [ms into it]`, `booth mine|theirs`,
//! `people 12`, `seat 3`, `spot 2`, `alone` (the other one answers), `big` (two hundred things).
//! `step 0.5`, `shot name`, `click x,y`, `words Ready`, `down x,y`, `up`, `hover x,y`, `key Enter`, `hold e`,
//! `calm`, `low`, `sounds`, `told`, `asked?` (what we said to the server), `read` (every word there is).

mod lab;
mod street;

use std::io::BufRead;
use std::path::PathBuf;

use aim_ui::headless::Headless;
use aim_ui::prelude::*;
use ig_shell::pictures::Pictures;

use self::lab::Lab;
use self::street::Street;

fn two(words: &str) -> (f32, f32) {
    let (x, y) = words.split_once(',').expect("x,y");
    (x.trim().parse().unwrap(), y.trim().parse().unwrap())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [size, folder, ground @ ..] = &args[..] else { panic!("size, folder") };
    let (w, h) = size.split_once('x').expect("1440x810");
    let size = (w.parse().unwrap(), h.parse().unwrap());
    let folder = PathBuf::from(folder);
    let mut street = Street::new();
    let lines: Vec<String> = std::io::stdin().lock().lines().map(|l| l.unwrap()).collect();
    street.big = lines.iter().any(|l| l == "big");
    let mut lab = Lab::new(street, size);
    lab.pictures = Some(Pictures::default());
    if let Some(file) = ground.first() {
        let data = std::fs::read(file).ok().and_then(|b| ImageData::decode(&b).ok());
        lab.ui.res.images.set("ground", data);
        lab.ground = true;
    }
    let mut headless = Headless::new().expect("a graphics card");
    for line in &lines {
        let (what, rest) = line.split_once(' ').unwrap_or((line, ""));
        match what {
            "" | "#" | "big" => {}
            "near" => lab.near(true),
            "away" => lab.near(false),
            "asked" => lab.street.ask(rest),
            "trade" => lab.street.start(rest),
            "they" => lab.street.does(rest),
            "battle" => {
                let (name, into) = rest.split_once(' ').unwrap_or((rest, "0"));
                lab.street.battle(name, into.parse().unwrap());
            }
            "booth" => lab.booth(rest == "mine"),
            "people" => lab.people(rest.parse().unwrap()),
            "seat" => lab.plaza.inside().seat_near = rest.parse().ok(),
            "spot" => lab.plaza.inside().spot_near = rest.parse().ok(),
            "alone" => lab.street.alone = true,
            "step" => lab.run(rest.parse().unwrap()),
            "click" => {
                let (x, y) = two(rest);
                lab.click(x, y);
            }
            "words" => assert!(lab.click_words(rest), "no {rest} in {:?}", lab.words()),
            "down" => {
                let (x, y) = two(rest);
                lab.down(x, y);
            }
            "up" => lab.up(),
            "hover" => {
                let (x, y) = two(rest);
                lab.hover(x, y);
            }
            "key" => lab.key(rest),
            "hold" => lab.key_down(rest),
            "calm" => lab.calm = true,
            "low" => lab.fine = false,
            "shot" => {
                lab.draw();
                let picture = headless.draw(&mut lab.ui, Color::hex(0x4A3A5C));
                picture.save(&folder.join(format!("{rest}.png"))).unwrap();
            }
            "sounds" => {
                let all = std::mem::take(&mut lab.sounds);
                println!("{:?}", all.iter().map(|(_, name, d)| (*name, *d)).collect::<Vec<_>>());
            }
            "told" => println!("{:?}", std::mem::take(&mut lab.told)),
            "asked?" => std::mem::take(&mut lab.street.asked).iter().for_each(|m| println!("{m}")),
            "read" => println!("{:?}", lab.words()),
            other => panic!("what is {other}?"),
        }
    }
}
