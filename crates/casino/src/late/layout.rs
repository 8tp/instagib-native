//! Where everything is on The Late Show, in a 1440x810 window. The pictures are baked from the same
//! numbers.

use aim_ui::prelude::*;

pub const REELS: usize = 5;
/// The screen's inside.
pub const GLASS: Rect = rect(252.0, 202.0, 936.0, 366.0);
/// Between two strips of film.
pub const GAP: f32 = 6.0;
pub const CELL: Vec2 = vec2((GLASS.w - GAP * 4.0) / 5.0, GLASS.h / 3.0);
/// A picture on the film, without the holes at both sides.
pub const PIC: Vec2 = vec2(CELL.x - 34.0, CELL.y - 7.0);
/// The letter board.
pub const BOARD: Rect = rect(392.0, 102.0, 656.0, 44.0);
/// The ground under the cars.
pub const CARS_Y: f32 = 703.0;

pub fn cell_x(reel: usize) -> f32 {
    GLASS.x + reel as f32 * (CELL.x + GAP)
}

pub fn car_x(i: usize) -> f32 {
    cell_x(i) + CELL.x / 2.0
}

/// The middle of a place on the screen.
pub fn mid((reel, row): (usize, usize)) -> Vec2 {
    vec2(cell_x(reel) + CELL.x / 2.0, GLASS.y + (row as f32 + 0.5) * CELL.y)
}

pub const BULBS: usize = 35;

/// Around the sign, in the order in which the light runs.
pub fn bulbs() -> impl Iterator<Item = Vec2> {
    let corners = [vec2(280.0, 105.0), vec2(330.0, 19.0), vec2(1110.0, 19.0), vec2(1160.0, 105.0)];
    let leg = move |i: usize, n: usize| {
        let (a, b) = (corners[i], corners[i + 1]);
        (0..n).map(move |k| a + (b - a) * (k as f32 / n as f32))
    };
    leg(0, 4).chain(leg(1, 26)).chain(leg(2, 4)).chain([corners[3]])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbers_are_those_it_was_baked_from() {
        let l = &crate::book::tables().layout["late"];
        fn num(v: &serde_json::Value) -> f32 {
            v.as_f64().unwrap() as f32
        }
        let read = |r: &serde_json::Value| rect(num(&r["x"]), num(&r["y"]), num(&r["w"]), num(&r["h"]));
        assert_eq!([read(&l["GLASS"]), read(&l["BOARD"])], [GLASS, BOARD]);
        assert!((num(&l["CELL"]["w"]) - CELL.x).abs() < 1e-3 && num(&l["CELL"]["h"]) == CELL.y);
        assert!((CELL.x - 2.0 * num(&l["EDGE"]) - PIC.x).abs() < 1e-3);
        for (i, car) in l["CARS"].as_array().unwrap().iter().enumerate() {
            assert!((num(&car["x"]) - car_x(i)).abs() < 1e-3 && num(&car["y"]) == CARS_Y);
        }
        let want = l["bulbs"].as_array().unwrap();
        assert_eq!((bulbs().count(), want.len()), (BULBS, BULBS));
        for (b, want) in bulbs().zip(want) {
            assert!((b - vec2(num(&want[0]), num(&want[1]))).length() < 0.01);
        }
    }
}
