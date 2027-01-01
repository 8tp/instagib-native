//! A map: what is drawn of it and what one bumps into.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::OnceLock;

use aim_ui::prelude::Color;
use ig_net::message::Mode;
use ig_pack::{Map, Pack};
use ig_render::{FlatLook, HillNow, Lab, Life, WallLook, WallTone};
use ig_sim::constants::EYE_HEIGHT;
use ig_sim::{Aabb, Arena, Vec3};

use crate::play::{Game, News, Who};
use crate::settings::{Settings, flat, theme};

/// Those this version has matches on, by the names of their files, and what they are called.
pub const MAPS: [(&str, &str); 9] = [
    ("causeway", "Causeway"),
    ("reactor", "Reactor"),
    ("lounge", "Lounge"),
    ("nuketown", "Cul-de-sac"),
    ("derrick", "Derrick"),
    ("containeryard", "Container Yard"),
    ("library", "Overdue"),
    ("deepend", "Deep End"),
    ("backrooms", "Backrooms"),
];

/// Where there are no matches. The server is not told of them, but that we know the Drive-in when we go
/// there.
pub const PLACES: [(&str, &str); 2] = [("training", "Training Range"), ("plaza", "Drive-in")];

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
    MAPS.iter().chain(&PLACES).find(|m| m.0 == id).map_or(id, |m| m.1)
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
    /// The black sheets in the doors, which hide as a wall does and stop nobody.
    pub sheets: Vec<Aabb>,
    /// So many of them are the map's own.
    own: usize,
    look: WallLook,
    tone: WallTone,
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
        let (walls, look, tone) = (arena.boxes.clone(), WallLook::default(), WallTone::new(&map.head));
        let sheets = map.head.looks.doors.iter().flat_map(|d| {
            arena.ways.iter().map(|w| {
                let ([x, y, z], [ox, oz], deep) = (w.from.at, w.from.out, f64::from(d.black));
                let (wide, [x, z]) = (f64::from(d.half), [x - ox * deep, z - oz * deep]);
                let (dx, dz) = (oz.abs() * wide + 0.01, ox.abs() * wide + 0.01);
                Aabb::from_six([x - dx, y, z - dz, x + dx, y + f64::from(d.height), z + dz])
            })
        });
        let sheets = sheets.collect();
        Ok(World { own: walls.len(), map, arena, walls, sheets, look, tone })
    }

    /// Walls that come and go: these, and none of those before.
    pub fn shut(&mut self, more: &[Aabb]) {
        for boxes in [&mut self.arena.boxes, &mut self.walls] {
            boxes.truncate(self.own);
            boxes.extend_from_slice(more);
        }
    }

    /// The walls are seen like this from now on: what [`ig_render::Renderer::set_walls`] is told too.
    pub fn wear(&mut self, look: &WallLook) {
        if self.look == *look {
            return;
        }
        self.look = *look;
        self.tone.look(&self.map.head, look);
    }

    /// In flat colours, which ones: what flies off a wall has its colour.
    pub fn flat(&self) -> Option<&FlatLook> {
        if let WallLook::Flat(flat) = &self.look { Some(flat) } else { None }
    }

    /// How light it is behind most beams, 0 to 1: a light beam needs a dark line along it there.
    pub fn behind_beams(&self) -> f32 {
        self.look.behind_beams()
    }

    /// How light it is behind somebody whose feet are there, for the rim of robots far away. It asks
    /// every wall of the map seven times.
    pub fn behind(&self, match_ms: f64, eye: Vec3, feet: Vec3) -> Lab {
        let level = self.arena.water.as_ref().map(|w| w.tide.at(match_ms).level);
        self.tone.behind(&self.map, level, eye, feet)
    }
}

/// How the settings want the walls of a map.
pub fn look(s: &Settings) -> WallLook {
    let of_screen = |hex: &str| theme::rgb(hex).map(|v| (v / 255.0) as f32);
    let w = &s.walls;
    if !w.flat {
        return WallLook::painted(of_screen(&w.tint), w.bright as f32);
    }
    let c = flat::colors(s);
    let colors = [&c.walls, &c.floor, &c.ceiling, &c.details, &flat::sides(&c)].map(|c| of_screen(c));
    WallLook::Flat(FlatLook { colors, light: w.light as f32 })
}

/// The colour that enemies have on this screen, all of them or their outline; `None`: each their own.
pub fn foe(s: &Settings) -> Option<Color> {
    let o = &s.others;
    let color = if o.bright { Some(&o.color) } else { o.outline.then_some(&o.outline_color) };
    color.map(|hex| {
        let [r, g, b] = theme::rgb(hex).map(|v| v as u32);
        Color::hex(r << 16 | g << 8 | b)
    })
}

/// One thing that happened, for what moves in the map. Where a rail went through the surface of water
/// it says where that was, and which way it was going, x and z.
pub fn happened(life: &mut Life, news: &News) -> Option<([f32; 3], [f32; 2])> {
    match news {
        News::Shot { from, to, .. } => life.shot(*from, *to),
        News::Boosted(at) => {
            life.boost(*at);
            None
        }
        _ => None,
    }
}

