//! Parting Shots (`src/game/parting.ts`): what a kill puts on the screen of whoever it hit, over the
//! first second of the killcam. Whoever got us wears one like anything else. How they look is in
//! `ig_render::moments`, drawn over the picture and under everything that is written on it.

/// By the numbers the exporter gave them: `PARTING_KINDS`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Parting {
    /// Everybody has it: a red edge.
    #[default]
    Red,
    Shattered,
    Splat,
    Frostbite,
    Signal,
    Denied,
    Bite,
    Ducks,
    Swallowed,
    Curtains,
}

const ALL: [(Parting, &str); 10] = [
    (Parting::Red, "red"),
    (Parting::Shattered, "shattered"),
    (Parting::Splat, "splat"),
    (Parting::Frostbite, "frostbite"),
    (Parting::Signal, "signal"),
    (Parting::Denied, "denied"),
    (Parting::Bite, "bite"),
    (Parting::Ducks, "ducks"),
    (Parting::Swallowed, "swallowed"),
    (Parting::Curtains, "curtains"),
];

impl Parting {
    /// By the id of the item, with or without its "parting.". None, or one this version does not know:
    /// the red edge.
    pub fn of(id: &str) -> Parting {
        let id = id.strip_prefix("parting.").unwrap_or(id);
        ALL.iter().find(|a| a.1 == id).map_or(Parting::Red, |a| a.0)
    }

    pub fn id(self) -> &'static str {
        ALL[self as usize].1
    }

    /// How the hit goes through the camera, -1 to 1, so long after the shot: the stamp, the bites, the
    /// paint.
    pub fn blow(self, sec: f32) -> f32 {
        let blows: &[[f32; 2]] = match self {
            Parting::Denied => &[[0.09, 1.0]],
            Parting::Bite => &[[0.03, 0.45], [0.16, 0.5], [0.29, 0.6]],
            Parting::Splat => &[[0.04, 0.4]],
            _ => &[],
        };
        let one = |[at, much]: &[f32; 2]| much * ((at - sec) * 18.0).exp() * ((sec - at) * 80.0).cos();
        blows.iter().filter(|b| sec >= b[0]).map(one).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_parting_shot_there_is_to_own_has_a_look() {
        for (i, (kind, id)) in ALL.into_iter().enumerate() {
            assert!(kind as usize == i && Parting::of(&format!("parting.{id}")) == kind);
        }
        let owned = ig_items::all().in_slot(ig_items::Slot::Parting);
        assert_eq!(owned.filter(|i| format!("parting.{}", Parting::of(&i.id).id()) == i.id).count(), ALL.len());
    }
}
