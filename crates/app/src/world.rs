//! A map: what is drawn of it and what one bumps into.

use std::collections::HashMap;
use std::sync::OnceLock;

use ig_net::message::Mode;
use ig_pack::{Map, Pack};
use ig_sim::{Aabb, Arena};

/// Those this version has, by the names of their files, and what they are called.
pub const MAPS: [(&str, &str); 7] = [
    ("causeway", "Causeway"),
    ("reactor", "Reactor"),
    ("lounge", "Lounge"),
    ("nuketown", "Cul-de-sac"),
    ("derrick", "Derrick"),
    ("containeryard", "Container Yard"),
    ("library", "Overdue"),
];

/// Those we can really play on: one that is missing would only be found out in the match, and whoever
/// leaves a ranked match has lost it.
pub fn ready() -> Vec<&'static str> {
    let there = |id: &&str| {
        let name = format!("maps/{id}.map");
        let file = || std::fs::metadata(assets().join(&name)).is_ok_and(|m| m.len() > 0);
        ig_shell::files::packed(&name).is_some() || file()
    };
    MAPS.iter().map(|m| m.0).filter(there).collect()
}

pub fn map_name(id: &str) -> &str {
    MAPS.iter().find(|m| m.0 == id).map_or(id, |m| m.1)
}

/// For each mode the maps for so many people, 1 to 8, as the web game has them.
fn pools() -> &'static HashMap<String, Vec<Vec<String>>> {
    static POOLS: OnceLock<HashMap<String, Vec<Vec<String>>>> = OnceLock::new();
    // It is part of the program, and a test reads it.
    POOLS.get_or_init(|| ig_items::all().part("pools").expect("the exporter writes it"))
}

fn ours(wanted: &[String]) -> Vec<&'static str> {
    MAPS.iter().map(|m| m.0).filter(|m| wanted.iter().any(|w| w == m)).collect()
}

/// What "any map" means in this mode with so many people.
pub fn pool(mode: Mode, people: usize) -> Vec<&'static str> {
    let maps = pools().get(mode.name()).map(|p| &p[people.clamp(1, 8) - 1]);
    let maps = maps.map(|m| ours(m)).unwrap_or_default();
    if maps.is_empty() { MAPS.iter().map(|m| m.0).collect() } else { maps }
}

/// Whether somebody may choose this map for this mode: a duel needs one of its own.
pub fn plays(mode: Mode, map: &str) -> bool {
    mode != Mode::Duel || pool(mode, 2).contains(&map)
}

pub struct World {
    pub map: Pack<Map>,
    /// What the rules know of it.
    pub arena: Arena,
    /// `arena.boxes`, for everybody who only asks what is in the way.
    pub walls: Vec<Aabb>,
}

pub use ig_shell::files::{assets, read};

impl World {
    pub fn load(id: &str) -> Result<World, String> {
        // The name comes from the server, and it is about to be part of a path.
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
            return Err(format!("{id:?} is no map"));
        }
        let map = Pack::<Map>::read(&read(&format!("maps/{id}.map"))?);
        let map = map.and_then(|m| m.check().map(|()| m)).map_err(|e| format!("{id}: {e}"))?;
        let arena = map.head.arena();
        Ok(World { walls: arena.boxes.clone(), map, arena })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As `spawnYaw` of the web game says, in the order of the spawns.
    #[test]
    #[allow(clippy::approx_constant)]
    fn whoever_comes_back_looks_where_the_web_game_looks() {
        let of = |id: &str| {
            let w = World::load(id).unwrap();
            let yaws = w.arena.spawns.iter().map(|s| w.arena.spawn_yaw(*s));
            yaws.map(|y| (y * 1e6).round() / 1e6).collect::<Vec<_>>()
        };
        let causeway = [1.668971, 1.276272, 0.0, 1.865321, -1.668971, -1.276272, 0.0, -1.865321];
        let more = [1.472622, 1.865321, 3.141593, 1.276272, -1.472622, -1.865321, 3.141593, -1.276272];
        assert_eq!(of("causeway"), [causeway, more].concat());
        let library = [0.19635, 3.141593, 1.276272, 2.748894, -2.945243, 0.0, -1.865321, -0.392699];
        assert_eq!(of("library"), library);
    }

    #[test]
    fn every_mode_has_maps_for_any_number_of_people() {
        for mode in [Mode::Ffa, Mode::Tdm, Mode::Hill, Mode::Duel] {
            for people in 1..=8 {
                let maps = pool(mode, people);
                assert!(maps.len() >= 2 && maps.iter().all(|m| plays(mode, m)), "{mode:?} {people}: {maps:?}");
            }
        }
        assert!(!plays(Mode::Duel, "causeway") && plays(Mode::Duel, "library") && plays(Mode::Ffa, "causeway"));
        assert!(pool(Mode::Ffa, 8).contains(&"causeway") && !pool(Mode::Ffa, 2).contains(&"causeway"));
    }
}
