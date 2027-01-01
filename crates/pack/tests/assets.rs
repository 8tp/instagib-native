//! Every exported file can be read, and holds what its head says.

use ig_pack::{Character, Env, Gun, Map, Pack};

fn file(name: &str) -> Vec<u8> {
    let path = format!("{}/../../assets/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn maps() {
    for id in ["causeway", "reactor", "lounge", "nuketown", "containeryard", "derrick", "library"] {
        let map = Pack::<Map>::read(&file(&format!("maps/{id}.map"))).unwrap_or_else(|e| panic!("{id}: {e}"));
        assert_eq!(map.head.tops.len(), map.head.boxes.len());
        assert_eq!(map.head.surfaces.len(), map.head.boxes.len());
        for t in &map.head.textures {
            assert_eq!(map.bytes(t.data).len(), (t.size[0] * t.size[1] * 4) as usize);
        }
        for m in &map.head.meshes {
            let vertices = map.floats(m.vertices).len() / 13;
            let indices: &[u32] = bytemuck::cast_slice(map.bytes(m.indices));
            assert!(indices.iter().all(|i| (*i as usize) < vertices), "{id} {}", m.name);
        }
    }
}

#[test]
fn everything_else() {
    let c = Pack::<Character>::read(&file("character.pack")).unwrap();
    let (h, bones) = (&c.head, c.head.bones.len());
    assert_eq!(c.floats(h.run).len(), h.directions * h.pitches.len() * h.frames * bones * 12);
    assert_eq!(c.floats(h.idle).len(), h.pitches.len() * bones * 12);
    assert!(c.floats(h.run).iter().all(|v| v.is_finite()));
    let gun = Pack::<Gun>::read(&file("railgun.pack")).unwrap();
    assert_eq!(gun.floats(gun.head.high.vertices).len(), gun.head.high.count as usize * 9);
    let env = Pack::<Env>::read(&file("env.pack")).unwrap();
    for level in &env.head.levels {
        assert_eq!(env.bytes(level.data).len(), (level.size * level.size * 6 * 2) as usize);
    }
}

#[test]
fn a_broken_file_is_an_error() {
    let mut whole = file("railgun.pack");
    whole.truncate(whole.len() / 2);
    assert!(Pack::<Gun>::read(&whole).is_err());
    assert!(Pack::<Gun>::read(b"IGPK").is_err());
    assert!(Pack::<Gun>::read(b"").is_err());
}
