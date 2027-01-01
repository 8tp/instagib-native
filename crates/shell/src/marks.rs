//! What the server says of somebody, beside their name: `src/ui/badges.tsx`.

use aim_ui::prelude::*;

/// They belong to the staff, they are who they say, and they aim with a controller.
pub type Marks = [bool; 3];

const STAFF: Icon = Icon::new(
    "mark-staff",
    r##"<svg viewBox="0 0 24 24"><path d="M2.6 8.4l4 3.3L12 4.6l5.4 7.1 4-3.3-1.7 10H4.3z" fill="#ffcf3f" stroke="#7a5a10" stroke-width="1.1"/><circle cx="2.6" cy="8.4" r="1.4" fill="#ffe79a"/><circle cx="21.4" cy="8.4" r="1.4" fill="#ffe79a"/><circle cx="12" cy="4.6" r="1.5" fill="#ffe79a"/></svg>"##,
);
const VERIFIED: Icon = Icon::new(
    "mark-verified",
    r##"<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="11" fill="#3b9eff"/><path d="M6.5 12.5l3.4 3.4L17.6 8.4" fill="none" stroke="#fff" stroke-width="2.5" stroke-linecap="round"/></svg>"##,
);
const PAD: Icon = Icon::new(
    "mark-pad",
    r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M7 4.500h12c3 0 4.600 1.600 5.100 4.600l1.500 9.600c.6 3.700-3.700 5.300-5.800 2.500L17 17.500H9l-2.800 3.700C4.100 24-.2 22.400.4 18.700L1.900 9.100C2.400 6.100 4 4.500 7 4.500zM7 7.300v2.200H4.800v2.700H7v2.200h2.700v-2.200h2.200V9.500H9.700V7.300zM18.300 8.200a2.700 2.700 0 1 0 0 5.400a2.700 2.700 0 1 0 0-5.400z"/></svg>"##,
);

/// `size`: of the name. `ink`: its colour, which the controller has too.
pub fn beside(ui: &mut Ui, marks: Marks, size: f32, ink: Color) {
    let size = (0.7 * size).max(14.0);
    // It is lower than it is wide.
    let all = [(STAFF, size), (VERIFIED, size), (PAD, 1.15 * size)];
    for ((mark, size), _) in all.into_iter().zip(marks).filter(|m| m.1) {
        icon(mark, size).key(mark.name).color(ink).show(ui);
    }
}
