//! The talk with Discord, against one of our own that is late, slow, rude or gone.

mod fake;

use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use fake::{Fake, Heard, Peer};
use ig_presence::frame::{self, Frame};
use ig_presence::{
    Activity, Clock, Doing, Kind, Map, Match, News, Pace, Plain, Presence, Room, Route, Score, Shows, Status, Who,
};
use serde_json::{Value, json};

const fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// The real order of things, only faster.
const FAST: Pace =
    Pace { every: ms(100), settle: ms(20), quiet: ms(400), answer: ms(300), listen: ms(1000), again: [ms(20); 5] };
const OURS: &str = "123456789012345678";

struct Player {
    presence: Presence,
    news: Receiver<News>,
}

impl Player {
    fn at(name: &str, pace: Pace) -> Player {
        let (tell, news) = channel();
        let route = Route::At(fake::path(name));
        let presence = Presence::start(OURS, route, pace, move |n| drop(tell.send(n))).unwrap();
        Player { presence, news }
    }

    fn show(&self, name: &str) {
        self.show_in(name, None);
    }

    fn show_in(&self, name: &str, clock: Option<Clock>) {
        self.presence.show(&playing(name), Shows::default(), clock);
    }

    fn lost(&self) -> String {
        match self.news(|n| matches!(n, News::Lost(_))) {
            News::Lost(why) => why,
            _ => unreachable!(),
        }
    }

    /// The next of this kind.
    fn news(&self, kind: impl Fn(&News) -> bool) -> News {
        loop {
            let news = self.news.recv_timeout(ms(20_000)).expect("there should be news");
            if kind(&news) {
                return news;
            }
        }
    }
}

const WHO: Who = Who { name: Some("Quill"), level: Some(47) };

fn playing(name: &str) -> Status<'_> {
    let of = Match { kind: Kind::Ffa, map: Map { id: "x", name }, score: Score::None };
    Status { who: WHO, doing: Doing::Playing(of), room: None }
}

/// In a match others can come into.
fn in_room(code: &str) -> Status<'_> {
    let room = Room { code, open: true, people: 3, seats: 8 };
    Status { room: Some(room), ..playing("Causeway") }
}

fn asks(id: u64) -> Value {
    json!({"cmd": "DISPATCH", "evt": "ACTIVITY_JOIN_REQUEST", "data": {"user": {"id": id.to_string(), "username": "nelly"}}})
}

fn on(name: &str) -> String {
    format!("Free for all on {name}")
}

fn meet(name: &str, pace: Pace) -> (Player, Fake, Peer) {
    let mut discord = Fake::at(fake::path(name));
    let player = Player::at(name, pace);
    player.show("First");
    let mut peer = discord.welcome();
    assert_eq!(peer.details(), on("First"));
    (player, discord, peer)
}

#[test]
fn it_says_hello_waits_for_the_answer_and_clears_on_leaving() {
    let mut discord = Fake::at(fake::path("hello"));
    let player = Player::at("hello", Pace { answer: ms(20_000), ..FAST });
    player.show("Causeway");
    let mut peer = discord.call();
    let hello = peer.frame();
    assert_eq!(hello.op, frame::HANDSHAKE);
    let hello: Value = serde_json::from_slice(&hello.body).unwrap();
    assert_eq!(hello, json!({"v": 1, "client_id": OURS}));
    assert_eq!(peer.listen(ms(200)), Heard::Nothing, "it has not been answered");
    peer.ready();
    peer.subscribed();
    let wanted = Activity::of(&playing("Causeway"), Shows::default()).unwrap().json(None, Plain::Full);
    assert_eq!(peer.status(), wanted);
    drop(player);
    assert_eq!(peer.status(), Value::Null);
    peer.gone();
}

#[test]
fn discord_may_come_late_close_and_start_again() {
    let player = Player::at("late", FAST);
    player.show("Old");
    std::thread::sleep(ms(100));
    player.show("Causeway");
    for _ in 0..3 {
        let mut discord = Fake::at(fake::path("late"));
        let mut peer = discord.welcome();
        assert_eq!(peer.details(), on("Causeway"));
        drop((peer, discord));
        assert!(player.lost().contains("gone"));
    }
}

