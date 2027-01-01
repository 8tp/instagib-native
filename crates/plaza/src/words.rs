//! What the server says no to, and why something is over, in a few words: `screens/plaza/words.ts`.

use std::sync::OnceLock;

use ig_items::count;
use serde::Deserialize;

use crate::tables::tables;
use crate::talk::UNSURE;
use crate::wire::{AskNo, BattleEnd, BattleNo, By, Gate, Side, Stopped, TradeEnd, TradeNo, Win};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Day {
    max_credits_per_day: i64,
}

pub fn number(n: i64) -> String {
    count(n.unsigned_abs())
}

/// What comes in counts, coins and things. `name`: it is too much for them.
fn over_a_day(name: Option<&str>) -> String {
    static MOST: OnceLock<i64> = OnceLock::new();
    let most = *MOST.get_or_init(|| ig_items::all().part::<Day>("trade").map_or(0, |d| d.max_credits_per_day));
    let whose = name.map_or("your".into(), |n| format!("{n}’s"));
    format!("Over {whose} {} a day. Things count, too", number(most))
}

/// `reasonText`: of a code that is none of the Drive-in's own.
fn reason(code: &str, need: Option<f64>) -> String {
    let n = |or: i64| number(need.map_or(or, |v| v as i64));
    match code {
        "insufficient" => "Not enough coins".into(),
        "level" | "gate_level" => format!("From level {}", n(5)),
        "matches" | "gate_matches" => format!("After {} matches", n(10)),
        "age" | "gate_age" => "One day after you signed up".into(),
        "gate_guest" => "Sign in to trade".into(),
        "guest" => "Sign in first".into(),
        "daily_credits" => format!("Over your {} a day. Things count, too", n(5000)),
        "rate_limited" => "Slow down".into(),
        "same_network" => "You two share a network".into(),
        "self_trade" => "That’s you".into(),
        code if code.starts_with("partner_") => "They can’t trade yet".into(),
        _ => "That didn’t work".into(),
    }
}

/// `left`: seconds until they can be asked again.
pub fn ask_no(no: &AskNo, name: &str, left: f64) -> String {
    match no.why.as_str() {
        "their_gate" => format!("{name} can’t trade yet"),
        "far" => "Too far away".into(),
        "gone" => format!("{name} has left"),
        "busy" => format!("{name} is busy"),
        "you_busy" => "Not now".into(),
        "again" if left <= 0.0 => "You have asked already".into(),
        "again" if left < 60.0 => format!("Ask again in {} s", left.ceil()),
        "again" => format!("Ask again in {} min", (left / 60.0).ceil()),
        "too_many" => format!("{} at a time", no.need.unwrap_or(tables().ask.open as f64)),
        "refuses" => format!("{name} takes no requests"),
        "daily_battles" => "No more battles today".into(),
        "closed" => "No battles right now".into(),
        "daily_trades" => "No more trades today".into(),
        why => reason(why, no.need.filter(|_| why != "gate_age")),
    }
}

pub fn trade_no(no: &TradeNo, name: &str) -> String {
    let they = no.whose == Some(Side::They);
    let of = |theirs: String, ours: &str| if they { theirs } else { ours.into() };
    match no.why.as_str() {
        "item_unavailable" => of(format!("{name} hasn’t got it any more"), "You haven’t got it any more"),
        "item_bound" => "That can’t be traded".into(),
        "too_many_items" => format!("{} things at most", tables().most_things),
        "insufficient" => of(format!("{name} hasn’t got the coins"), "Not enough coins"),
        "daily_credits" => over_a_day(they.then_some(name)),
        "daily_trades" => of(format!("No more trades today for {name}"), "No more trades today"),
        "locked" => "Go back first".into(),
        _ => "That didn’t work".into(),
    }
}

// --- the case battle

