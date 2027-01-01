//! What a case can give and how often: the server's own published numbers, for everyone, before
//! anything is opened or paid. `src/screens/case/Chances.tsx`.

use aim_ui::prelude::*;
use ig_items::{Quality, Slot, all};
use ig_shell::kit::{self, Tone, slab};

use super::deck::{Kind, TIERS};
use crate::bits::question;
use crate::known::{color, known};

/// A number of the server, the quality it is about, the kinds that is rolled on, and what else.
type Row = (&'static str, Quality, &'static [Slot], &'static str);
const ROWS: [Row; 6] = [
    ("unusualHat", Quality::Unusual, &[Slot::Hat], ""),
    ("unusualHatLegendaryPlus", Quality::Unusual, &[Slot::Hat], "Legendary and up"),
    ("unusualEmote", Quality::Unusual, &[Slot::Emote], ""),
    ("strange", Quality::Strange, &[Slot::Finish, Slot::Beam, Slot::Finisher], ""),
    ("killstreak", Quality::Killstreak, &[Slot::Finish], ""),
    ("professional", Quality::Professional, &[Slot::Finish], ""),
];

fn percent(p: f64) -> String {
    let words = format!("{:.2}", p * 100.0);
    format!("{}%", words.trim_end_matches('0').trim_end_matches('.'))
}

/// Which kinds it is about. Said only where a case has others too.
fn kinds(row: &Row, kind: &Kind) -> String {
    let word = |s: &Slot| match s {
        Slot::Hat => "hats",
        Slot::Emote => "taunts",
        Slot::Finish => "guns",
        Slot::Beam => "beams",
        _ => "finishers",
    };
    let here: Vec<&str> = row.2.iter().filter(|s| kind.slots.contains(s)).map(word).collect();
    let of = if here.len() < kind.slots.len() { here.join(", ") } else { String::new() };
    [of.as_str(), row.3].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(", ")
}

fn line_of(ui: &mut Ui, key: usize, ink: Color, name: &str, more: &str, part: f64) {
    row().key(key).height(35.2).align(Align::Center).show(ui, |ui| {
        block().size(16.0, 16.0).round(3.0).fill(ink).leaf(ui);
        block().width(12.0).leaf(ui);
        kit::on_picture(name, kit::LABEL).show(ui);
        if !more.is_empty() {
            kit::on_picture(more, kit::TEXT).color(kit::CREAM.alpha(0.8)).margin_left(11.0).show(ui);
        }
        spring(ui);
        kit::on_picture(&percent(part), kit::LABEL).show(ui);
    });
}

/// False: it was closed.
pub fn chances(ui: &mut Ui, kind: &Kind) -> bool {
    let mut close = false;
    let open = question(ui, "chances", 490.0, |ui| {
        kit::on_picture("Chances", kit::big(52.0)).margin_bottom(1.0).show(ui);
        col().show(ui, |ui| {
            for (i, t) in TIERS.iter().enumerate() {
                let part = kind.odds.get(t).copied().unwrap_or(0.0);
                if part > 0.0 {
                    line_of(ui, i, color(&all().tier(*t).color), known().word(*t), "", part);
                }
            }
            let mut first = true;
            for (i, r) in ROWS.iter().enumerate() {
                let Some(part) = kind.quality_odds.get(r.0).copied().filter(|p| *p > 0.0) else { continue };
                if std::mem::take(&mut first) {
                    block().height(18.0).leaf(ui);
                }
                let Some(q) = all().quality(r.1) else { continue };
                line_of(ui, 10 + i, color(&q.tone), &q.label, &kinds(r, kind), part);
            }
        });
        row().margin_top(0.0).show(ui, |ui| {
            let r = slab("Close").tone(Tone::Yellow).show(ui);
            if ui.focused().is_none() {
                ui.focus_quietly(r.id);
            }
            close = r.clicked;
        });
    });
    open && !close
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cases::deck::tests::kind;

    #[test]
    fn a_number_says_what_it_is_about_only_where_there_is_more() {
        assert_eq!([0.5, 0.125, 0.065, 0.0123].map(percent), ["50%", "12.5%", "6.5%", "1.23%"]);
        let (hat, vault) = (kind("hat"), kind("vault"));
        assert_eq!((kinds(&ROWS[0], &hat), kinds(&ROWS[1], &hat)), (String::new(), "Legendary and up".into()));
        assert_eq!(kinds(&ROWS[1], &vault), "hats, Legendary and up");
        assert_eq!(kinds(&ROWS[3], &vault), "guns, beams, finishers");
    }
}
