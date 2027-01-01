//! What is on and what comes, on the upper edge of Play: `src/game/events.ts`, `screens/Event.tsx`.

use aim_ui::prelude::*;
use ig_shell::kit::{self, CREAM, big, words};
use serde::Deserialize;

use crate::known::known;
use crate::parts::{INK, TOPS, coin};
use ig_shell::when::{self, DAY, HOUR};

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Event {
    pub kind: String,
    /// By the server's clock.
    pub from: f64,
    pub to: f64,
    pub map: Option<String>,
}

/// Something rare goes before the hour that is there every day, unless that is as close as this.
const SOON: f64 = 3.0 * HOUR;
const AHEAD: f64 = 48.0 * HOUR;

/// The one there is room for. What is on goes first, and of that what ends first.
fn to_show(events: &[Event], now: f64) -> Option<(&Event, bool)> {
    let on = events.iter().filter(|e| e.from <= now && e.to > now).min_by(|a, b| a.to.total_cmp(&b.to));
    if let Some(on) = on {
        return Some((on, true));
    }
    let coming = || events.iter().filter(|e| e.from > now);
    let next = coming().min_by(|a, b| a.from.total_cmp(&b.from))?;
    let rare = coming().filter(|e| e.kind != "rush" && e.from - now < AHEAD).min_by(|a, b| a.from.total_cmp(&b.from));
    Some((rare.filter(|_| next.from - now > SOON).unwrap_or(next), false))
}

#[derive(Debug, PartialEq)]
pub struct Says<'a> {
    pub on: bool,
    pub name: &'a str,
    /// Goes right behind the name.
    pub when: String,
    /// What is paid twice.
    pub twice: Option<&'a str>,
}

pub fn says(events: &[Event], now: f64) -> Option<Says<'static>> {
    let (event, on) = to_show(events, now)?;
    let kind = known().event(&event.kind)?;
    let weekend = event.kind == "xp" && event.to - event.from > 1.5 * DAY;
    let left = event.to - now;
    let (day, hour) = when::day_and_hour(if on { event.to } else { event.from }, now);
    let when = match (&event.map, on) {
        (_, false) if day.is_empty() => format!(" at {hour}"),
        (_, false) => format!(" {day} at {hour}"),
        (Some(map), _) => format!(", {}", known().map(map)),
        _ if left < DAY => format!(", {}", when::left(left)),
        _ => format!(", until {day} {hour}"),
    };
    let name = if weekend { "Double XP weekend" } else { kind.name.as_str() };
    Some(Says { on, name, when, twice: kind.twice.as_deref() })
}

/// "2x XP", or "2x" and a coin.
fn twice(ui: &mut Ui, what: &str) {
    let size = 22.0;
    let el = row().height(1.24 * size).gap(0.16 * size).pads(0.26 * size, 1.0, 0.26 * size, 0.0).rigid();
    el.round(0.14 * size).fill(kit::YELLOW).show(ui, |ui| {
        line(if what == "xp" { "2X XP" } else { "2X" }, big(size)).color(INK).show(ui);
        if what == "coins" {
            coin(ui, 0.73 * size);
        }
    });
}

/// Lit while it is on.
pub fn tab(ui: &mut Ui, says: &Says, left: f32, bottom: f32) {
    let paper = kit::cloth(kit::Tone::Paper);
    let (fill, ink) = if says.on { (paper.face, paper.ink) } else { (kit::cloth(kit::Tone::Plum).face, CREAM) };
    let start = if says.twice.is_some() { 8.0 } else { 14.0 };
    let el = row().inset(left, Len::Auto, Len::Auto, bottom).height(42.0).gap(9.0).pads(start, 0.0, 13.0, 0.0);
    el.corners(TOPS).fill(fill).show(ui, |ui| {
        if let Some(what) = says.twice {
            row().key(says.on).enter(Transition::pop(1.7, 340.0)).show(ui, |ui| twice(ui, what));
        }
        row().show(ui, |ui| {
            line(says.name, words(18.5)).color(ink).show(ui);
            line(&says.when, words(18.5)).color(ink).show(ui);
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(kind: &str, from: f64, to: f64) -> Event {
        Event { kind: kind.into(), from: from * HOUR, to: to * HOUR, map: None }
    }

    #[test]
    fn what_is_on_goes_before_what_comes_and_the_rare_before_the_daily() {
        let (rush, xp) = (event("rush", 10.0, 11.0), event("xp", 30.0, 84.0));
        let all = [rush.clone(), xp.clone()];
        let kind = |now: f64| to_show(&all, now * HOUR).map(|(e, on)| (e.kind.as_str(), on));
        assert_eq!(kind(0.0), Some(("xp", false)), "ten hours ahead of the daily one");
        assert_eq!(kind(8.0), Some(("rush", false)), "but not when that is close");
        assert_eq!(kind(10.5), Some(("rush", true)));
        assert_eq!(kind(40.0), Some(("xp", true)));
        assert_eq!(kind(90.0), None);
    }

    #[test]
    fn it_says_how_long_and_what_is_paid_twice() {
        let now = 1_798_766_793_151.0;
        let on = |kind: &str, hours: f64| Event {
            kind: kind.into(),
            from: now - HOUR,
            to: now + hours * HOUR,
            map: (kind == "map").then(|| "nuketown".into()),
        };
        let said = says(&[on("rush", 0.7)], now).unwrap();
        assert_eq!((said.name, said.when.as_str(), said.twice), ("Rush hour", ", 42 min left", Some("coins")));
        let said = says(&[on("xp", 50.0)], now).unwrap();
        assert_eq!(said.name, "Double XP weekend");
        assert!(said.when.starts_with(", until "), "{}", said.when);
        assert_eq!(says(&[on("map", 50.0)], now).unwrap().when, ", Cul-de-sac");
        assert!(says(&[on("something new", 5.0)], now).is_none());
    }
}
