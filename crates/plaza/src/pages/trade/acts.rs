//! What one does beside putting things in: Ready, a word, leave. `screens/plaza/Acts.tsx`.

use aim_ui::prelude::*;
use ig_shell::Cx;
use ig_shell::kit::{self, Tone, What, slab, symbols};

use super::{Offer, Window, some};
use crate::pages::bits::cap_on;
use crate::pages::hold::{Feel, PLUM_LIT, Plate, plate};
use crate::tables::tables;
use crate::talk::Talk;

impl Window {
    pub(super) fn acts(&mut self, ui: &mut Ui, cx: &mut Cx, talk: &mut Talk, o: &Offer) {
        let ready = o.trade.you.ready;
        let some = some(talk, o.trade);
        // While what we said is on its way, the number stands still.
        let waits = (o.wait > 0.0 || talk.mine.is_some()) && some;
        let all = col().inset(Len::Auto, Len::Auto, 0.0, 25.0).width(228.0).gap(20.0);
        all.show(ui, |ui| {
            if waits {
                waiting(ui, o.wait, tables().trade.wait_ms);
            } else {
                let tone = if ready { Tone::Paper } else { Tone::Yellow };
                let one = slab("").id(Id::global("ready")).tone(tone).style(kit::MID).center().off(!some);
                let r = one.min_height(64.0).holding(ui, |ui, cloth| {
                    row().gap(12.0).align(Align::Center).show(ui, |ui| {
                        if ready {
                            kit::sym(ui, symbols::CHECK, 34.0, cloth);
                        }
                        line("Ready", kit::MID).color(cloth.ink).show(ui);
                        cap_on(ui, Some(What::Enter), "R", 30.0, 18.7, cloth);
                    });
                });
                if r.clicked {
                    cx.sound(if ready { "uiBack" } else { "uiConfirm" });
                    talk.ready(!ready);
                }
            }
            row().gap(12.0).show(ui, |ui| {
                block().width(94.0).rigid().show(ui, |ui| self.say(ui, cx, talk));
                let leave = slab("Leave").sym(symbols::LEAVE).center().expand(1.0).min_height(46.0);
                let r = leave.show(ui);
                kit::place::back(r.id);
                if r.clicked {
                    cx.sound("uiBack");
                    talk.close();
                }
            });
        });
    }

    fn say(&mut self, ui: &mut Ui, cx: &mut Cx, talk: &mut Talk) {
        if slab("").sym(symbols::CHAT).center().width(pct(100.0)).min_height(46.0).show(ui).clicked {
            cx.sound("uiClick");
            self.saying = !self.saying;
        }
        if !self.saying {
            return;
        }
        let mut said = None;
        let wide = 320.0;
        let list = col().inset(Len::Auto, Len::Auto, Len::Auto, 64.0).width(wide).gap(13.0).align(Align::Center);
        // Over the middle of its slab.
        let list = list.margin_left(47.0 - wide / 2.0);
        list.show(ui, |ui| {
            for (i, phrase) in tables().phrases.iter().enumerate() {
                let one = slab("").key(i).small().tone(Tone::Paper);
                let r = one.holding(ui, |ui, cloth| {
                    cap_on(ui, None, &(i + 1).to_string(), 27.0, 18.0, cloth);
                    line(&phrase.text, kit::LABEL).color(cloth.ink).show(ui);
                });
                if r.clicked {
                    said = Some(&phrase.id);
                }
            }
        });
        if let Some(id) = said {
            self.saying = false;
            cx.sound(if talk.say(id) { "uiClick" } else { "uiError" });
        }
    }
}

/// Something changed: nobody can be ready yet. `left` milliseconds of `of`.
pub fn waiting(ui: &mut Ui, left: f64, of: f64) {
    ui.keep_animating();
    let share = (left / of.max(1.0)).clamp(0.0, 1.0) as f32;
    block().height(64.0).width(pct(100.0)).show(ui, |ui| {
        let feel = Feel { lip: 7.0, fill: (share, PLUM_LIT), ..Feel::default() };
        ui.canvas(block().cover(), |p, size| plate(p, size, Plate::OFF, feel));
        row().cover().center().show(ui, |ui| {
            let seconds = (left / 1000.0).ceil().max(0.0) as u32;
            number(seconds, kit::big(44.0).line_height(1.0)).color(kit::CREAM).show(ui);
        });
    });
}
