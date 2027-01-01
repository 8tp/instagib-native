//! Where everything is on the Jukebox, in a 1440x810 window.

use std::f32::consts::PI;

use aim_ui::prelude::*;

/// The outer edge: half a circle on two legs. Its middle is where the arch begins.
pub const ARCH: Vec2 = vec2(720.0, 304.0);
pub const REACH: Vec2 = vec2(512.0, 292.0);
pub const FOOT: f32 = 690.0;
/// The title strips.
pub const HANDS: Rect = Rect { x: 414.0, y: 158.0, w: 612.0, h: 126.0 };
/// The middle of the cards, and of the keys under them.
pub const CARD: f32 = 408.0;
pub const KEY: f32 = 536.0;
pub const KEY_HIGH: f32 = 44.0;
/// The glass tubes, from the outside in: how far inside the outer edge.
pub const TUBES: [f32; 2] = [24.0, 54.0];

pub fn card_x(i: usize) -> f32 {
    720.0 + (i as f32 - 2.0) * (crate::cards::SIZE.x + 14.0)
}

/// On a tube: `k` runs from 0 at the left foot over the top to 1 at the right one.
pub fn tube_point(inset: f32, k: f32) -> Vec2 {
    let (rx, ry) = (REACH.x - inset, REACH.y - inset);
    let leg = FOOT - 40.0 - ARCH.y;
    let bow = PI * ((rx * rx + ry * ry) / 2.0).sqrt();
    let at = k * (leg * 2.0 + bow);
    if at < leg {
        return vec2(ARCH.x - rx, ARCH.y + leg - at);
    }
    if at > leg + bow {
        return vec2(ARCH.x + rx, ARCH.y + (at - leg - bow));
    }
    let a = PI * (1.0 - (at - leg) / bow);
    vec2(ARCH.x + a.cos() * rx, ARCH.y - a.sin() * ry)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbers_are_those_it_was_baked_from() {
        let l = &crate::book::tables().layout["jukebox"];
        let num = |v: &serde_json::Value| v.as_f64().unwrap() as f32;
        let arch = &l["ARCH"];
        assert_eq!(
            [&arch["x"], &arch["y"], &arch["rx"], &arch["ry"], &arch["foot"]].map(num),
            [ARCH.x, ARCH.y, REACH.x, REACH.y, FOOT]
        );
        let hands = &l["HANDS"];
        assert_eq!([&hands["x"], &hands["y"], &hands["w"], &hands["h"]].map(num), [HANDS.x, HANDS.y, HANDS.w, HANDS.h]);
        assert_eq!((num(&l["CARD"]["y"]), num(&l["KEY"]["y"]), num(&l["KEY"]["h"])), (CARD, KEY, KEY_HIGH));
        assert_eq!(card_x(1) - card_x(0), num(&l["CARD"]["w"]) + num(&l["CARD"]["gap"]));
        assert_eq!([num(&l["TUBES"][0]), num(&l["TUBES"][1])], TUBES);
    }
}
