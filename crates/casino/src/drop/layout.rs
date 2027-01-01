//! Where everything is in Drop, in a 1440x810 window: strings of lights hang from a mast, a robot's
//! head falls through them, pickups wait below.

pub const MID: f32 = 720.0;
/// The first string and the last one.
pub const TOP: f32 = 178.0;
pub const LAST: f32 = 556.0;
/// Where the pickups stand, and their wheels.
pub const FLOOR: f32 = 652.0;
pub const PARK: f32 = 682.0;
/// The robot stands here.
pub const PLANK: f32 = 134.0;
/// From the first pocket to the last.
pub const WIDE: f32 = 806.0;

pub fn gap_x(rows: usize) -> f32 {
    WIDE / (rows + 1) as f32
}

/// String `r` has `r + 3` lamps.
pub fn pin_x(rows: usize, r: usize, k: usize) -> f32 {
    MID + (k as f32 - (r + 2) as f32 / 2.0) * gap_x(rows)
}

pub fn pin_y(rows: usize, r: usize) -> f32 {
    TOP + r as f32 * (LAST - TOP) / (rows - 1) as f32
}

pub fn pocket_x(rows: usize, k: usize) -> f32 {
    MID + (k as f32 - rows as f32 / 2.0) * gap_x(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbers_are_those_it_was_baked_from() {
        let l = &crate::book::tables().layout["drop"];
        let want = [
            ("MID", MID),
            ("TOP", TOP),
            ("LAST", LAST),
            ("FLOOR", FLOOR),
            ("PARK", PARK),
            ("PLANK", PLANK),
            ("WIDE", WIDE),
        ];
        for (name, is) in want {
            assert_eq!(l[name].as_f64().unwrap() as f32, is, "{name}");
        }
        assert_eq!((pin_y(12, 0), pin_y(12, 11)), (TOP, LAST));
    }
}
