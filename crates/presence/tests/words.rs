//! Every state as Discord gets it.

use ig_presence::{Activity, Doing, Kind, Map, Match, Place, Plain, Room, Score, Shows, Status, Time, Who};
use serde_json::{Value, json};

const WHO: Who = Who { name: Some("Quill"), level: Some(47) };
const CAUSEWAY: Map = Map { id: "causeway", name: "Causeway" };
const SITE: &str = "https://instagib.win";

fn game(kind: Kind, score: Score) -> Match {
    Match { kind, map: CAUSEWAY, score }
}

fn lines(doing: Doing, shows: Shows) -> [String; 2] {
    let activity = Activity::of(&Status { who: WHO, doing, room: None }, shows).unwrap();
    [activity.details().into(), activity.state().unwrap_or_default().into()]
}

#[test]
fn every_state_has_its_words() {
    let against = Some("zippier73");
    let alone = Score::Alone { kills: 12, place: 2 };
    let duel = Score::Duel { ours: 5, theirs: 3, against };
    let (teams, points) = (Score::Teams { ours: 14, theirs: 11 }, Score::Points { points: 1, place: 1 });
    let cases = [
        (Doing::Pages(Place::Menu), ["In the menu", "Quill · Level 47"]),
        (Doing::Pages(Place::Casino), ["In the casino", "Quill · Level 47"]),
        (Doing::Seeking { ranked: false }, ["Looking for a match", "Quill · Level 47"]),
        (Doing::Seeking { ranked: true }, ["Looking for a ranked duel", "Quill · Level 47"]),
        (Doing::Playing(game(Kind::Ffa, Score::None)), ["Free for all on Causeway", "Quill · Level 47"]),
        (Doing::Playing(game(Kind::Ffa, alone)), ["Free for all on Causeway", "12 kills, 2nd place"]),
        (Doing::Playing(game(Kind::Bots, alone)), ["Against bots on Causeway", "12 kills, 2nd place"]),
        (Doing::Playing(game(Kind::Teams, teams)), ["Team match on Causeway", "14 to 11"]),
        (Doing::Playing(game(Kind::Hill, points)), ["King of the Hill on Causeway", "1 point, 1st place"]),
        (Doing::Playing(game(Kind::Ranked, duel)), ["Ranked duel on Causeway", "5 to 3 against zippier73"]),
        (
            Doing::Over { of: game(Kind::Ffa, alone), won: false },
            ["Done on Causeway", "Free for all · 12 kills, 2nd place"],
        ),
        (Doing::Over { of: game(Kind::Duel, duel), won: true }, ["Won on Causeway", "Duel · 5 to 3 against zippier73"]),
        (Doing::Over { of: game(Kind::Teams, teams), won: false }, ["Lost on Causeway", "Team match · 14 to 11"]),
        (Doing::Watching(game(Kind::Duel, duel)), ["Watching a duel on Causeway", "Quill · Level 47"]),
    ];
    for (doing, words) in cases {
        assert_eq!(lines(doing, Shows::default()), words, "{doing:?}");
    }
    for (place, th) in [(1, "1st"), (3, "3rd"), (4, "4th"), (11, "11th"), (12, "12th"), (21, "21st"), (113, "113th")] {
        let [_, state] = lines(Doing::Playing(game(Kind::Ffa, Score::Alone { kills: 1, place })), Shows::default());
        assert_eq!(state, format!("1 kill, {th} place"));
    }
}

/// Each switch takes away what it says, everywhere.
#[test]
fn nothing_is_said_that_is_switched_off() {
    let duel = game(Kind::Duel, Score::Duel { ours: 5, theirs: 3, against: Some("zippier73") });
    let all = [
        Doing::Pages(Place::Menu),
        Doing::Seeking { ranked: true },
        Doing::Playing(duel),
        Doing::Over { of: duel, won: true },
        Doing::Watching(duel),
    ];
    let room = Some(Room { code: "KJ4PX", open: true, people: 3, seats: 8 });
    for doing in all {
        let status = Status { who: WHO, doing, room };
        assert_eq!(Activity::of(&status, Shows { on: false, ..Shows::default() }), None);
        let sent = |shows| Activity::of(&status, shows).unwrap().json(None, Plain::Full).to_string();
        let nameless = sent(Shows { name: false, ..Shows::default() });
        assert!(!nameless.contains("Quill") && !nameless.contains("47") && !nameless.contains("zippier"), "{nameless}");
        let vague = sent(Shows { game: false, ..Shows::default() });
        assert!(!["auseway", "uel", "5 to 3", "anked"].iter().any(|w| vague.contains(w)), "{vague}");
        let closed = sent(Shows { join: false, ..Shows::default() });
        assert!(!closed.contains("KJ4PX") && !closed.contains("party") && !closed.contains("secrets"), "{closed}");
    }
    let bare = Shows { name: false, game: false, ..Shows::default() };
    assert_eq!(lines(Doing::Playing(duel), bare), ["In a match", "Playing"]);
}

