//! Which way somebody falls apart: what whoever got them has on for it.

use std::sync::OnceLock;

use ig_render::moments::{Motion, tables};

/// `KillEffectStyle` in the web's `cosmetics.ts`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Finisher {
    /// Everybody has it.
    #[default]
    Pulse,
    Nova,
    Starburst,
    Voxel,
    Ember,
    Gibstorm,
    Singularity,
    Shatter,
    Confetti,
    Derez,
    Vaporize,
    Overload,
    Prism,
    Strike,
}

const ALL: [(Finisher, &str); 14] = [
    (Finisher::Pulse, "pulse"),
    (Finisher::Nova, "nova"),
    (Finisher::Starburst, "starburst"),
    (Finisher::Voxel, "voxel"),
    (Finisher::Ember, "ember"),
    (Finisher::Gibstorm, "gibstorm"),
    (Finisher::Singularity, "singularity"),
    (Finisher::Shatter, "shatter"),
    (Finisher::Confetti, "confetti"),
    (Finisher::Derez, "derez"),
    (Finisher::Vaporize, "vaporize"),
    (Finisher::Overload, "overload"),
    (Finisher::Prism, "prism"),
    (Finisher::Strike, "strike"),
];

impl Finisher {
    /// By the id of the item. Something newer than this program is the plain one.
    pub fn of(id: &str) -> Finisher {
        ALL.iter().find(|a| a.1 == id).map_or(Finisher::Pulse, |a| a.0)
    }

    pub fn id(self) -> &'static str {
        ALL[self as usize].1
    }

    /// The bots of a match without a server each have one, and keep it.
    pub fn of_bot(number: usize) -> Finisher {
        ALL[super::spawns::hash(number) as usize % ALL.len()].0
    }

    /// Torn by the rail, along the shot. The others fall apart in a way of their own.
    pub(super) fn torn(self) -> bool {
        matches!(self, Finisher::Pulse | Finisher::Gibstorm)
    }

    /// How its parts move.
    pub(super) fn motion(self) -> Motion {
        static EACH: OnceLock<[Motion; ALL.len()]> = OnceLock::new();
        EACH.get_or_init(|| ALL.map(|a| tables().motion(a.1)))[self as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_finisher_there_is_to_own_has_a_way() {
        for (i, (f, id)) in ALL.into_iter().enumerate() {
            assert!(f as usize == i && Finisher::of(id) == f && tables().has(id), "{id}");
        }
        let owned = ig_items::all().in_slot(ig_items::Slot::Finisher);
        assert_eq!(owned.filter(|i| Finisher::of(&i.id).id() == i.id).count(), ALL.len());
    }

    #[test]
    fn the_bots_draw_the_lots_of_the_web_game() {
        let lots = [0, 9, 10, 305].map(super::super::spawns::hash);
        assert_eq!(lots, [3407985371, 3256986800, 2870409192, 257346269]);
    }
}
