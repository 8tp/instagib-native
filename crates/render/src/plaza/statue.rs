//! A robot that is a thing: as large and turned as the place it stands on.

use crate::figure::Figure;
use crate::math::{Mat4, from_rows, mul, rows};

impl Figure {
    /// Moves it, as it has just been put in the middle of the world, to somewhere else.
    pub fn carried(&mut self, to: &Mat4) {
        let carry = |rows_of: &mut [f32; 12]| {
            let at = mul(to, &from_rows(rows_of));
            rows_of.copy_from_slice(rows(&at).as_flattened());
        };
        self.bones.as_chunks_mut::<12>().0.iter_mut().for_each(carry);
        if let Some(hands) = &mut self.hands {
            hands.as_chunks_mut::<12>().0.iter_mut().for_each(carry);
        }
        let held = self.held.iter_mut().flatten().map(|(_, at)| at);
        let worn = self.worn.iter_mut().flatten().flat_map(|w| &mut w.places);
        for at in held.chain(worn).chain(self.gun.as_mut()) {
            *at = mul(to, at);
        }
    }
}
