//! Where everything is on the lawn, in a 1440x810 window: five by five pieces of turf in a wooden
//! frame.

use aim_ui::prelude::*;

pub const N: usize = 5;
pub const TILE: Vec2 = vec2(98.0, 82.0);
/// Left top of the first piece.
pub const BED: Vec2 = vec2(262.0, 216.0);
pub const SIGN: Vec2 = vec2(1004.0, 330.0);
/// Your robot behind the fence.
pub const PEEK: Vec2 = vec2(1000.0, 124.0);

pub fn place(i: usize) -> Rect {
    rect(BED.x + (i % N) as f32 * TILE.x, BED.y + (i / N) as f32 * TILE.y, TILE.x, TILE.y)
}

pub fn middle(i: usize) -> Vec2 {
    place(i).center()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbers_are_those_it_was_baked_from() {
        let t = crate::book::tables();
        let l = &t.layout["lawn"];
        let pair = |name: &str, x: &str, y: &str| {
            let num = |k: &str| l[name][k].as_f64().unwrap() as f32;
            vec2(num(x), num(y))
        };
        assert_eq!((pair("TILE", "w", "h"), pair("BED", "x", "y")), (TILE, BED));
        assert_eq!((pair("SIGN", "x", "y"), pair("PEEK", "x", "y")), (SIGN, PEEK));
        assert_eq!((l["N"].as_u64(), t.tiles), (Some(N as u64), N * N));
    }
}
