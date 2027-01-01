//! The pictures Discord loads by itself, all of them on the website. `server/pages/maps.ts` there has
//! the names of the maps' pages.

pub const SITE: &str = "https://instagib.win";

/// Ours, and what the website calls them.
const MAPS: [(&str, &str); 10] = [
    ("backrooms", "backrooms"),
    ("causeway", "causeway"),
    ("containeryard", "container-yard"),
    ("deepend", "deep-end"),
    ("derrick", "derrick"),
    ("library", "overdue"),
    ("lounge", "lounge"),
    ("nuketown", "cul-de-sac"),
    ("reactor", "reactor"),
    ("training", "training"),
];

/// The only one there that is a square.
pub fn logo() -> String {
    format!("{SITE}/apple-touch-icon.png")
}

fn named(map: &str) -> Option<&'static str> {
    MAPS.iter().find(|m| m.0 == map).map(|m| m.1)
}

pub fn of(map: &str) -> Option<String> {
    named(map).map(|name| format!("{SITE}/maps/{name}.webp"))
}

/// What the website says of it.
pub fn page(map: &str) -> Option<String> {
    named(map).filter(|name| *name != "training").map(|name| format!("{SITE}/maps/{name}"))
}

pub fn ranked() -> String {
    format!("{SITE}/maps/ranked.webp")
}

pub fn drive_in() -> String {
    format!("{SITE}/news/drive-in.webp")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_those_the_site_has() {
        assert_eq!(of("library").as_deref(), Some("https://instagib.win/maps/overdue.webp"));
        assert_eq!(page("nuketown").as_deref(), Some("https://instagib.win/maps/cul-de-sac"));
        assert_eq!((of("../x"), of(""), page("training")), (None, None, None));
    }
}
