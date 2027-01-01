//! Whether what a head says is in the file. A download that broke off, or an old file beside a new
//! program, has to end in a sentence and not in a crash: whoever reads a file asks this first, and
//! nobody after that asks again.

use crate::{Character, Env, Face, Gun, Map, Pack, PackError, Part, Sounds};

/// Larger than any file of ours, and small enough to be had.
pub(crate) const LARGEST: u32 = 1 << 30;

fn fail(what: impl Into<String>) -> Result<(), PackError> {
    Err(PackError(what.into()))
}

/// Metres from the middle that a map may reach. Ours do not get to a tenth of it, and whoever makes a
/// grid over a map reckons with it.
const WIDEST: f64 = 1000.0;

/// Metres: what rounding may make of a face and the box it belongs to.
const SLACK: f64 = 1e-6;

/// A place on a map, or a size there.
pub(crate) fn near(v: &[f64]) -> bool {
    // (NaN is not, either.)
    v.iter().all(|v| v.abs() <= WIDEST)
}

fn finite(name: &str, numbers: impl IntoIterator<Item = f64>) -> Result<(), PackError> {
    if numbers.into_iter().all(f64::is_finite) { Ok(()) } else { fail(format!("{name}: not a number")) }
}

impl<T> Pack<T> {
    /// A list of things of so many bytes each, and how many there are.
    fn list(&self, name: &str, part: Part, each: usize) -> Result<usize, PackError> {
        if !self.holds(part) || each == 0 || !part.bytes.is_multiple_of(each) {
            fail(format!("{name}: {} bytes at {} are not there", part.bytes, part.at))?;
        }
        Ok(part.bytes / each)
    }

    /// Three corners each, all of which are there.
    fn triangles(&self, name: &str, vertices: Part, each: usize, indices: Part) -> Result<(), PackError> {
        let corners = self.list(name, vertices, each)?;
        self.list(name, indices, 3 * 4)?;
        if self.words(indices).iter().any(|i| *i as usize >= corners) {
            fail(format!("{name}: a corner that is not there"))?;
        }
        Ok(())
    }

    fn some(&self, name: &str, part: Part, each: usize, least: usize) -> Result<(), PackError> {
        match self.list(name, part, each)? {
            n if n >= least => Ok(()),
            n => fail(format!("{name}: {n} of them, and it takes {least}")),
        }
    }
}