#[test]
fn every_kind_of_rubbish_ends_the_line_and_the_next_one_is_clean() {
    let (player, mut discord, mut peer) = meet("rubbish", FAST);
    let big = [frame::FRAME.to_le_bytes(), (frame::MOST as u32 + 1).to_le_bytes()].concat();
    let not_json = Frame { op: frame::FRAME, body: b"{\"evt\":".to_vec() }.bytes();
    let closed = Frame::json(frame::CLOSE, &json!({"code": 4000, "message": "Invalid Client ID"})).bytes();
    let half = Frame::json(frame::FRAME, &json!({"evt": "x"})).bytes()[..11].to_vec();
    let cases = [
        (b"HTTP/1.1 400 Bad Request".to_vec(), "how Discord speaks"),
        (big, "how Discord speaks"),
        (not_json, "no JSON"),
        (closed, "Invalid Client ID"),
        (half, "gone"),
    ];
    for (rubbish, why) in cases {
        peer.send(&rubbish);
        if why == "gone" {
            drop(peer);
        }
        let told = player.lost();
        assert!(told.contains(why), "{told}, and not {why}");
        peer = discord.welcome();
        assert_eq!(peer.details(), on("First"), "after {why}");
    }
}

#[test]
fn pieces_pings_and_refusals_are_all_in_a_days_work() {
    let mut discord = Fake::at(fake::path("pieces"));
    let player = Player::at("pieces", Pace { answer: ms(20_000), ..FAST });
    player.show("First");
    let mut peer = discord.call();
    peer.frame();
    let ready = Frame::json(frame::FRAME, &json!({"cmd": "DISPATCH", "evt": "READY", "data": {"狙": 1}}));
    for byte in ready.bytes() {
        peer.send(&[byte]);
    }
    peer.subscribed();
    assert_eq!(peer.details(), on("First"));
    peer.say(frame::PING, json!({"any": "thing"}));
    assert_eq!(peer.frame(), Frame::json(frame::PONG, &json!({"any": "thing"})));
    peer.say(frame::FRAME, json!({"cmd": "SET_ACTIVITY", "evt": null, "data": {}}));
    player.show("Second");
    assert_eq!(peer.details(), on("Second"));
    let heard: Vec<News> = player.news.try_iter().collect();
    assert_eq!(heard, [News::Ready, News::Taken]);
}

fn refuse(peer: &mut Peer, what: &str, why: &str) {
    peer.say(frame::FRAME, json!({"cmd": what, "evt": "ERROR", "data": {"code": 4000, "message": why}}));
}

/// What one Discord does not know, it refuses as a whole. Something plainer it takes.
#[test]
fn what_is_refused_goes_again_in_plainer_words() {
    let mut discord = Fake::at(fake::path("plain"));
    let player = Player::at("plain", FAST);
    let status = in_room("KJ4PX");
    player.presence.show(&status, Shows::default(), None);
    let mut peer = discord.welcome();
    let wanted = |plain| Activity::of(&status, Shows::default()).unwrap().json(None, plain);
    refuse(&mut peer, "SUBSCRIBE", "no such event");
    assert_eq!(peer.status(), wanted(Plain::Full));
    for plain in [Plain::NoLinks, Plain::NoJoin] {
        refuse(&mut peer, "SET_ACTIVITY", "child is bad");
        assert_eq!(peer.status(), wanted(plain));
    }
    refuse(&mut peer, "SET_ACTIVITY", "not even that");
    assert_eq!(peer.listen(ms(300)), Heard::Nothing, "there is nothing plainer");
    let refused: Vec<News> = player.news.try_iter().filter(|n| matches!(n, News::Refused(_))).collect();
    assert_eq!(refused.len(), 4);
}

#[test]
fn a_friend_lets_us_in_and_somebody_asks_to_come_in() {
    let (player, _discord, mut peer) = meet("join", FAST);
    let tell = |what: &str, data: Value| json!({"cmd": "DISPATCH", "evt": what, "data": data});
    for secret in [json!("rubbish"), json!(7), json!("ig1:join:kj4px")] {
        peer.say(frame::FRAME, tell("ACTIVITY_JOIN", json!({"secret": secret})));
    }
    assert_eq!(player.news(|n| matches!(n, News::Join(_))), News::Join("KJ4PX".into()));
    let bad = json!({"user": {"id": "1; drop", "username": "x"}});
    let user = json!({"id": "80351110224678912", "username": "nelly", "global_name": "Ne\u{202e}lly"});
    for user in [bad, json!({}), json!({ "user": user })] {
        peer.say(frame::FRAME, tell("ACTIVITY_JOIN_REQUEST", user));
    }
    let asks = News::Asks { id: "80351110224678912".into(), name: "Nelly".into() };
    assert_eq!(player.news(|n| matches!(n, News::Asks { .. })), asks);
    player.presence.show(&in_room("QUILL"), Shows::default(), None);
    assert_eq!(peer.details(), on("Causeway"));
    player.presence.answer("80351110224678912", true);
    player.presence.answer("80351110224678912", false);
    for cmd in ["SEND_ACTIVITY_JOIN_INVITE", "CLOSE_ACTIVITY_JOIN_REQUEST"] {
        assert_eq!(peer.command(cmd)["args"], json!({"user_id": "80351110224678912"}));
    }
}