pub fn battle_stopped(s: &Stopped, name: &str) -> String {
    let they = s.whose == Side::They;
    let of = |theirs: String, ours: &str| if they { theirs } else { ours.into() };
    match s.why.as_str() {
        "insufficient" => of(format!("{name} hasn’t got the coins"), "Not enough coins"),
        "daily_battles" => of(format!("No more battles today for {name}"), "No more battles today"),
        "daily_coins" => of(format!("{name} has reached the day’s limit"), "That’s over your limit for today"),
        "daily_trades" => of(format!("No more trades today for {name}"), "No more trades today"),
        "daily_credits" => over_a_day(they.then_some(name)),
        "closed" => "No battles right now".into(),
        _ if they => format!("{name} can’t battle yet"),
        why => reason(why, s.need.filter(|_| why != "gate_age")),
    }
}

pub fn battle_no(no: &BattleNo, name: &str) -> String {
    match no.why.as_str() {
        "failed" | "bad_request" | "old" | "early" | "too_fast" => "That didn’t work. Nobody paid".into(),
        why => battle_stopped(&Stopped { why: why.into(), whose: no.whose.unwrap_or(Side::You), need: no.need }, name),
    }
}

pub fn battle_ended(end: &BattleEnd, name: &str) -> String {
    match end.why.as_str() {
        "off" => "No battles right now".into(),
        UNSURE => "Connection lost. The battle may have begun: look in your Locker in a minute".into(),
        why => over(why, end.by, name, "Nobody paid"),
    }
}

pub fn ended(end: &TradeEnd, name: &str) -> String {
    if end.why == UNSURE {
        return "Connection lost. Your trade may have gone through: look in your Locker".into();
    }
    over(&end.why, end.by, name, "Nothing changed hands")
}

fn over(why: &str, by: By, name: &str, same: &str) -> String {
    match (why, by) {
        ("asleep", By::You) => format!("You fell asleep. {same}"),
        ("asleep", _) => format!("{name} fell asleep. {same}"),
        (_, By::They) => format!("{name} left. {same}"),
        _ => same.into(),
    }
}

// --- places

/// Why we may not trade, sell or sit yet. None: we may.
pub fn gate_no(gate: &Gate) -> Option<String> {
    if gate.ok {
        return None;
    }
    let why = gate.reason.as_deref().unwrap_or_default();
    let need = gate.need.filter(|_| why != "age");
    Some(if why == "guest" { reason("guest", need) } else { reason(&format!("gate_{why}"), need) })
}

pub fn park_no(why: &str, gate: &Gate) -> String {
    match why {
        "taken" => "Taken".into(),
        "far" => "Too far away".into(),
        "fast" => "One moment".into(),
        _ => gate_no(gate).unwrap_or("Not yet".into()),
    }
}

pub fn sit_no(why: &str, gate: &Gate) -> String {
    match why {
        "closed" => "Closed".into(),
        "taken" => "Taken".into(),
        "far" => "Too far away".into(),
        "busy" => "You are trading".into(),
        _ => gate_no(gate).unwrap_or("Not yet".into()),
    }
}

pub fn won_big(win: &Win) -> String {
    let coins = win.coins.map_or(String::new(), |c| format!(": {}", number(c)));
    format!("{} won the jackpot{coins}", win.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_names_who_it_is_about() {
        let no =
            |why: &str, whose| TradeNo { id: 1, what: "ready".into(), why: why.into(), whose, uid: None, need: None };
        assert_eq!(trade_no(&no("insufficient", Some(Side::They)), "pal"), "pal hasn’t got the coins");
        assert_eq!(trade_no(&no("insufficient", Some(Side::You)), "pal"), "Not enough coins");
        assert_eq!(trade_no(&no("daily_credits", None), "pal"), "Over your 5,000 a day. Things count, too");
        let gate = Gate { ok: false, reason: Some("level".into()), need: Some(5.0) };
        assert_eq!(sit_no("gate", &gate), "From level 5");
    }

    #[test]
    fn one_hears_when_somebody_can_be_asked_again() {
        let no = AskNo { kind: crate::wire::Kind::Trade, to: "a".into(), why: "again".into(), need: None, until: None };
        assert_eq!(ask_no(&no, "pal", 12.2), "Ask again in 13 s");
        assert_eq!(ask_no(&no, "pal", 61.0), "Ask again in 2 min");
        assert_eq!(ask_no(&no, "pal", 0.0), "You have asked already");
    }
}