/// How everything stands that moves something in the map, once a picture. `hill`: the two halves of
/// whose it is, as the page shows it.
pub fn follow(life: &mut Life, game: &Game, hill: [Color; 2]) {
    life.clock(game.seen_ms());
    life.local_ahead(ahead());
    for p in game.people() {
        life.body(number(game.real(p.who)), p.feet, true);
    }
    let me = game.me.pos;
    if game.alive() {
        life.body(number(game.real(Who::Me)), me, true);
    }
    // Who watches, or is dead, or sees a replay, stands at no wall.
    let own = game.alive() && game.watch.is_none() && !game.filming();
    life.own_eye(own.then(|| -> Vec3 { [me[0], me[1] + EYE_HEIGHT, me[2]] }));
    let now = game.hill_seen();
    life.hill(now.as_ref().map(|h| HillNow {
        now: &h.now.id,
        next: h.next.map(|n| n.id.as_str()),
        seconds: h.moves_in.max(0.0).ceil() as u32,
        colors: hill.map(light),
    }));
}

/// A colour of the screen in linear light.
fn light(c: Color) -> [f32; 3] {
    [c.r, c.g, c.b].map(|v| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) })
}

/// The same number for the same person.
fn number(who: Who) -> u64 {
    let mut h = DefaultHasher::new();
    who.hash(&mut h);
    h.finish()
}

/// Seconds that the time here goes before that in Greenwich. Asked once: whoever plays on through the
/// night the clocks are changed sees it after the next start.
fn ahead() -> i32 {
    static AHEAD: OnceLock<i32> = OnceLock::new();
    *AHEAD.get_or_init(|| {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        now.map_or(0, |t| here(t.as_secs() as i64))
    })
}

#[cfg(unix)]
fn here(now: i64) -> i32 {
    // SAFETY: all zeros is a `tm`, and the call only reads the one and writes the other.
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&(now as libc::time_t), &mut tm).is_null() { 0 } else { tm.tm_gmtoff as i32 }
    }
}

#[cfg(windows)]
fn here(now: i64) -> i32 {
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    // SAFETY: all zeros is a `SYSTEMTIME`, and the call only writes it.
    let t = unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    // Only the time of the day counts.
    i32::from(t.wHour) * 3600 + i32::from(t.wMinute) * 60 + i32::from(t.wSecond) - (now % 86_400) as i32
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
    fn every_map_is_there_under_the_name_the_web_game_has_for_it() {
        #[derive(serde::Deserialize)]
        struct People {
            maps: HashMap<String, String>,
            playable: Vec<String>,
        }
        let web: People = ig_items::all().part("people").unwrap();
        for (id, name) in MAPS.iter().chain(&PLACES) {
            assert_eq!(web.maps.get(*id).map(String::as_str), Some(*name));
            assert!(!World::load(id).unwrap().arena.spawns.is_empty(), "{id}");
        }
        // The pages offer the same as the server is told.
        assert!(web.playable.iter().map(String::as_str).eq(MAPS.map(|m| m.0)), "{:?}", web.playable);
    }

    #[test]
    fn the_settings_say_how_the_walls_look() {
        let mut s = Settings::default();
        assert_eq!(look(&s), WallLook::default(), "a map as it is painted");
        s.walls.flat = true;
        s.walls.light = 0.5;
        let WallLook::Flat(paper) = look(&s) else { panic!("flat") };
        let first = &flat::FLAT.sets[0].colors;
        assert_eq!(paper.light, 0.5);
        assert_eq!(theme::hex(paper.colors[0].map(|v| f64::from(v) * 255.0)), first.walls);
        assert_eq!(theme::hex(paper.colors[4].map(|v| f64::from(v) * 255.0)), flat::sides(first));
    }

    #[test]
    fn enemies_have_one_colour_if_they_are_made_bright_or_have_a_line_around_them() {
        let mut s = Settings::default();
        (s.others.color, s.others.outline_color) = ("#ff00aa".into(), "#00ff80".into());
        (s.others.bright, s.others.outline) = (true, true);
        assert_eq!(foe(&s), Some(Color::hex(0xFF00AA)));
        s.others.bright = false;
        assert_eq!(foe(&s), Some(Color::hex(0x00FF80)));
        s.others.outline = false;
        assert_eq!(foe(&s), None);
    }

    /// Only worked out where no enemy has an outline, a few times a second for each robot.
    #[test]
    fn it_is_known_how_light_it_is_behind_somebody() {
        let mut w = World::load("causeway").unwrap();
        let (eye, feet) = ([0.0, 7.6, 10.0], [0.0, 6.0, -14.0]);
        let painted = w.behind(0.0, eye, feet);
        assert!(w.behind_beams() == 0.0 && w.flat().is_none());
        w.wear(&WallLook::Flat(FlatLook { colors: [[1.0; 3]; 5], light: 0.0 }));
        let white = w.behind(0.0, eye, feet);
        assert!(w.behind_beams() == 1.0 && w.flat().is_some());
        assert!(white[0] > 90.0 && painted[0] < white[0], "{painted:?} {white:?}");
    }

    #[test]
    fn every_mode_has_maps_for_any_number_of_people() {
        for mode in [Mode::Ffa, Mode::Tdm, Mode::Hill, Mode::Duel] {
            for people in 1..=8 {
                let maps = pool(mode, people);
                assert!(maps.len() >= 2 && maps.iter().all(|m| plays(mode, m)), "{mode:?} {people}: {maps:?}");
            }
        }
        assert!(pool(Mode::Ffa, 2).contains(&"deepend") && pool(Mode::Hill, 6).contains(&"backrooms"));
        assert!(!plays(Mode::Duel, "backrooms") && plays(Mode::Duel, "deepend"));
        assert!(!plays(Mode::Duel, "causeway") && plays(Mode::Duel, "library") && plays(Mode::Ffa, "causeway"));
        assert!(pool(Mode::Ffa, 8).contains(&"causeway") && !pool(Mode::Ffa, 2).contains(&"causeway"));
    }
}
