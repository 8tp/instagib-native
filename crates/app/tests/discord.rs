//! The whole game beside a Discord of our own: what it shows, and where a friend's Join leads.

#[path = "../../presence/tests/fake/mod.rs"]
mod fake;

use std::time::Duration;

use aim_rt::clock::now_ns;
use fake::{Fake, Heard, Peer};
use ig_net::message::Mode;
use ig_presence::{Pace, Shows, frame};
use instagib::discord::Discord;
use instagib::link::Link;
use instagib::menu::{Ask, Page};
use instagib::picture;
use instagib::settings::Settings;
use instagib::stage::{Stage, Wish};
use serde_json::{Value, json};

const fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

const FAST: Pace =
    Pace { every: ms(50), settle: ms(10), quiet: ms(0), answer: ms(20_000), listen: ms(1000), again: [ms(20); 5] };

/// A game that talks to a Discord of this name.
fn both(name: &str, settings: Settings) -> (Stage, Fake, Peer) {
    let mut discord = Fake::at(fake::path(name));
    let (mut stage, _) = picture::stage(settings, (640, 360)).expect("a graphics card");
    stage.discord = Discord::paced(Some(fake::path(name)), FAST);
    stage.step(0.01, now_ns()).unwrap();
    let peer = discord.welcome();
    (stage, discord, peer)
}

/// Plays on until Discord shows this.
fn until(stage: &mut Stage, peer: &mut Peer, done: impl Fn(&Value) -> bool) -> Value {
    let mut last = Value::Null;
    for _ in 0..4000 {
        stage.step(0.005, now_ns()).unwrap();
        if let Heard::Frame(frame) = peer.listen(ms(5)) {
            let mut body: Value = serde_json::from_slice(&frame.body).unwrap();
            assert_eq!(body["cmd"], "SET_ACTIVITY");
            last = body["args"]["activity"].take();
            if done(&last) {
                return last;
            }
        }
    }
    panic!("it still says {last}");
}

fn says(words: &str) -> impl Fn(&Value) -> bool {
    move |status| status["details"] == words
}

#[test]
fn discord_shows_what_is_played() {
    let settings = Settings { map: "library".into(), ..Settings::default() };
    let (mut stage, _discord, mut peer) = both("shows", settings);
    until(&mut stage, &mut peer, says("In the menu"));
    stage.obey(Ask::Open(Page::Market)).unwrap();
    until(&mut stage, &mut peer, says("At the market"));
    stage.with_bots(Mode::Ffa).unwrap();
    let status = until(&mut stage, &mut peer, says("Against bots on Overdue"));
    assert_eq!(status["assets"]["large_image"], "https://instagib.win/maps/overdue.webp");
    assert!(status["timestamps"]["start"].is_number() && status.get("party").is_none(), "{status}");
    stage.game.frags = 3;
    until(&mut stage, &mut peer, |s| s["state"].as_str().is_some_and(|s| s.starts_with("3 kills, ")));
    stage.obey(Ask::Leave).unwrap();
    until(&mut stage, &mut peer, says("In the menu"));
    stage.obey(Ask::Open(Page::Weekly)).unwrap();
    stage.obey(Ask::Open(Page::Training)).unwrap();
    until(&mut stage, &mut peer, says("Training"));
    assert!(stage.game.range.is_some(), "into the challenge of the week");
    stage.obey(Ask::Leave).unwrap();
    until(&mut stage, &mut peer, says("In the menu"));
    stage.settings.discord = Shows { on: false, ..Shows::default() };
    until(&mut stage, &mut peer, Value::is_null);
}

/// From whatever it was doing, and with the window in front.
#[test]
fn join_on_discord_leads_out_of_one_match_towards_the_other() {
    // Nobody listens there, so it stays on its way.
    let settings = Settings { server: "ws://127.0.0.1:9/".into(), ..Settings::default() };
    let (mut stage, _discord, mut peer) = both("joins", settings);
    stage.with_bots(Mode::Ffa).unwrap();
    until(&mut stage, &mut peer, |s| s["details"].as_str().is_some_and(|d| d.starts_with("Against bots")));
    stage.wishes.clear();
    peer.say(frame::FRAME, json!({"cmd": "DISPATCH", "evt": "ACTIVITY_JOIN", "data": {"secret": "ig1:join:KJ4PX"}}));
    for _ in 0..4000 {
        stage.step(0.005, now_ns()).unwrap();
        if stage.menu.trouble.is_some() {
            break;
        }
        std::thread::sleep(ms(1));
    }
    assert!(stage.wishes.contains(&Wish::Front) && stage.wishes.contains(&Wish::Hold(false)), "{:?}", stage.wishes);
    assert_eq!(stage.menu.page, Page::Home);
    let trouble = stage.menu.trouble.clone().unwrap_or_default();
    assert!(trouble.starts_with("The server cannot be reached"), "{trouble:?}");
}

#[test]
fn a_link_leads_to_a_page() {
    let (mut stage, _) = picture::stage(Settings::default(), (640, 360)).expect("a graphics card");
    stage.with_bots(Mode::Ffa).unwrap();
    stage.follow(Link::Front).unwrap();
    assert_eq!(stage.menu.page, Page::Match, "that one only brings the window forward");
    stage.follow(Link::Open(Page::Market)).unwrap();
    assert_eq!(stage.menu.page, Page::Market);
}
