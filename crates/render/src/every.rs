//! Everything there is to draw with is made once here, by the compiler of this system. Windows has one of its
//! own, and what it takes for no shader takes the whole graphics card with it, in the middle of a match.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use aim_gpu::Gpu;
use ig_pack::Pack;

use crate::moments::intro::{Opening, intros};
use crate::moments::{Block, Row, RowLight};
use crate::{Assets, Dress, Quality, Renderer, looks, plaza};

fn read(name: &str) -> Result<Vec<u8>, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    std::fs::read(root.join(name)).map_err(|e| format!("{name}: {e}"))
}

/// Says how long it took, past the test's own ears: whoever looks for what makes a first start slow reads it in
/// the log of a run that went well.
fn timed<T>(what: &str, make: impl FnOnce() -> T) -> T {
    let began = Instant::now();
    let made = make();
    _ = writeln!(std::io::stderr(), "pipelines: {:6.0} ms {what}", began.elapsed().as_secs_f64() * 1000.0);
    made
}

/// What is made on another thread, which nobody hears of when it breaks.
fn comes(what: &str, mut here: impl FnMut() -> bool) {
    timed(what, || {
        let end = Instant::now() + Duration::from_secs(120);
        while !here() {
            assert!(Instant::now() < end, "{what} never came");
            std::thread::sleep(Duration::from_millis(1));
        }
    });
}

#[test]
fn all_there_is_to_draw_with_can_be_made_on_this_system() {
    looks::read_with(read);
    let gpu = Gpu::headless().unwrap();
    let pack = |name| read(name).unwrap();
    let assets = Assets {
        env: Pack::read(&pack("env.pack")).unwrap(),
        body: Pack::read(&pack("character.pack")).unwrap(),
        gun: Pack::read(&pack("railgun.pack")).unwrap(),
    };
    let dress = Dress::plain([0.8, 0.1, 0.1], [0.1, 0.4, 1.0]);
    let light = RowLight {
        key_at: [0.0, 4.0, 4.0],
        key_to: [0.0; 3],
        key: [1.0; 3],
        rim_way: [0.0, 0.0, -1.0],
        rim: [1.0; 3],
        sky: [1.0; 3],
        ground: [0.2; 3],
        around: 1.0,
        exposure: 1.0,
        ink: [0.0; 3],
    };
    let blocks = vec![Block::new([0.0; 3], [1.0; 3], [1.0, 0.0, 0.0])];
    let row =
        Row { seen: true, people: Vec::new(), blocks, paper: Vec::new(), light, eye: 1.0, ends: [1.0; 2], far: 4.0 };
    let plain = Quality { plain_water: true, ..Quality::LOW };
    for (name, quality) in [("fine", Quality::HIGH), ("low", Quality::LOW), ("plain", plain)] {
        let mut r = timed(&format!("a match, {name}"), || Renderer::new(&gpu, aim_gpu::ENCODED, &assets, quality));
        comes("the row of the results", || r.line_up(&gpu, Some(&row), 0.0));
        r.load(&gpu, &Pack::read(&pack("maps/plaza.map")).unwrap());
        let files = plaza::Files::read(read).unwrap();
        timed("the drive-in", || r.open_plaza(&gpu, &files));
        for which in 0..intros().len() as u8 {
            let low = !quality.glow;
            let of = Opening { which, dress, beam: [0.1, 0.4, 1.0], calm: false, low };
            comes(&format!("intro {}", intros()[usize::from(which)].id), || r.ready_intro(&gpu, &of, (320, 180)));
        }
        for finish in 0..looks::all().finishes.len() as u16 {
            if looks::all().model(finish).is_some() {
                comes(&format!("gun {finish}"), || {
                    r.guns.sort();
                    r.guns.shape(&gpu, &r.porter, finish).is_some()
                });
            }
        }
        gpu.check().unwrap();
    }
}

/// A part that is only known when the shader runs can be read everywhere, and written to nowhere on Windows:
/// `v[axis] = 1.0` is no shader there. This finds it on any system.
#[test]
fn no_shader_writes_to_a_part_by_its_number() {
    fn all_in(folder: PathBuf, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            match path.extension() {
                _ if path.is_dir() => all_in(path, found),
                Some(end) if end == "wgsl" => found.push(path),
                _ => {}
            }
        }
    }
    let writes = |line: &str| {
        let line = line.split("//").next().unwrap_or_default();
        let Some((to, _)) = line.split_once('=').filter(|(_, from)| !from.starts_with('=')) else { return false };
        let to = to.trim_end_matches(['+', '-', '*', '/', '|', '&', '^', '%']).trim();
        let which = to.strip_suffix(']').and_then(|to| to.rsplit_once('[')).map(|(_, which)| which);
        which.is_some_and(|which| which.trim_end_matches('u').parse::<u32>().is_err())
    };
    assert!(writes("    n[axis] = side;") && writes("p[(axis + 1u) % 3u] += c.x; // so"));
    assert!(
        !writes("n[1u] = side;") && !writes("let a = b[i];") && !writes("if a[i] == 2.0 {") && !writes("// a[i] = 1")
    );
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for folder in ["src", "../../engine/ui/src"] {
        all_in(root.join(folder), &mut files);
    }
    assert!(files.len() > 40, "{}", files.len());
    let mut wrong = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        let lines = text.lines().enumerate().filter(|(_, line)| writes(line));
        wrong.extend(lines.map(|(i, line)| format!("{}:{}: {}", file.display(), i + 1, line.trim())));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