#[test]
fn before_it_has_said_hello_nothing_counts() {
    let mut discord = Fake::at(fake::path("early"));
    let player = Player::at("early", Pace { answer: ms(20_000), ..FAST });
    player.show("First");
    let mut peer = discord.call();
    peer.frame();
    let join = json!({"cmd": "DISPATCH", "evt": "ACTIVITY_JOIN", "data": {"secret": "ig1:join:KJ4PX"}});
    peer.say(frame::FRAME, join.clone());
    peer.say(frame::FRAME, asks(80351110224678912));
    peer.ready();
    peer.subscribed();
    peer.say(frame::FRAME, json!({"cmd": "SUBSCRIBE", "evt": "ACTIVITY_JOIN", "data": join["data"]}));
    assert_eq!(peer.details(), on("First"));
    peer.say(frame::FRAME, json!({"cmd": "SET_ACTIVITY", "evt": null, "data": {}}));
    player.news(|n| *n == News::Taken);
    assert_eq!(player.news.try_iter().count(), 0);
}

/// Somebody who was let in, and then the line was lost or the match was left: that was another one.
#[test]
fn a_yes_is_for_the_match_that_was_asked_for() {
    let mut discord = Fake::at(fake::path("yes"));
    let player = Player::at("yes", FAST);
    let show = |code| player.presence.show(&in_room(code), Shows::default(), None);
    assert_eq!(show("KJ4PX").as_deref(), Some("instagib-KJ4PX"));
    let peer = discord.welcome();
    drop(peer);
    player.lost();
    player.presence.answer("80351110224678912", true);
    let mut peer = discord.welcome();
    assert_eq!(peer.details(), on("Causeway"));
    assert_eq!(peer.listen(ms(200)), Heard::Nothing, "they asked on the line before");
    // Nobody can come in any more.
    player.presence.show(&playing("Causeway"), Shows::default(), None);
    player.presence.answer("80351110224678912", true);
    assert_eq!(peer.command("CLOSE_ACTIVITY_JOIN_REQUEST")["args"], json!({"user_id": "80351110224678912"}));
}

/// Discord starts the game for whoever pressed Join there, and that is no wish to be seen.
#[test]
fn who_shows_nothing_still_hears_where_a_friend_is() {
    let mut discord = Fake::at(fake::path("listen"));
    let player = Player::at("listen", FAST);
    player.presence.show(&playing("Causeway"), Shows { on: false, ..Shows::default() }, None);
    assert!(discord.call_within(ms(200)).is_none(), "it is off");
    player.presence.listen();
    let mut peer = discord.welcome();
    peer.say(frame::FRAME, json!({"cmd": "DISPATCH", "evt": "ACTIVITY_JOIN", "data": {"secret": "ig1:join:KJ4PX"}}));
    assert_eq!(player.news(|n| matches!(n, News::Join(_))), News::Join("KJ4PX".into()));
    peer.gone();
}

#[test]
fn who_never_answers_is_left_and_called_again() {
    let mut discord = Fake::at(fake::path("hung"));
    let player = Player::at("hung", FAST);
    player.show("First");
    let mut silent = discord.call();
    assert!(player.lost().contains("does not answer"));
    assert_eq!(silent.frame().op, frame::HANDSHAKE);
    silent.gone();
    assert_eq!(discord.welcome().details(), on("First"));
}

#[test]
fn who_never_stops_talking_is_left() {
    let (player, _discord, mut peer) = meet("flood", FAST);
    let chatter = Frame::json(frame::FRAME, &json!({"evt": "x".repeat(60_000)})).bytes();
    for _ in 0..40 {
        peer.send(&chatter);
    }
    assert!(player.lost().contains("stop talking"));
}

