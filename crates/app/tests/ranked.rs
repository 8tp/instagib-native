//! A ranked match from the search to what came of it, and a match against bots that is handed in: two
//! whole games without windows, signed in to the town's server (`tools/town/run.mjs`).

use std::time::{Duration, Instant};

use aim_rt::clock::now_ns;
use ig_desk::{Desk, Method, Sign};
use ig_net::Client;
use ig_net::message::Mode;
use instagib::menu::{Ask, Page};
use instagib::others::Others;
use instagib::picture;
use instagib::play::Who;
use instagib::settings::Settings;
use instagib::stage::Stage;
use serde_json::{Value, json};

fn all(stages: &mut [&mut Stage], what: &str, mut done: impl FnMut(&mut [&mut Stage]) -> bool) {
    let begin = Instant::now();
    while !done(stages) {
        let why: Vec<_> = stages.iter().map(|s| (s.menu.page, s.menu.waiting, s.menu.trouble.clone())).collect();
        assert!(begin.elapsed() < Duration::from_secs(20), "no {what}: {why:?}");
        std::thread::sleep(Duration::from_millis(4));
        for stage in stages.iter_mut() {
            stage.step(0.004, now_ns()).unwrap();
        }
    }
}

/// `name`: with an account of the town's.
fn player(server: &str, name: Option<&str>) -> Stage {
    let settings = Settings { server: server.into(), fine: false, begun: 9, ..Settings::default() };
    let (mut stage, _) = picture::stage(settings, (640, 360)).expect("a graphics card");
    let mut desk = Desk::new(server, None);
    if let Some(name) = name {
        desk.sign_in(&Sign { username: name.into(), password: "tester-123".into(), email: None });
    }
    (stage.others, stage.lobby) = (Others::new(desk, None), true);
    all(&mut [&mut stage], "account", |s| s[0].others.desk.me().name() == name && s[0].others.desk.me().known);
    all(&mut [&mut stage], "line", |s| s[0].others.now.online);
    stage
}

fn words(stage: &mut Stage) -> Vec<String> {
    stage.ui.written();
    all(&mut [&mut *stage], "picture", {
        let mut n = 0;
        move |_| {
            n += 1;
            n > 20
        }
    });
    stage.ui.written().iter().map(|w| w.0.to_string()).collect()
}

#[test]
#[ignore = "needs a server"]
fn a_ranked_match_and_one_against_bots() {
    let server = std::env::var("INSTAGIB_SERVER").expect("INSTAGIB_SERVER");
    let [mut a, mut b] = ["tester", "pal"].map(|name| player(&server, Some(name)));
    let mut c = player(&server, None);
    for stage in [&mut a, &mut b] {
        // Without `ready` the server asks nothing, and puts us in as soon as there are two.
        stage.obey(Ask::Say(json!({ "type": "ranked-queue" }))).unwrap();
    }
    all(&mut [&mut a, &mut b], "ranked match", |s| {
        // As soon as it is made, somebody keeps pulling us elsewhere.
        for stage in s.iter_mut().filter(|s| s.menu.waiting) {
            stage.obey(Ask::Online(None)).unwrap();
            stage.obey(Ask::Watch("nowhere".into())).unwrap();
        }
        s.iter().all(|s| s.game.joined && s.game.ranked)
    });
    let room = a.game.line.as_ref().and_then(Client::room).unwrap().to_owned();
    assert_eq!(b.game.line.as_ref().and_then(Client::room), Some(room.as_str()));
    // Said once more, it is where we are already.
    a.obey(Ask::Duel(room.to_lowercase())).unwrap();
    assert!(a.game.joined && a.menu.page == Page::Match);

    c.obey(Ask::Watch(room)).unwrap();
    all(&mut [&mut a, &mut b, &mut c], "looker-on", |s| s[2].game.watch.is_some());
    all(&mut [&mut a, &mut b, &mut c], "start", |s| s[0].game.countdown() <= 0.0);
    // One is in the settings as the other runs away.
    b.obey(Ask::Leave).unwrap();
    all(&mut [&mut a, &mut b, &mut c], "result", |s| s[0].menu.page == Page::Results);
    let said = words(&mut a);
    assert!(said.iter().any(|w| w == "pal") && said.iter().any(|w| w == "Find match"), "{said:?}");
    all(&mut [&mut a, &mut c], "way out for who looked on", |s| s[1].menu.page == Page::Home);
    a.page(Page::Match);
    assert_eq!(a.menu.page, Page::Results, "there is nothing to go back to");
    a.obey(Ask::Leave).unwrap();

    let xp = |stage: &mut Stage| {
        let mut ask = || {
            let ticket = stage.others.desk.send::<Value>(Method::Get, "/profile", &());
            let mut said = None;
            all(&mut [&mut *stage], "profile", |s| {
                said = s[0].others.desk.answer::<Value>(ticket);
                said.is_some()
            });
            said.unwrap()
        };
        // An address may ask 120 times in ten seconds, and the tests before this one did.
        let said = ask().or_else(|e| {
            assert_eq!(e.status, 429, "{e:?}");
            std::thread::sleep(std::time::Duration::from_secs(10));
            ask()
        });
        let said = said.unwrap();
        said["profile"]["totalXp"].as_f64().unwrap_or_else(|| panic!("{said}"))
    };
    let before = xp(&mut b);
    b.with_bots(Mode::Ffa).unwrap();
    (b.game.frags, b.game.run.kills, b.game.shots, b.game.hits) = (25, 25, 60, 30);
    b.game.over(Who::Me);
    all(&mut [&mut b], "page", |s| s[0].menu.page == Page::Results);
    let begin = Instant::now();
    while xp(&mut b) <= before {
        assert!(begin.elapsed() < Duration::from_secs(5), "it was worth nothing");
    }
    let said = words(&mut b);
    assert!(said.iter().any(|w| w == "Play again") && !said.iter().any(|w| w == "Vote"), "{said:?}");
}
