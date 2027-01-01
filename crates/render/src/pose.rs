//! How robots move was read from a file once. It is part of the program now (`robot/`).

use ig_pack::{Character, Pack};

/// Nothing is left in here. It goes when nobody hands it on any more.
pub struct Clips;

impl Clips {
    pub fn new(_: &Pack<Character>) -> Clips {
        Clips
    }
}
