//! The question before all spares are turned into coins.

use aim_ui::prelude::*;
use ig_shell::Cx;
use ig_shell::kit::{self, Tone, slab};

use crate::bits::{Coins, question};
use crate::counter::Counter;
use crate::known::known;
use crate::locker::Locker;
use crate::till::Order;

impl Locker {
    pub(super) fn ask(&mut self, ui: &mut Ui, cx: &mut Cx, counter: &mut Counter) {
        let Some(spares) = &self.spares else {
            self.asking = false;
            return;
        };
        let (mut yes, mut no) = (false, false);
        let n = spares.uids.len();
        let open = question(ui, "spares", 620.0, |ui| {
            row()
                .height(114.0)
                .margin_bottom(8.0)
                .show(ui, |ui| Coins::bare(spares.coins, kit::big(98.0)).gain().show(ui));
            row().wrap().gaps(26.0, 8.0).show(ui, |ui| {
                for (i, (tier, n)) in spares.tiers.iter().enumerate() {
                    let lip = known().lip(*tier).unwrap_or(kit::CREAM);
                    col().key(i).gap(5.0).show(ui, |ui| {
                        kit::on_picture(&format!("{n} {}", known().word(*tier)), kit::LABEL).show(ui);
                        block().width(Len::Pct(100.0)).height(5.0).fill(lip).leaf(ui);
                    });
                }
            });
            row().gap(14.0).wrap().show(ui, |ui| {
                let words = format!("Turn in {n} {}", if n == 1 { "spare" } else { "spares" });
                yes = slab(&words).tone(Tone::Yellow).busy(counter.till.busy()).show(ui).clicked;
                let cancel = slab("Cancel").key("cancel").show(ui);
                if ui.focused().is_none() {
                    ui.focus_quietly(cancel.id);
                }
                no = cancel.clicked;
            });
        });
        if yes {
            counter.till.send(cx.desk, Order::Salvage(spares.uids.clone()));
        }
        self.asking = open && !yes && !no;
    }
}
