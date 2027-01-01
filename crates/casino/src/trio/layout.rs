//! Popcorn and Overcharge in a 1440x810 window: three reels at the same place, each machine with a
//! front of its own around them. The pictures are baked from the same numbers.

use aim_ui::prelude::*;

pub const REELS: usize = 3;
pub const GAP: f32 = 8.0;
pub const GLASS: Rect = rect(423.0, 198.0, 594.0, 366.0);
pub const CELL: Vec2 = vec2((GLASS.w - GAP * 2.0) / 3.0, GLASS.h / 3.0);
/// The letter board.
pub const BOARD: Rect = rect(440.0, 114.0, 560.0, 44.0);
pub const SIGN: Rect = rect(460.0, 21.0, 520.0, 76.0);
/// Where the tubs or the lamps stand, one under each reel.
pub const SHELF: f32 = 668.0;

/// Popcorn: a glass case on both sides, the corn in it as high as `HEAP`.
pub const CASES: [Rect; 2] = [rect(246.0, 204.0, 138.0, 352.0), rect(1056.0, 204.0, 138.0, 352.0)];
pub const HEAP: f32 = 432.0;
/// Overcharge: two insulators with a ball on top, a glass tube by its middle, a dial.
pub const BALLS: [Vec2; 2] = [vec2(326.0, 34.0), vec2(1114.0, 34.0)];
pub const TUBE: Rect = rect(315.0, 380.0, 74.0, 262.0);
pub const DIAL: (Vec2, f32) = (vec2(1130.0, 310.0), 73.0);

pub fn cell_x(reel: usize) -> f32 {
    GLASS.x + reel as f32 * (CELL.x + GAP)
}

/// The middle of a place on the reels.
pub fn mid((reel, row): (usize, usize)) -> Vec2 {
    vec2(cell_x(reel) + CELL.x / 2.0, GLASS.y + (row as f32 + 0.5) * CELL.y)
}

/// Where a point `z` in front of the machine is seen: the oven's camera stands 2400 away.
pub const fn seen(x: f32, y: f32, z: f32) -> Vec2 {
    let k = 2400.0 / (2400.0 - z);
    vec2(720.0 + (x - 720.0) * k, 405.0 + (y - 405.0) * k)
}

/// Bulbs around the sign, in the order in which the light runs.
pub fn bulbs() -> impl Iterator<Item = Vec2> {
    let Rect { x, y, w, h } = SIGN;
    let up = (0..4).map(move |i| vec2(x + 9.0, y + h - 9.0 - i as f32 * (h - 18.0) / 4.0));
    let along = (0..=18).map(move |i| vec2(x + 9.0 + i as f32 * (w - 18.0) / 18.0, y + 9.0));
    let down = (1..=4).map(move |i| vec2(x + w - 9.0, y + 9.0 + i as f32 * (h - 18.0) / 4.0));
    up.chain(along).chain(down)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbers_are_those_it_was_baked_from() {
        let l = &crate::book::tables().layout["trio"];
        let read = |r: &serde_json::Value| rect(num(&r["x"]), num(&r["y"]), num(&r["w"]), num(&r["h"]));
        fn num(v: &serde_json::Value) -> f32 {
            v.as_f64().unwrap() as f32
        }
        assert_eq!(
            [read(&l["GLASS"]), read(&l["BOARD"]), read(&l["SIGN"]), read(&l["TUBE"])],
            [GLASS, BOARD, SIGN, TUBE]
        );
        assert_eq!([read(&l["CASES"][0]), read(&l["CASES"][1])], CASES);
        assert!((num(&l["CELL"]["w"]) - CELL.x).abs() < 1e-3 && num(&l["CELL"]["h"]) == CELL.y);
        assert_eq!((num(&l["SHELF"]), num(&l["HEAP"]), num(&l["DIAL"]["r"])), (SHELF, HEAP, DIAL.1));
        let first = &l["bulbs"];
        assert_eq!(bulbs().count(), first.as_array().unwrap().len());
        for (b, want) in bulbs().zip(first.as_array().unwrap()) {
            assert!((b - vec2(num(&want[0]), num(&want[1]))).length() < 0.01);
        }
    }
}
