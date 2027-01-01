//! Our card, the three numbers that count beside it, and the rest below.

use std::sync::Arc;

use aim_ui::prelude::*;
use ig_items::count;
use ig_shell::kit::{self, LABEL, big, words};

use crate::card;
use crate::known::{known, tenths};
use crate::progress::same;
use crate::wire::{Numbers, Profile, Sheet};

#[derive(Debug, PartialEq)]
struct Stat {
    name: &'static str,
    value: String,
    unit: &'static str,
    /// Beside a large one: how many out of a hundred.
    more: Option<String>,
}

#[derive(Default)]
pub struct Stats {
    from: Option<Arc<Sheet>>,
    /// For guests, whose numbers stand in their profile.
    profile: Option<Profile>,
    all: Vec<Stat>,
}

/// A number, or its best: "–" when nothing was hit yet.
pub fn accuracy(n: Option<f64>) -> String {
    match n.unwrap_or(0.0).round() {
        n if n > 0.0 => format!("{n}%"),
        _ => "–".into(),
    }
}

fn stats_of(n: &Numbers) -> Vec<Stat> {
    let stat = |name, value: String, unit| Stat { name, value, unit, more: None };
    let share = (n.games > 0).then(|| format!("{}%", (n.wins as f64 / n.games as f64 * 100.0).round()));
    let mut all = vec![
        stat("Kills", count(n.kills), ""),
        Stat { more: share, ..stat("Wins", count(n.wins), "") },
        stat("Headshots", count(n.headshots), ""),
        stat("K/D", format!("{:.2}", n.kills as f64 / n.deaths.max(1) as f64), ""),
        stat("Best streak", count(n.streak), ""),
        stat("Matches", count(n.games), ""),
    ];
    if n.accuracy.unwrap_or(0.0).round() > 0.0 {
        all.insert(2, stat("Best accuracy", accuracy(n.accuracy), ""));
    }
    if n.speed > 0.0 {
        all.push(stat("Top speed", tenths_of(n.speed), "m/s"));
    }
    if n.metres > 0.0 {
        all.push(stat("Distance", tenths_of(n.metres / 1000.0), "km"));
    }
    if n.far > 0 {
        all.push(stat("Long shots", count(n.far), ""));
    }
    all
}

/// Always with its decimal.
fn tenths_of(n: f64) -> String {
    let s = tenths((n * 10.0).round() / 10.0);
    if s.contains('.') { s } else { format!("{s}.0") }
}

/// What a card already says is not said again beside it.
fn beside(all: Vec<Stat>, sheet: Option<&Sheet>) -> Vec<Stat> {
    let on_card = sheet.and_then(|s| s.card.as_ref()).map_or(&[][..], |c| &c.stats);
    let said = |name: &str| {
        on_card.iter().any(|s| match s.label.as_str() {
            "ACCURACY" => name == "Best accuracy",
            "GAMES" => name == "Matches",
            label => known().number_name(label) == name,
        })
    };
    all.into_iter().filter(|s| !said(s.name)).collect()
}

impl Stats {
    pub fn look(&mut self, sheet: Option<&Arc<Sheet>>, profile: &Profile) {
        if same(sheet, &self.from) && self.profile.as_ref() == Some(profile) {
            return;
        }
        let numbers = match sheet {
            Some(s) => s.numbers.clone(),
            None => profile.stats.as_ref().map(|s| s.numbers()).unwrap_or_default(),
        };
        self.all = beside(stats_of(&numbers), sheet.map(Arc::as_ref));
        (self.from, self.profile) = (sheet.cloned(), Some(profile.clone()));
    }

    pub fn view(&self, ui: &mut Ui) {
        let first = &self.all[..self.all.len().min(3)];
        let rest = &self.all[first.len()..];
        let mine = self.from.as_ref().and_then(|s| s.card.as_ref());
        if let Some(c) = mine {
            row().gap(56.0).align(Align::Start).show(ui, |ui| {
                // Narrow windows have less room for it beside the numbers.
                let one = 19.4_f32.min((kit::room(ui).w - 2.0 * kit::room(ui).edge - 300.0 - 250.0) / card::WIDE);
                card::card(ui, c, one);
                let tall = col().height(card::HIGH * one).justify(Justify::Between);
                tall.show(ui, |ui| first.iter().for_each(|s| large(ui, s)));
            });
        } else {
            row().gap(56.0).align(Align::Start).show(ui, |ui| {
                for s in first {
                    col().key(s.name).expand(1.0).width(0.0).align(Align::Start).show(ui, |ui| large(ui, s));
                }
            });
        }
        row().gap(24.0).margin_top(58.0).align(Align::Start).show(ui, |ui| {
            for s in rest {
                col().key(s.name).expand(1.0).width(0.0).gap(6.0).align(Align::Start).show(ui, |ui| {
                    kit::on_picture(s.name, LABEL).show(ui);
                    value(ui, s, 42.0 * 1.32);
                });
            }
        });
    }
}

fn large(ui: &mut Ui, s: &Stat) {
    col().key(s.name).gap(6.0).align(Align::Start).show(ui, |ui| {
        kit::on_picture(s.name, LABEL).show(ui);
        row().gap(12.0).align(Align::End).show(ui, |ui| {
            value(ui, s, 66.0 * 1.12);
            if let Some(more) = &s.more {
                kit::on_picture(more, LABEL).margin_bottom(8.0).show(ui);
            }
        });
    });
}

fn value(ui: &mut Ui, s: &Stat, size: f32) {
    row().gap(0.1 * size).align(Align::End).show(ui, |ui| {
        kit::on_picture(&s.value, big(size)).show(ui);
        if !s.unit.is_empty() {
            kit::on_picture(s.unit, words(0.42 * size)).margin_bottom(0.1 * size).show(ui);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_on_the_card_is_not_said_twice() {
        // From `GET /api/card`, for tester.
        let text = r#"{ "ok": true, "numbers": { "kills": 423, "deaths": 238, "wins": 8, "games": 24, "streak": 8,
            "headshots": 132, "accuracy": 0.48, "rating": null, "far": 0, "metres": 12345, "speed": 20, "feats": 15 },
            "card": { "name": "tester", "level": 88, "style": "card.slate", "stats": [
            { "label": "KILLS", "value": "423" }, { "label": "WINS", "value": "8" }, { "label": "BEST STREAK", "value": "8" }] } }"#;
        let sheet: Sheet = serde_json::from_str(text).unwrap();
        let all = beside(stats_of(&sheet.numbers), Some(&sheet));
        let said: Vec<_> = all.iter().map(|s| (s.name, s.value.as_str(), s.unit)).collect();
        let want = [
            ("Headshots", "132", ""),
            ("K/D", "1.78", ""),
            ("Matches", "24", ""),
            ("Top speed", "20.0", "m/s"),
            ("Distance", "12.3", "km"),
        ];
        assert_eq!(said, want);
        assert_eq!(stats_of(&sheet.numbers)[1].more.as_deref(), Some("33%"));
    }
}
