//! A map: what is drawn of it and what one bumps into.

use ig_pack::{Map, Pack};
use ig_sim::{Aabb, Vec3};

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

pub fn map_name(id: &str) -> &str {
    MAPS.iter().find(|m| m.0 == id).map_or(id, |m| m.1)
}

pub struct World {
    pub map: Pack<Map>,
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
        let walls = map.head.boxes.iter().map(|b| Aabb::from_six(*b)).collect();
        Ok(World { map, walls })
    }

    /// Fell out of it, or is nowhere at all.
    pub fn lost(&self, p: Vec3) -> bool {
        let [x0, y0, z0, x1, _, z1] = self.map.head.bounds;
        !p.iter().all(|v| v.is_finite())
            || p[1] < y0 - 6.0
            || !(x0 - 4.0..=x1 + 4.0).contains(&p[0])
            || !(z0 - 4.0..=z1 + 4.0).contains(&p[2])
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
            let yaws = w.map.head.spawns.iter().map(|s| ig_sim::spawn_yaw(*s, w.map.head.bounds, &w.walls));
            yaws.map(|y| (y * 1e6).round() / 1e6).collect::<Vec<_>>()
        };
        let causeway = [1.668971, 1.276272, 0.0, 1.865321, -1.668971, -1.276272, 0.0, -1.865321];
        let more = [1.472622, 1.865321, 3.141593, 1.276272, -1.472622, -1.865321, 3.141593, -1.276272];
        assert_eq!(of("causeway"), [causeway, more].concat());
        let library = [0.19635, 3.141593, 1.276272, 2.748894, -2.945243, 0.0, -1.865321, -0.392699];
        assert_eq!(of("library"), library);
    }
}