impl Pack<Map> {
    pub fn check(&self) -> Result<(), PackError> {
        let h = &self.head;
        if h.boxes.len() < 2 || h.boxes.len() != h.tops.len() || h.boxes.len() != h.surfaces.len() {
            fail("its boxes do not fit together")?;
        }
        if !h.boxes.iter().all(|b| near(b)) || !near(&h.bounds) || !h.spawns.iter().chain([&h.spawn]).all(|s| near(s)) {
            fail("a place that is on no map")?;
        }
        if h.boxes.iter().any(|b| (0..3).any(|i| b[i] > b[i + 3])) {
            fail("a box that is inside out")?;
        }
        if h.spawns.is_empty() {
            fail("nowhere to begin")?;
        }
        h.rules.check(h.boxes.len())?;
        // What one runs through or swims in has to be seen, and nothing else.
        let ways = h.rules.doors.len() * 2;
        if ways > crate::MOST_WAYS || h.looks.doors.as_ref().map_or(0, |d| d.glow.len()) != ways {
            fail("the light of other doors")?;
        }
        match (&h.rules.water, &h.looks.water) {
            (None, None) => {}
            (Some(_), Some(look)) if look.is_sound() => {}
            _ => fail("water that is not to be seen")?,
        }
        for t in &h.textures {
            let [w, h] = t.size;
            let within = (1..=8192).contains(&w) && (1..=8192).contains(&h);
            if !within || self.list("texture", t.data, 4)? != w as usize * h as usize {
                fail(format!("a texture that is not {w} by {h}"))?;
            }
        }
        for m in h.meshes.iter().chain(h.faces.iter().filter_map(|f| f.fixtures.as_ref())) {
            self.triangles(&m.name, m.vertices, 13 * 4, m.indices)?;
            if [m.albedo, m.normal, m.orm].into_iter().flatten().any(|t| t >= h.textures.len()) {
                fail(format!("{}: a texture that is not there", m.name))?;
            }
        }
        if h.lightmap.texture >= h.textures.len() {
            fail("no light map")?;
        }
        let b = &h.bake;
        if b.boxes.len() != b.drawn.len() || b.boxes.len() != b.sun_ignored.len() {
            fail("its light does not fit its boxes")?;
        }
        if b.faces.iter().any(|f| !(0.0..b.boxes.len() as f64).contains(&f[0])) {
            fail("the face of a box that is not there")?;
        }
        // One of three axes, and room in the light map.
        let [width, height] = h.textures[h.lightmap.texture].size.map(f64::from);
        let lies = |f: &[f64; 14]| {
            // The face of its box that looks that way: what one sees is where one bumps into it.
            let mut sorted = [f[1], f[4], f[5]];
            sorted.sort_by(f64::total_cmp);
            let axes = sorted == [0.0, 1.0, 2.0] && f[2].abs() == 1.0 && {
                let (b, [axis, u, v]) = (&b.boxes[f[0] as usize], [f[1], f[4], f[5]].map(|a| a as usize));
                let along = |from: f64, to: f64, a: usize| b[a] - SLACK <= from && from <= to && to <= b[a + 3] + SLACK;
                let plane = b[if f[2] > 0.0 { axis + 3 } else { axis }];
                (plane - f[3]).abs() <= SLACK && along(f[6], f[7], u) && along(f[8], f[9], v)
            };
            let on = f[10] >= 0.0 && f[11] >= 0.0 && f[12] >= 1.0 && f[13] >= 1.0;
            axes && on && f[10] + f[12] <= width && f[11] + f[13] <= height && near(&f[6..10])
        };
        if !b.faces.iter().all(lies) {
            fail("a face that is not on the light map")?;
        }
        if let Some(f) = &h.faces {
            let each = [(f.kinds, 1), (f.lips, 4), (f.colors, 12)];
            for (part, size) in each {
                if self.list("faces", part, size)? != b.faces.len() {
                    fail("other faces")?;
                }
            }
            if self.bytes(f.kinds).iter().any(|k| k & Face::ROLE > Face::SIDES) {
                fail("a face of no kind")?;
            }
            // It is a part of its face, measured from the top.
            let fits = |(lip, f): (&f32, &[f64; 14])| (-SLACK..=f[9] - f[8] + SLACK).contains(&f64::from(*lip));
            if !self.floats(f.lips).iter().zip(&b.faces).all(fits) {
                fail("an edge that is not on its face")?;
            }
            if let Some(m) = f.marks {
                self.triangles("marks", m.vertices, 8 * 4, m.indices)?;
            }
            if !f.gain.is_finite() || f.gain <= 0.0 {
                fail("no light at all")?;
            }
        }
        Ok(())
    }
}

impl Pack<Env> {
    pub fn check(&self) -> Result<(), PackError> {
        if self.head.levels.is_empty() {
            fail("nothing to reflect")?;
        }
        for l in &self.head.levels {
            // Six faces of half floats.
            if !(1..=4096).contains(&l.size) || self.list("level", l.data, 12)? != l.size as usize * l.size as usize {
                fail(format!("a level that is not {} wide", l.size))?;
            }
        }
        Ok(())
    }
}

