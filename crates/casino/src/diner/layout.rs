//! Where everything is on the Diner's counter, in a 1440x810 window.

use aim_ui::prelude::*;

/// The counter's far edge.
pub const COUNTER: f32 = 392.0;
/// The cook, cut off by the counter.
pub const DEALER: Vec2 = vec2(720.0, 392.0);
/// The middle of the cook's cards, and of yours.
pub const THEIRS: Vec2 = vec2(700.0, 428.0);
pub const YOURS: Vec2 = vec2(700.0, 574.0);
/// The napkin box the cards come out of.
pub const SHOE: Vec2 = vec2(1090.0, 470.0);
/// The bet.
pub const CAPS: Vec2 = vec2(408.0, 588.0);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbers_are_those_it_was_baked_from() {
        let l = &crate::book::tables().layout["diner"];
        let num = |v: &serde_json::Value| v.as_f64().unwrap() as f32;
        for (name, is) in [("DEALER", DEALER), ("THEIRS", THEIRS), ("YOURS", YOURS), ("SHOE", SHOE), ("CAPS", CAPS)] {
            assert_eq!(vec2(num(&l[name]["x"]), num(&l[name]["y"])), is, "{name}");
        }
        assert_eq!(num(&l["COUNTER"]["back"]), COUNTER);
    }
}
