//! The last page: both halves on paper, in pictures and plain words. Nothing on it can be changed;
//! Confirm has to be held, and it counts for this very offer. `screens/plaza/Sure.tsx`.

use aim_ui::prelude::*;
use ig_shell::Cx;
use ig_shell::kit::{self, slab, symbols};

use super::counter::FEW;
use super::{Warned, Who, warns};
use crate::pages::bits::{big, coins, heap, struck};
use crate::pages::goods::{Good, lesser, worst};
use crate::pages::hold::Hold;
use crate::pages::known::{INK, PAPER_LIP, RED, SHADE};
use crate::pages::stand::{Form, Stand, title};
use crate::tables::tables;
use crate::talk::Talk;
use crate::wire::{Half, Trade};
use crate::words::number as written;

pub fn view(ui: &mut Ui, cx: &mut Cx, talk: &mut Talk, trade: &Trade, (us, them): (Who, Who), ends: bool) {
    let bad = worst(&trade.warn);
    let halves =
        grid(&[Track::Fr(1.0), Track::Px(76.0), Track::Fr(1.0)]).width(pct(100.0)).margin_top(10.0).height(174.0);
    halves.show(ui, |ui| {
        sheet(ui, "You give", us, &trade.you, None, false, us.name, trade);
        row().center().show(ui, |ui| {
            kit::sym_on_picture(ui, symbols::TRADES, 38.0);
        });
        sheet(ui, "You get", them, &trade.they, trade.they.coins_top, !bad.is_empty(), us.name, trade);
    });
    if !bad.is_empty() {
        warns(ui, &bad, trade, us.name, Warned::Middle);
    }
    row().inset(0.0, Len::Auto, 0.0, 35.0).gap(12.0).align(Align::Stretch).show(ui, |ui| {
        let back = slab("Back").sym(symbols::UNDO).width(140.0);
        if back.show(ui).clicked {
            cx.sound("uiBack");
            talk.ready(false);
        }
        // It was up for a moment before it counts.
        let left = 1000.0 * talk.until(trade.confirm_from);
        let hold = Hold {
            // (Another offer is another button.)
            id: Id::global(("confirm", trade.id, trade.no)),
            ms: tables().trade.hold_ms,
            red: !bad.is_empty(),
            done: trade.you.confirmed,
            wait: (left, tables().trade.look_ms),
        };
        let did = hold.show(ui, ends, |ui, ink| match () {
            () if trade.you.confirmed => {
                icon(symbols::CHECK.0[2], 27.0).color(ink).show(ui);
                line(&format!("Waiting for {}", trade.with.name), kit::LABEL).color(ink).show(ui);
            }
            () if !bad.is_empty() => _ = line("Hold to trade anyway", kit::GROUP).color(ink).show(ui),
            () => _ = line("Hold to trade", kit::GROUP).color(ink).show(ui),
        });
        if did.began {
            cx.sound("uiClick");
        }
        if did.done {
            cx.sound("uiConfirm");
            talk.confirm(trade.no);
        }
    });
}

#[expect(clippy::too_many_arguments, reason = "one half of an offer, and how it stands")]
fn sheet(
    ui: &mut Ui,
    words: &'static str,
    of: Who,
    half: &Half,
    was: Option<i64>,
    bad: bool,
    you: &str,
    trade: &Trade,
) {
    let many = half.items.len() > FEW;
    let theirs = words == "You get";
    let better = if theirs { lesser(trade) } else { Default::default() };
    let el = row().key(words).min_width(0.0).pads(18.0, 12.0, 18.0, 10.0);
    el.gap(if many { 6.0 } else { 12.0 }).align(Align::End).show(ui, |ui| {
        ui.canvas(block().cover(), |p, size| {
            let r = size.to_rect();
            let under = Shadow { offset: vec2(0.0, 16.0), blur: 26.0, spread: 0.0, color: SHADE.alpha(0.34) };
            p.shadow(r, kit::ROUND, under);
            p.shape(r.translate(vec2(0.0, 7.0)), kit::ROUND, if bad { RED } else { PAPER_LIP }, None);
            if bad {
                p.shape(r.inset(-4.0), Corners::round(9.0), RED, None);
            }
            p.shape(r, kit::ROUND, kit::CREAM, None);
        });
        col().width(146.0).rigid().height(152.0).show(ui, |ui| {
            title(ui, (of.name, of.looks), words, 32.0, INK, half.confirmed);
            spring(ui);
            if half.coins > 0 {
                ui.canvas(block().height(48.0), |p, size| heap(p, vec2(60.0, size.y), half.coins, 1.0));
                row().margin_top(9.0).margin_bottom(14.0).show(ui, |ui| {
                    coins(ui, half.coins, kit::MID, INK, false);
                });
            }
            if let Some(was) = was {
                let el = row().align(Align::Center).margin_top(-6.0).margin_bottom(10.0);
                el.show(ui, |ui| {
                    row().pads(7.0, 3.0, 7.0, 3.0).round(4.0).fill(RED).show(ui, |ui| {
                        struck(ui, &written(was), kit::LABEL, Color::WHITE);
                    });
                });
            }
        });
        let form = if many { Form { text: 14.0, tight: true, ..Form::SHEET } } else { Form::SHEET };
        for i in &half.items {
            let good = Good::of(i);
            let one = Stand::new(Id::global((words, "last", &i.uid)), &good, form, you);
            Stand { was: better.get(&i.uid), paper: true, ..one }.show(ui);
        }
        if half.items.is_empty() && half.coins == 0 {
            row().margin_bottom(50.0).show(ui, |ui| big(ui, "Nothing", 56.0, RED));
        }
    });
}