impl Pack<Character> {
    pub fn check(&self) -> Result<(), PackError> {
        let h = &self.head;
        if h.stride != 17 || h.bones.is_empty() || h.hand >= h.bones.len() {
            fail("a body of another kind")?;
        }
        if h.pitches.is_empty() || h.frames == 0 || h.directions == 0 || h.skins.is_empty() {
            fail("a body that cannot move")?;
        }
        self.some("vertices", h.vertices, h.stride * 4, 3)?;
        let bone = |v: &[f32]| (0.0..h.bones.len() as f32).contains(&v[16].round());
        if !self.floats(h.vertices).chunks_exact(h.stride).all(bone) {
            fail("a bone that is not there")?;
        }
        let pose = h.bones.len() * 12 * 4;
        let all = h.directions.saturating_mul(h.pitches.len()).saturating_mul(h.frames);
        self.some("run", h.run, pose, all)?;
        for (name, part) in [("idle", h.idle), ("rise", h.rise), ("fall", h.fall)] {
            self.some(name, part, pose, h.pitches.len())?;
        }
        Ok(())
    }
}

impl Pack<Gun> {
    pub fn check(&self) -> Result<(), PackError> {
        for mesh in [&self.head.high, &self.head.low] {
            self.some("gun", mesh.vertices, 10 * 4, mesh.count as usize)?;
        }
        if self.head.colors.len() != self.head.surfaces.len() {
            fail("a gun of another kind")?;
        }
        Ok(())
    }
}

