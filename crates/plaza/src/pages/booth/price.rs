//! For how much. Another price is taking it off and putting it up again, so it costs the fee again.
//! `Price` of `screens/plaza/Booth.tsx`, `usePrice` of `screens/live/price.ts`.

use aim_ui::prelude::*;
use ig_items::{all, count};
use ig_shell::Cx;
use ig_shell::kit::{Tone, slab};
use serde::Deserialize;

use super::{Window, sum};
use crate::pages::bits::COIN;
use crate::pages::dialog::number_field;
use crate::pages::goods::Good;
use crate::wire::ForSale;

/// What was paid for things of this kind.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Sales {
    suggested: Option<f64>,
}

/// The price as somebody typed it, and for which thing.
#[derive(Debug, Default)]
pub struct Typed {
    of: String,
    text: Option<String>,
}

/// What is wrong with a price, as the field says it.
fn wrong(n: u32, least: u32, coins: i64) -> Option<String> {
    let rules = all().market();
    match n {
        n if n < least => Some(format!("At least {}", count(least.into()))),
        n if n > rules.max_price => Some(format!("At most {}", count(rules.max_price.into()))),
        n if coins < i64::from(rules.fee(n)) => Some("Not enough coins for the fee".into()),
        _ => None,
    }
}

impl Window {
    pub(super) fn price(&mut self, ui: &mut Ui, cx: &mut Cx, good: &Good, sale: Option<&ForSale>, coins: i64) {
        let least = all().market().floor(good.tier);
        if self.price.of != good.uid {
            self.price = Typed { of: good.uid.clone(), text: None };
        }
        let path = format!("/market/history/{}?for=plaza", good.id);
        let sales = cx.desk.get::<Sales>(&path);
        // The price proposed here changes once with what others paid: until then nothing can be pressed.
        let settled = sales.now.is_some() || sales.trouble.is_some() || sale.is_some() || self.price.text.is_some();
        let usual = sales.now.and_then(|s| s.suggested).map(|v| v.round() as u32);
        let now = sale.map(|x| x.price as u32);
        let first = || now.unwrap_or(least.max(usual.unwrap_or(least * 2))).to_string();
        let mut words = self.price.text.clone().unwrap_or_else(first);
        let n: u32 = words.parse().unwrap_or(0);
        let wrong = wrong(n, least, coins);
        let typed = self.price.text.is_some();
        let same = now == Some(n);
        let shown = wrong.as_deref().filter(|_| typed);
        let id = Id::global("booth-price");
        let f = number_field(ui, id, "Price", &mut words, shown, |ui| _ = icon(COIN, 24.0).show(ui));
        if f.focused && ui.take_key(|k| k.is(NamedKey::Escape)) {
            ui.blur();
        }
        if f.changed {
            self.price.text = Some(words);
        }
        if let Some(usual) = usual.filter(|u| *u != n && shown.is_none()) {
            let words = format!("Usual price {}", count(usual.into()));
            if slab(&words).key("usual").small().center().min_height(38.0).show(ui).clicked {
                cx.sound("uiClick");
                self.price.text = Some(least.max(usual).to_string());
            }
        }
        let rules = all().market();
        col().gap(6.0).show(ui, |ui| {
            if !same {
                sum(ui, "Fee now", rules.fee(n).into(), false);
            }
            sum(ui, "You get", rules.net(n).into(), true);
        });
        let busy = self.busy() || !settled;
        if let (true, Some(x)) = (same, sale) {
            let one = slab("Take back").id(Id::global(("back", x.id))).center().busy(busy).margin_top(6.0);
            if one.min_height(54.0).show(ui).clicked {
                cx.sound("uiBack");
                self.take_back(cx.desk, x);
            }
            return;
        }
        let words = if sale.is_some() { "New price" } else { "Put on sale" };
        let one = slab(words).id(Id::global(("put", &good.uid))).tone(Tone::Yellow).center().busy(busy);
        let pressed = one.off(wrong.is_some()).min_height(54.0).margin_top(6.0).show(ui).clicked;
        // Enter in the field is the same as the slab.
        if (pressed || f.submitted) && wrong.is_none() && !busy {
            cx.sound("uiClick");
            self.put(cx.desk, good, sale, n);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_price_is_refused_before_it_is_sent() {
        let least = all().market().floor(ig_items::Tier::Common);
        assert_eq!(wrong(least - 1, least, 1_000).unwrap(), format!("At least {least}"));
        assert_eq!(wrong(least, least, 0).as_deref(), Some("Not enough coins for the fee"));
        assert_eq!(wrong(least, least, 1_000), None);
    }
}
