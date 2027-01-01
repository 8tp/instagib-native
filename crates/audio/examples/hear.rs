//! Writes down what a list of cues sounds like, for a comparison with the web game's own:
//! `cargo run -p ig-audio --example hear -- list.json folder`. Nothing is heard.
//!
//! Each cue is a name, how many seconds of it, and what happens when: `[0.5, "page", "coinIn", 3]`.

use std::path::Path;
use std::sync::Arc;

use ig_audio::{Bank, Mixer, Pages, Speaker};
use ig_pack::Pack;
use serde::Deserialize;

#[derive(Deserialize)]
struct Cue {
    name: String,
    seconds: f32,
    #[serde(default)]
    pack: Option<String>,
    /// So much before it is not written down; what happens then has a time below 0.
    #[serde(default)]
    lead: f32,
    /// The machines it needs, whose recordings are read before it begins.
    #[serde(default)]
    prepare: Vec<String>,
    does: Vec<(f32, String, String, f32)>,
}

const RATE: u32 = 48_000;
const BUFFER: usize = 128;

fn hear(cue: &Cue, assets: &Path) -> Vec<f32> {
    let pack = cue.pack.as_deref().unwrap_or("recorded.pack");
    let file = std::fs::read(assets.join(pack)).expect("the pack");
    let bank = Bank::read(&Pack::read(&file).expect("a pack")).expect("a bank");
    let (mut speaker, mut mixer): (Speaker, Mixer) = ig_audio::mixer(Arc::new(bank), RATE);
    if pack == "recorded.pack" {
        speaker.recordings(assets.join("recorded"));
        speaker.plain();
    }
    speaker.volume(0.7, 1.0, 1.0);
    let mut pages = Pages::default();
    pages.prepare(&mut speaker, &["menu", "feat", "case"]);
    for game in &cue.prepare {
        let all = if game == "battle" { "battle/".into() } else { format!("sit/{game}") };
        pages.play(&mut speaker, &all, 0.0);
        pages = Pages::default();
    }
    speaker.settle();
    // The volume takes a moment.
    mixer.render(&mut vec![0.0; RATE as usize], 2);
    let mut out = Vec::new();
    let mut next = cue.does.iter().peekable();
    while (out.len() as f32) < (cue.lead + cue.seconds) * RATE as f32 * 2.0 {
        let now = out.len() as f32 / 2.0 / RATE as f32 - cue.lead;
        while let Some((_, what, name, detail)) = next.next_if(|d| d.0 <= now) {
            match what.as_str() {
                "page" => pages.play(&mut speaker, name, *detail),
                "settle" => speaker.settle(),
                _ => panic!("{what}?"),
            }
        }
        let mut part = [0.0; BUFFER * 2];
        mixer.render(&mut part, 2);
        out.extend(part);
    }
    out.split_off((cue.lead * RATE as f32) as usize * 2)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (list, to) = (args.next().expect("a list"), args.next().expect("a folder"));
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let cues: Vec<Cue> = serde_json::from_slice(&std::fs::read(list).expect("the list")).expect("a list of cues");
    for cue in &cues {
        let bytes: Vec<u8> = hear(cue, &assets).iter().flat_map(|v| v.to_le_bytes()).collect();
        std::fs::write(Path::new(&to).join(format!("{}.f32", cue.name)), bytes).expect("a file");
    }
}