#[test]
fn an_open_match_as_discord_gets_it() {
    let doing = Doing::Playing(game(Kind::Ffa, Score::Alone { kills: 12, place: 2 }));
    let room = Some(Room { code: "KJ4PX", open: true, people: 3, seats: 8 });
    let activity = Activity::of(&Status { who: WHO, doing, room }, Shows::default()).unwrap();
    assert_eq!(activity.party(), Some([3, 8]));
    let into = format!("{SITE}/?join=KJ4PX");
    let wanted = json!({
        "type": 0,
        "instance": false,
        "details": "Free for all on Causeway",
        "details_url": into,
        "state": "12 kills, 2nd place",
        "timestamps": {"end": 1_800_000_000},
        "assets": {
            "large_image": format!("{SITE}/maps/causeway.webp"),
            "large_text": "Causeway",
            "large_url": into,
            "small_image": format!("{SITE}/apple-touch-icon.png"),
            "small_text": "Quill · Level 47",
            "small_url": SITE,
        },
        "party": {"id": "instagib-KJ4PX", "size": [3, 8]},
        "secrets": {"join": "ig1:join:KJ4PX"},
    });
    let time = Some(Time::Until(1_800_000_000));
    assert_eq!(activity.json(time, Plain::Full), wanted);
    let plainer = activity.json(time, Plain::NoLinks);
    assert!(!plainer.to_string().contains("_url") && plainer["secrets"] == wanted["secrets"], "{plainer}");
    let plainest = activity.json(time, Plain::NoJoin);
    assert!(!plainest.to_string().contains("KJ4PX") && plainest.get("party").is_none(), "{plainest}");
    assert_eq!(plainest["buttons"], json!([{"label": "Play Instagib", "url": SITE}]));
}

/// Buttons and a way in do not go together: Discord refuses both.
#[test]
fn a_match_without_a_way_in_has_a_button() {
    let doing = Doing::Playing(game(Kind::Ffa, Score::None));
    let room = Room { code: "KJ4PX", open: true, people: 3, seats: 8 };
    let sent = |room: Room, shows| -> Value {
        Activity::of(&Status { who: WHO, doing, room: Some(room) }, shows).unwrap().json(None, Plain::Full)
    };
    let (all, private) = (Shows::default(), Shows { private: true, ..Shows::default() });
    let closed = Room { open: false, ..room };
    for (room, shows, way_in) in [
        (room, all, true),
        (closed, all, false),
        (closed, private, true),
        (closed, Shows { join: false, ..private }, false),
        (Room { people: 8, ..room }, all, false),
        (Room { code: "../x", ..room }, all, false),
    ] {
        let sent = sent(room, shows);
        assert_eq!((sent.get("secrets").is_some(), sent.get("buttons").is_some()), (way_in, !way_in), "{room:?}");
    }
    // Only whoever presses Join gets to know a private code.
    let mut hidden = sent(closed, private);
    hidden["secrets"].take();
    assert!(!hidden.to_string().contains("KJ4PX"), "{hidden}");
}

#[test]
fn names_from_outside_stay_in_their_line() {
    let map = Map { id: "gone", name: "\u{202e}x\n\ny\u{0}" };
    let long = "z".repeat(4000);
    let score = Score::Duel { ours: 1, theirs: 2, against: Some(&long) };
    let doing = Doing::Playing(Match { kind: Kind::Duel, map, score });
    let who = Who { name: Some(&long), level: None };
    let sent = Activity::of(&Status { who, doing, room: None }, Shows::default()).unwrap().json(None, Plain::Full);
    assert_eq!(sent["details"], "Duel on x y");
    for line in [&sent["details"], &sent["state"], &sent["assets"]["large_text"]] {
        let units = line.as_str().unwrap().encode_utf16().count();
        assert!((2..=128).contains(&units), "{line}");
    }
    // A map the site has no picture of leaves the logo.
    assert_eq!(sent["assets"]["large_image"], format!("{SITE}/apple-touch-icon.png"));
}
