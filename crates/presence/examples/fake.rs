//! A Discord that only prints what it is told, to try the game without the real one:
//!
//! ```text
//! cargo run -p ig-presence --example fake -- PIPE [SECONDS]
//! instagib --discord PIPE
//! ```
//!
//! PIPE is a path such as `/tmp/ig-fake`, or `\\.\pipe\ig-fake`. Lines that are typed in go the other
//! way: `join CODE` as if the player had pressed Join at a friend's, `ask NAME` as if a friend had asked
//! to come in.

#[path = "../tests/fake/mod.rs"]
mod fake;

use std::io::BufRead;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use fake::{Fake, Heard};
use ig_presence::frame;
use serde_json::json;

fn main() {
    let mut args = std::env::args().skip(1);
    let pipe = args.next().expect("where to listen");
    let seconds = args.next().map_or(600.0, |s| s.parse().expect("seconds"));
    let (start, all) = (Instant::now(), Duration::from_secs_f64(seconds));
    let say = |what: &str| println!("{:7.2} {what}", start.elapsed().as_secs_f64());
    let (tell, typed) = channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            let _ = tell.send(line);
        }
    });
    let mut discord = Fake::at(pipe.into());
    say("listening");
    while start.elapsed() < all {
        let Some(mut game) = discord.call_within(Duration::from_millis(200)) else { continue };
        say("somebody is here");
        while start.elapsed() < all {
            match game.listen(Duration::from_millis(200)) {
                Heard::Frame(told) => {
                    say(&String::from_utf8_lossy(&told.body));
                    if told.op == frame::HANDSHAKE {
                        game.ready();
                    }
                }
                Heard::Nothing => {}
                Heard::Gone => {
                    say("gone");
                    break;
                }
            }
            for line in typed.try_iter() {
                let (what, rest) = line.split_once(' ').unwrap_or((&line, ""));
                let (event, data) = match what {
                    "join" => ("ACTIVITY_JOIN", json!({ "secret": ig_presence::join::secret(rest) })),
                    "ask" => ("ACTIVITY_JOIN_REQUEST", json!({ "user": { "id": "1", "username": rest } })),
                    _ => continue,
                };
                game.say(frame::FRAME, json!({ "cmd": "DISPATCH", "evt": event, "data": data }));
            }
        }
    }
}
