//! What the machines say in words: the server's no.

use ig_items::count;
use serde::Deserialize;

use crate::till::left_today;
use crate::wire::{No, Why};

/// May we trade, and with that sit at a machine? `joined.hub.gate`.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Gate {
    pub ok: bool,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub need: Option<u64>,
}

/// None for what puts itself right: sent twice, a round that is still open.
pub fn no_word(no: &No, gate: Option<&Gate>) -> Option<String> {
    Some(match no.why {
        Why::Closed => "Closed for now".into(),
        Why::Gate => gate.filter(|g| !g.ok).map_or_else(|| "Not yet".into(), gate_word),
        Why::Coins => "Not enough coins".into(),
        Why::Limit => left_today(no.left.unwrap_or(0)),
        Why::Error => "That didn’t work. Nothing was taken".into(),
        _ => return None,
    })
}

fn gate_word(gate: &Gate) -> String {
    let n = |otherwise: u64| count(gate.need.unwrap_or(otherwise));
    match gate.reason.as_deref() {
        Some("guest") => "Sign in first".into(),
        Some("level") => format!("From level {}", n(5)),
        Some("matches") => format!("After {} matches", n(10)),
        Some("age") => "One day after you signed up".into(),
        _ => "That didn’t work".into(),
    }
}
