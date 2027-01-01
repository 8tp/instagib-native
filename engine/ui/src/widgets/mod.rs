//! The widgets. Each one is a builder that ends in `show(ui)`, or a plain function when it
//! has nothing to configure. See docs/UI.md for the list.

mod basic;
mod button;
mod chart;
mod choice;
mod colorpick;
mod desk;
mod field;
mod float;
mod keybind;
mod list;
mod menu;
mod setting;
mod slider;
mod text;

pub use basic::{
    IconBox, Picture, avatar, icon, key_hint, keycap, loading_rows, note, picture, place, plate,
    progress, progress_gain, rank_bar, seam, spring, stat, texture, ticks, tier_badge, you_tag,
};
pub use button::{Button, button, icon_button};
pub use chart::{Range, Series, bar_chart, heatmap, line_chart};
pub use choice::{Tabs, check_box, nav_tabs, segmented, stepper, tabs, toggle, toggle_if};
pub use colorpick::color_picker;
pub use desk::{
    Chooser, DeskResponse, DeskRow, Dial, Mark, READY, SMALL_H, chooser, desk_row, dial, fader, held,
    info, nine_points, small_toggle, swatch,
};
pub use field::{Field, FieldResponse, field};
pub use float::{Edge, dialog, hint, hint_beside, last_toast, popover, popover_along, toast, toasts};
pub use keybind::{Bind, Heard, key_cap, key_field, listen, settle};
pub use list::{Column, List, ListResponse, column, list, table};
pub use menu::{all_options, dropdown, picker};
pub use setting::{Outline, Setting, outline, outline_in, setting};
pub use slider::{Slider, dragged, slider};
pub use text::{Number, Roll, Spans, Text, gradient_line, line, number, roll, spans, text};
