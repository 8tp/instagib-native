//! What every page stands on: the kit, the pictures, and how a page speaks with the rest of the
//! game. A crate with pages implements [`Pages`] and depends on this, never on the program.

pub mod card;
pub mod files;
pub mod kit;
pub mod marks;
pub mod names;
pub mod page;
pub mod pictures;
pub mod podium;
pub mod portrait;
pub mod staged;
pub mod when;

pub use page::{Ask, Cx, Doll, Keep, Lobby, Mode, Page, Pages, Room, Shown, mode_name, mode_sym};
pub use staged::film_lasts;
