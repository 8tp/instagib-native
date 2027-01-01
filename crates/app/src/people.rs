//! Who wears which colour. `src/game/character/skin.ts` and `free-colors.ts`.

/// The ten robots everybody can have, in the order of the game's palette.
pub const SKINS: [(&str, u32); 10] = [
    ("blaze", 0xFF6B4E),
    ("amber", 0xFFB21E),
    ("lime", 0x99DF2C),
    ("jade", 0x1FD6A0),
    ("sky", 0x27B8FF),
    ("cobalt", 0x8791FF),
    ("violet", 0xC976FF),
    ("magenta", 0xFF5FA5),
    ("volt", 0xE7CB34),
    ("crimson", 0xFF6873),
];

/// The server calls its bots "BOT Vex". No person's name has a space in it.
pub fn plain_name(name: &str) -> &str {
    name.strip_prefix("BOT ").unwrap_or(name)
}

/// A name always has the same colour.
pub fn skin_of(name: &str) -> usize {
    let hash = |h: u32, c: u16| (h ^ u32::from(c)).wrapping_mul(16777619);
    plain_name(name).encode_utf16().fold(2166136261, hash) as usize % SKINS.len()
}

/// The one somebody chose, as "skin.sky". None for those that are not free.
pub fn skin_named(id: &str) -> Option<usize> {
    let name = id.strip_prefix("skin.")?;
    SKINS.iter().position(|s| s.0 == name)
}

/// The picture of their head.
pub fn head(skin: usize) -> String {
    format!("head-{:06x}", SKINS[skin % SKINS.len()].1)
}

/// And in the colour of their team.
pub fn head_in(team: Option<u8>, skin: usize) -> String {
    match team {
        Some(0) => "head-cf4a3a".into(),
        Some(_) => "head-3f78b8".into(),
        None => head(skin),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_colours_are_those_of_the_robots() {
        let body = ig_pack::Pack::<ig_pack::Character>::read(&crate::world::read("character.pack").unwrap()).unwrap();
        let ours: Vec<String> = SKINS.iter().map(|s| format!("#{:06x}", s.1)).collect();
        assert_eq!(body.head.skins, ours);
        for skin in 0..SKINS.len() {
            assert!(crate::world::read(&format!("pictures/{}.webp", head(skin))).is_ok());
        }
        for team in 0..2 {
            assert!(crate::world::read(&format!("pictures/{}.webp", head_in(Some(team), 0))).is_ok());
        }
        assert_eq!(skin_of("BOT Vex"), skin_of("Vex"));
        assert_eq!(skin_named("skin.sky"), Some(4));
    }
}
