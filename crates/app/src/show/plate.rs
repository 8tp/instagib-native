//! What our gun is, while we look it over: its name, which one of its kind, and the kills it has counted
//! on the way to its next rank (`src/screens/live/Inspect.tsx`). Upper right, clear of the gun, which
//! comes up in the lower middle.

use aim_ui::prelude::*;
use ig_items::{Instance, Quality, all, count};

use crate::kit;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plate {
    /// The words before its name; the rank of one that counts grows with its kills.
    before: Vec<String>,
    counts: Option<usize>,
    name: String,
    tier: [f32; 3],
    facts: String,
}

impl Plate {
    /// `gun`: the copy of it that we own. `id`: what it is, when there is none.
    pub fn of(gun: Option<&Instance>, id: &str) -> Plate {
        let known = all().item(gun.map_or(id, |g| &g.def));
        let tier = gun.map(Instance::tier).or_else(|| Some(known?.tier)).unwrap_or_default();
        let named = gun.and_then(|g| g.attrs.custom_name.clone()).or_else(|| Some(known?.name.clone()));
        let seed = gun.and_then(|g| g.attrs.seed).map(|seed| format!("Pattern {seed}"));
        let facts: Vec<String> = seed.into_iter().chain(gun.map(|g| format!("#{}", g.mint))).collect();
        let strange = |g: &Instance| {
            let one = Instance { quality: vec![Quality::Strange], ..g.clone() };
            g.is(Quality::Strange).then(|| one.prefix().first().map(|t| t.text.clone())).flatten()
        };
        let before: Vec<String> = gun.map(|g| g.prefix().into_iter().map(|t| t.text).collect()).unwrap_or_default();
        Plate {
            counts: gun.and_then(strange).and_then(|rank| before.iter().position(|w| *w == rank)),
            before,
            name: named.unwrap_or_else(|| "Railgun".into()),
            tier: super::linear(&all().tier(tier).color),
            facts: facts.join("  "),
        }
    }

    /// Its whole name, with so many kills.
    fn title(&self, kills: Option<u32>) -> String {
        let mut words = self.before.clone();
        if let Some((rank, kills)) = self.counts.and_then(|i| words.get_mut(i)).zip(kills) {
            *rank = all().rank(kills).into();
        }
        words.push(self.name.clone());
        words.join(" ")
    }

    /// `kills`: `None` for a gun that counts nothing. `age`: seconds since we began to look.
    pub fn view(&self, ui: &mut Ui, kills: Option<u32>, age: f32) {
        let o = kit::over();
        let seen = (age / 0.16).clamp(0.0, 1.0);
        let [r, g, b] = self.tier;
        let tier = o.own(Color { r, g, b, a: 1.0 }.mix(Color::hex(0x00FF_FFFF), 0.28));
        let plate = col().inset(Len::Auto, pct(26.0), 36.0, Len::Auto).width(320.0).gap(4.0);
        let plate = plate.pad_x(16.0).pad_y(14.0).round(5.0).fill(o.panel).opacity(seen * (2.0 - seen)).inert();
        plate.key("o-gun").show(ui, |ui| {
            kit::on_panel(&self.title(kills), kit::words(26.0), tier).max_lines(0).show(ui);
            if !self.facts.is_empty() {
                kit::on_panel(&self.facts, kit::TEXT, o.text).show(ui);
            }
            let Some(kills) = kills else { return };
            row().pad_y(6.0).justify(Justify::Between).show(ui, |ui| {
                kit::on_panel(all().rank(kills), kit::LABEL, o.text).show(ui);
                kit::on_panel(&format!("{} kills", count(kills.into())), kit::LABEL, o.text).show(ui);
            });
            let at = along(kills, ig_render::moments::tables().ranks());
            ui.canvas(block().height(9.0), |p, size| {
                p.fill(size.to_rect(), Color::hex(0x002E_183C).alpha(0.55));
                p.fill(rect(0.0, 0.0, size.x * at, size.y), kit::palette().fill);
            });
        });
    }
}

/// How far from the last rank to the next, 0 to 1; the last one is the end of it.
fn along(kills: u32, ranks: &[u32]) -> f32 {
    let from = ranks.iter().rev().find(|r| kills >= **r).copied().unwrap_or(0);
    let next = ranks.iter().find(|r| **r > kills);
    next.map_or(1.0, |next| (kills - from) as f32 / (next - from).max(1) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gun_that_counts_grows_in_rank() {
        let gun = r#"{ "uid": "a", "def": "gun.dragon", "mint": 7, "quality": ["strange", "festive"], "attrs": { "kills": 40, "seed": 12 } }"#;
        let gun: Instance = serde_json::from_str(gun).unwrap();
        let plate = Plate::of(Some(&gun), "");
        assert_eq!(plate.facts, "Pattern 12  #7");
        let (ranks, name) = (ig_render::moments::tables().ranks(), plate.name.clone());
        let higher = plate.title(Some(ranks[2]));
        assert!(higher.ends_with(&name) && higher.starts_with(all().rank(ranks[2])), "{higher}");
        assert_ne!(higher, plate.title(Some(40)));
        assert_eq!((along(ranks[1], ranks), along(*ranks.last().unwrap() + 5, ranks)), (0.0, 1.0));
        assert!(!Plate::of(None, "gun.dragon").name.is_empty() && Plate::of(None, "").name == "Railgun");
    }
}