/// Discord takes five in 20 seconds. The newest one always gets there.
#[test]
fn only_the_newest_goes_and_never_too_often() {
    // Each of them lasts a moment only, and one still gets through now and then.
    let pace = Pace { settle: ms(60_000), ..FAST };
    let (player, _discord, mut peer) = meet("often", pace);
    let start = Instant::now();
    let names: Vec<String> = (0..500).map(|n| format!("Run {n}")).collect();
    let mut seen = 0;
    for name in &names {
        player.show(name);
        std::thread::sleep(ms(1));
        while let Heard::Frame(_) = peer.listen(ms(0)) {
            seen += 1;
        }
    }
    while peer.details() != on("Run 499") {
        seen += 1;
    }
    let most = start.elapsed().as_millis() / pace.every.as_millis() + 1;
    assert!((2..=most).contains(&(seen + 1)), "{seen} and the last, at most {most}");
    assert_eq!(peer.listen(ms(300)), Heard::Nothing, "it was said already");
}

#[test]
fn what_lasts_a_moment_or_changes_nothing_is_not_sent() {
    let (player, _discord, mut peer) = meet("settle", Pace { settle: ms(300), ..FAST });
    player.show("A moment");
    player.show("Causeway");
    assert_eq!(peer.details(), on("Causeway"));
    player.show("A moment");
    player.show("Causeway");
    assert_eq!(peer.listen(ms(700)), Heard::Nothing);
}

#[test]
fn switched_off_it_clears_and_hangs_up_and_switched_on_it_is_back() {
    // Never again by itself: only the switch brings it back.
    let pace = Pace { again: [ms(600_000); 5], ..FAST };
    let (player, mut discord, mut peer) = meet("switch", pace);
    player.presence.show(&playing("First"), Shows { on: false, ..Shows::default() }, None);
    assert_eq!(peer.status(), Value::Null);
    peer.gone();
    assert!(discord.call_within(ms(200)).is_none(), "it is off");
    player.show("Second");
    assert_eq!(discord.welcome().details(), on("Second"));
}

/// Discord counts those that take a status away as well.
#[test]
fn whoever_plays_with_the_switch_does_not_flood_discord() {
    let pace = Pace { every: ms(10_000), ..FAST };
    let (player, mut discord, mut peer) = meet("flip", pace);
    let off = || player.presence.show(&playing("First"), Shows { on: false, ..Shows::default() }, None);
    off();
    assert_eq!(peer.status(), Value::Null);
    peer.gone();
    for _ in 0..3 {
        player.show("Second");
        let mut peer = discord.welcome();
        assert_eq!(peer.listen(ms(50)), Heard::Nothing, "too soon after the last");
        off();
        peer.gone();
    }
}

/// Around the start and the end of a match nothing is written, whatever is waiting.
#[test]
fn the_first_and_last_moments_of_a_match_are_quiet() {
    let pace = Pace { every: ms(10), settle: ms(0), ..FAST };
    let (player, _discord, mut peer) = meet("quiet", pace);
    let start = Instant::now() + ms(1000);
    let end = start + ms(1500);
    let mut came = Vec::new();
    while Instant::now() < end + ms(300) {
        let now = Instant::now();
        let clock = Clock {
            starts_in: start.saturating_duration_since(now),
            played: now.saturating_duration_since(start),
            left: Some(end.saturating_duration_since(now.max(start))),
        };
        player.show_in(&format!("Run {}", came.len()), Some(clock));
        std::thread::sleep(ms(5));
        while let Heard::Frame(_) = peer.listen(ms(0)) {
            came.push(Instant::now());
        }
    }
    let between = |from: Instant, to: Instant| came.iter().filter(|&&at| from <= at && at < to).count();
    assert!(between(start - ms(900), start) > 3, "before it");
    assert_eq!(between(start, start + ms(390)), 0, "the first moments");
    assert!(between(start + ms(400), end) > 3, "in the middle");
    assert_eq!(between(end - ms(350), end), 0, "the last moments");
}

#[test]
fn leaving_never_takes_long() {
    let leave = |player: Player| {
        let start = Instant::now();
        drop(player);
        start.elapsed()
    };
    let nobody = Player::at("nobody", FAST);
    nobody.show("First");
    std::thread::sleep(ms(50));
    assert!(leave(nobody) < ms(1500));
    let mut discord = Fake::at(fake::path("leaving"));
    let slow = Player::at("leaving", Pace { answer: ms(600_000), ..FAST });
    slow.show("First");
    let _silent = discord.call();
    assert!(leave(slow) < ms(1500));
}