impl Pack<Sounds> {
    pub fn check(&self) -> Result<(), PackError> {
        for c in &self.head.clips {
            if !(1..=2).contains(&c.channels) || !(8_000..=192_000).contains(&c.rate) || !c.peak.is_finite() {
                fail(format!("{}: not a sound", c.name))?;
            }
            self.list(&c.name, c.data, 2 * usize::from(c.channels))?;
        }
        if self.head.clips.len() >= usize::from(u16::MAX) {
            fail("more sounds than there are numbers for")?;
        }
        finite("rooms", self.head.rooms.values().flat_map(|r| [r.seconds, r.predelay, r.damp, r.wet]).map(f64::from))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str) -> Vec<u8> {
        std::fs::read(format!("{}/../../assets/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    /// The same file with other words in its head.
    fn with(name: &str, change: impl Fn(&mut serde_json::Value)) -> Vec<u8> {
        let file = file(name);
        let long = u32::from_le_bytes(file[8..12].try_into().unwrap()) as usize;
        let mut head = serde_json::from_slice(&file[16..16 + long]).unwrap();
        change(&mut head);
        let head = head.to_string().into_bytes();
        let mut out = file[..8].to_vec();
        out.extend((head.len() as u32).to_le_bytes());
        out.extend(&file[12..16]);
        out.extend(head);
        out.extend(&file[16 + long..]);
        out
    }

    fn map(file: &[u8]) -> Result<(), String> {
        Pack::<Map>::read(file).and_then(|p| p.check()).map_err(|e| e.to_string())
    }

    #[test]
    fn our_own_files_are_whole() {
        for name in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/maps")).unwrap() {
            let name = name.unwrap().file_name().into_string().unwrap();
            assert_eq!(map(&file(&format!("maps/{name}"))), Ok(()), "{name}");
        }
        Pack::<Env>::read(&file("env.pack")).unwrap().check().unwrap();
        Pack::<Character>::read(&file("character.pack")).unwrap().check().unwrap();
        Pack::<Gun>::read(&file("railgun.pack")).unwrap().check().unwrap();
        Pack::<Sounds>::read(&file("sounds.pack")).unwrap().check().unwrap();
    }

    #[test]
    fn a_damaged_file_is_refused() {
        let whole = file("maps/library.map");
        for cut in [0, 3, 15, 16, 500, whole.len() / 2, whole.len() - 1] {
            assert!(map(&whole[..cut]).is_err(), "cut at {cut}");
        }
        // One bit, anywhere in the numbers.
        let mut other = whole.clone();
        let middle = whole.len() * 2 / 3;
        other[middle] ^= 4;
        assert!(map(&other).is_err());
        // More than any machine has.
        let mut huge = whole.clone();
        huge[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(map(&huge).is_err());
    }

    #[test]
    fn a_head_that_says_more_than_there_is_is_refused() {
        assert_eq!(map(&with("maps/library.map", |_| {})), Ok(()));
        #[allow(clippy::type_complexity)]
        let wrong: [(&str, fn(&mut serde_json::Value)); 16] = [
            ("off the light map", |h| h["bake"]["faces"][3][10] = 5000.into()),
            ("a face that lies on itself", |h| h["bake"]["faces"][3][4] = h["bake"]["faces"][3][1].clone()),
            ("a face that looks nowhere", |h| h["bake"]["faces"][3][2] = 0.5.into()),
            ("a face beside its box", |h| h["bake"]["faces"][3][3] = 77.5.into()),
            ("a face larger than its box", |h| h["bake"]["faces"][3][7] = 900.into()),
            ("a face that is inside out", |h| h["bake"]["faces"][3].as_array_mut().unwrap().swap(8, 9)),
            ("fewer faces", |h| _ = h["bake"]["faces"].as_array_mut().unwrap().pop()),
            ("behind the end", |h| h["meshes"][0]["vertices"]["at"] = 4_000_000_000u64.into()),
            ("between two numbers", |h| h["meshes"][0]["indices"]["at"] = 2.into()),
            ("no such texture", |h| h["meshes"][0]["albedo"] = 999.into()),
            ("fewer corners", |h| h["meshes"][0]["vertices"]["bytes"] = 52.into()),
            ("nowhere to begin", |h| h["spawns"] = serde_json::json!([])),
            ("another size", |h| h["textures"][0]["size"] = serde_json::json!([3, 3])),
            ("a belt that is no box", |h| h["rules"]["belts"] = serde_json::json!([{ "index": 9999, "by": [1, 0] }])),
            ("no such name", |h| h["rules"]["tags"][0] = 999.into()),
            ("a box too few", |h| _ = h["boxes"].as_array_mut().unwrap().pop()),
        ];
        for (what, change) in wrong {
            assert!(map(&with("maps/library.map", change)).is_err(), "{what}");
        }
    }

    /// Water and doors are rules for the one and a picture for the other, and have to be both.
    #[test]
    fn water_and_doors_are_there_to_be_seen() {
        let has = |name: &str, what: fn(&Map) -> bool| Pack::<Map>::read(&file(name)).is_ok_and(|p| what(&p.head));
        let all: Vec<String> = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/maps"))
            .unwrap()
            .map(|f| format!("maps/{}", f.unwrap().file_name().into_string().unwrap()))
            .collect();
        let wet = all.iter().find(|m| has(m, |m| m.rules.water.is_some())).expect("one has water");
        let doors = all.iter().find(|m| has(m, |m| !m.rules.doors.is_empty())).expect("one has doors");
        #[allow(clippy::type_complexity)]
        let wrong: [(&str, &String, fn(&mut serde_json::Value)); 8] = [
            ("water nobody sees", wet, |h| h["looks"]["water"] = serde_json::Value::Null),
            ("water nobody swims in", wet, |h| h["rules"]["water"] = serde_json::Value::Null),
            ("a puddle", wet, |h| h["rules"]["water"]["area"] = serde_json::json!([0.0, 0.0, 0.2, 9.0])),
            ("an ocean", wet, |h| h["rules"]["water"]["area"] = serde_json::json!([-900.0, -900.0, 900.0, 900.0])),
            ("waves that stand still", wet, |h| h["looks"]["water"]["wave"]["seconds"] = 0.into()),
            ("a shore that is no way", wet, |h| h["looks"]["water"]["shore"]["dist"] = 0.into()),
            ("doors nobody sees", doors, |h| h["looks"]["doors"] = serde_json::Value::Null),
            ("more doors than there is room for", doors, |h| {
                let all = h["rules"]["doors"].as_array_mut().unwrap();
                let one = all[0].clone();
                all.resize(9, one);
                let glow = h["looks"]["doors"]["glow"].as_array_mut().unwrap();
                let one = glow[0].clone();
                glow.resize(18, one);
            }),
        ];
        for (what, name, change) in wrong {
            assert!(map(&with(name, change)).is_err(), "{what}");
        }
    }
}
