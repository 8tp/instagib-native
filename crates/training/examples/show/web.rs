//! What the range shows, as the web's `TrainingHud` (`src/game/training/hud.ts`) has it: to look at both.

use ig_training::range::{Outcome, Range};
use ig_training::runs::{Line, Next, WeekNews, Who};
use ig_training::session::Phase;
use ig_training::tables::Drill;
use serde_json::{Map, Value, json};

pub fn course() -> Vec<i64> {
    let all: Value = serde_json::from_str(include_str!("../../tests/runs.json")).expect("the exporter writes JSON");
    let run = all["runs"].as_array().unwrap().iter().find(|r| r["id"] == "course").unwrap();
    serde_json::from_value(run["keys"].clone()).unwrap()
}

fn news(n: &WeekNews) -> Value {
    match n {
        WeekNews::Saving => json!({ "is": "saving" }),
        WeekNews::OldGame => json!({ "is": "old game", "reload": false }),
        WeekNews::Away | WeekNews::SignedOut => json!({ "is": "away" }),
        WeekNews::TooLong | WeekNews::Refused => json!({ "is": "refused" }),
        WeekNews::Saved(s) | WeekNews::Kept(s) => json!({
            "is": if matches!(n, WeekNews::Saved(_)) { "saved" } else { "kept" },
            "place": s.place, "of": s.of, "guest": s.guest, "paid": s.paid, "over": s.over,
        }),
    }
}

fn result(r: &Outcome) -> Value {
    let marks: Vec<Value> =
        r.marks.iter().map(|m| json!({ "x": m.x, "y": m.y, "hit": m.hit, "head": m.head, "wall": m.wall })).collect();
    let splits: Vec<Value> =
        r.splits.iter().map(|s| json!({ "part": s.part, "time": s.time, "best": s.best })).collect();
    json!({
        "key": r.n, "drill": r.drill.id(), "score": r.score, "against": r.against, "level": r.level.map(|l| l.0),
        "next": r.level.map(|l| l.1), "shots": r.shots, "landed": r.landed, "lost": r.lost, "falls": r.falls,
        "perHit": r.per_hit, "marks": marks, "splits": splits, "medal": r.medal, "limits": r.limits, "best": r.best,
        "isBest": r.is_best, "tip": r.tip, "tried": r.tried,
    })
}

fn next(n: &Next) -> Value {
    let (who, name, medal) = match &n.who {
        Who::You => ("you", "", 0),
        Who::Medal(m) => ("medal", "", *m),
        Who::Player(name) => ("player", name.as_str(), 0),
    };
    json!({ "who": who, "name": name, "medal": medal, "score": n.score })
}

pub fn state(range: &Range) -> Value {
    let bests = Drill::ALL.into_iter().filter_map(|d| {
        let best = range.best(d)?;
        Some((d.id().to_owned(), json!({ "score": best.score, "medal": d.medal(best.score) })))
    });
    let line = |l: &Line| json!({ "place": l.place, "name": l.name, "score": l.score, "me": l.me });
    let done = range.phase() == Phase::Done;
    let week = range.week().map(|w| {
        let board: Vec<Value> = range.week_lines().iter().map(line).collect();
        let up = range.next().filter(|_| !done).map(|n| next(&n));
        json!({ "id": w.id(), "lives": range.lives(), "next": up, "news": range.week_news().map(news), "board": board })
    });
    let course = range.drill() == Some(Drill::Course);
    json!({
        "weekly": week, "drill": range.drill().map(Drill::id), "left": range.left(), "split": range.behind(),
        "phase": match range.phase() { Phase::Ready => "ready", Phase::Live => "live", Phase::Done => "done" },
        "time": course.then(|| range.score()), "score": range.score(),
        "against": range.against().map(|a| a.0), "level": range.against().map_or(3, |a| a.1),
        "miss": range.last_miss().map(|m| json!({ "n": m.n, "side": m.side, "up": m.up })), "down": false,
        "result": range.result().map(result), "list": range.list_is_open(), "at": range.line(),
        "bests": bests.collect::<Map<String, Value>>(), "first": range.is_first_minute().then_some("look"),
    })
}
