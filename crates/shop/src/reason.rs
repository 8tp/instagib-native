//! Why something was refused, in the words of the web game: `reasonText` of `src/economy/api.ts`.

use ig_desk::Trouble;
use ig_items::count;

pub fn reason(t: &Trouble) -> String {
    let need = t.more.get("need").and_then(serde_json::Value::as_u64);
    let n = |otherwise: u64| count(need.unwrap_or(otherwise));
    let words = match t.error.as_str() {
        "insufficient" | "insufficient_fee" => "Not enough coins",
        "daily_used" => "The next free one is tomorrow",
        "empty_pool" => "This case is empty right now",
        "daily_credits" => return format!("Over your {} a day. Things count, too", n(5000)),
        "partner_daily_credits" => return format!("Over their {} a day. Things count, too", n(5000)),
        "partner_inbox_full" => "They have too many offers waiting",
        "not_for_sale" => "Only in cases",
        "no_rolls" => "No free cases left",
        "roll_not_allowed" => "The Vault costs coins",
        "not_active" | "not_owned" | "item_unavailable" | "offer_stale" => "It’s gone",
        "own_listing" | "already_owned" => "It’s yours",
        "not_earned" => "Not earned yet",
        "below_floor" => return format!("At least {} coins", n(0)),
        "above_max" => return format!("At most {} coins", n(0)),
        "too_many_listings" => return format!("At most {} on sale", n(0)),
        "bound" | "item_bound" | "not_salvageable" => "This one stays with you",
        "too_many_items" => return format!("At most {} on each side", n(0)),
        "empty_offer" => "Nothing in it",
        "profanity" => "Pick another message",
        "no_player" | "not_found" => "Nobody has that name",
        "same_network" => "You two share a network",
        "seller_daily_cap" => "Not today: they sold too much",
        "self_trade" => "That’s you",
        "too_many_pending" => "Too many offers waiting",
        "level" | "gate_level" => return format!("From level {}", n(5)),
        "matches" | "gate_matches" => return format!("After {} matches", n(10)),
        "age" | "gate_age" => "One day after you signed up",
        "gate_guest" => "Sign in to trade",
        "guest" => "Sign in first",
        "rate_limited" => "Slow down",
        code if code.starts_with("partner_") => "They can’t trade yet",
        _ => match t.status {
            0 => "No connection",
            429 => "Slow down",
            401 => "Sign in first",
            _ => "That didn’t work",
        },
    };
    words.into()
}

/// Nobody can say whether it happened: the answer was lost, or is none that can be read.
pub fn unsure(t: &Trouble) -> bool {
    t.status < 400 || t.status >= 500
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_says_what_is_missing() {
        let no = |status, error: &str, more| Trouble { status, error: error.into(), more };
        let need = serde_json::json!({ "ok": false, "error": "above_max", "need": 1_000_000 });
        assert_eq!(reason(&no(409, "above_max", need)), "At most 1,000,000 coins");
        assert_eq!(reason(&no(403, "partner_level", Default::default())), "They can’t trade yet");
        assert_eq!(reason(&no(0, "connection refused", Default::default())), "No connection");
        assert_eq!(reason(&no(429, "unknown", Default::default())), "Slow down");
        assert!(unsure(&no(0, "timeout", Default::default())) && unsure(&no(502, "unknown", Default::default())));
        assert!(!unsure(&no(409, "insufficient", Default::default())));
    }
}
