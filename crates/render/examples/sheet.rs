//! Pictures of things as a page shows them, one file each, to lay beside the web game's own in
//! `assets/pictures/items`:
//!
//!   cargo run -p ig-render --example sheet -- <folder> gun.dragon rail.crimson …

use std::f32::consts::{FRAC_PI_2, PI};
use std::path::{Path, PathBuf};

use aim_gpu::{Gpu, Target};
use ig_pack::Pack;
use ig_render::{
    Assets, Beam, Camera, Dress, Exhibit, Figure, Gear, GunLook, Paint, Quality, Renderer, Solo, Subject, Thing,
    Trigger, all, people, placed, wardrobe,
};

type Fail = Box<dyn std::error::Error>;

fn read(name: &str) -> Result<Vec<u8>, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    std::fs::read(root.join(name)).map_err(|e| format!("{name}: {e}"))
}

/// How the web game's studio (`screens/stage/studio.ts`) looks at each: the size of the picture too.
fn exhibit<'a>(id: &str, who: &'a mut Option<Figure>) -> Option<([u32; 2], Camera, Subject<'a>)> {
    let camera = |look, dist, up, fov: f32| Camera { look, dist, up, fov: fov.to_radians(), roll: 0.0 };
    match id.split('.').next()? {
        "gun" => {
            let pivot = placed([0.0; 3], [0.26, 1.12, -0.1], 1.0);
            let place = ig_render::joined(&pivot, &placed([0.0, 0.0, 0.23], [0.0; 3], 1.0));
            // gun.stock+kills.137+marks.3+festive+streak.12: what is on it too.
            let mut all_of = id.split('+');
            let mut look = GunLook { finish: all().finish(all_of.next()?)?, ..GunLook::default() };
            for more in all_of {
                let (what, n) = more.split_once('.').unwrap_or((more, "1"));
                match what {
                    "kills" => look.kills = n.parse().ok(),
                    "marks" => look.marks = n.parse().ok()?,
                    "festive" => look.festive = true,
                    _ => (look.streak, look.sheen) = (n.parse().ok()?, Some([1.0, 0.64, 0.07])),
                }
            }
            let what = Subject::Gun { place, look, trigger: Trigger::READY };
            let (size, dist) =
                if look.kills.is_some() || look.marks > 0 { ([960, 480], 1.3) } else { ([480, 240], 2.6) };
            Some((size, camera([0.0; 3], dist, 0.3 * dist / 2.6, 20.0), what))
        }
        "rail" => {
            let (from, to) = ([-1.5, -0.42, 0.3], [1.5, 0.42, -0.3]);
            let life = Beam::lasts(false, false);
            let beam = Beam { from, to, age: 0.09, look: all().rail(id)?, ours: false, life, seed: 0.3 };
            Some(([480, 240], camera([0.0; 3], 5.2, 0.0, 20.0), Subject::Beam(beam)))
        }
        "car" => {
            let place = placed([0.0; 3], [0.0, PI - 0.72, 0.0], 1.0);
            let what = Subject::Thing { place, what: Thing::Car(known(id)?, COLOR) };
            Some(([480, 300], camera([0.0, 0.85, 0.0], 13.0, 2.6, 20.0), what))
        }
        "case" => {
            let (kind, open) = id.split_once('.')?.1.split_once('@').unwrap_or((id.split_once('.')?.1, "0"));
            let what = Thing::Case(known(kind)?, open.parse().ok()?);
            let what = Subject::Thing { place: placed([0.0; 3], [0.0, -0.5, 0.0], 1.0), what };
            Some(([320, 260], camera([0.0, 0.44, 0.0], 3.9, 0.9, 22.0), what))
        }
        group => {
            let mut dress = Dress::plain(COLOR, [0.038, 0.381, 1.0]);
            let worn = ["hat", "face", "back"].iter().position(|g| *g == group);
            let thing = worn.is_some();
            let (size, camera, turn) = match (id, group) {
                ("back.windup", _) => ([320, 320], camera([0.0, 1.36, 0.12], 1.75, 0.3, 26.0), PI + 0.95),
                (_, "back") => ([320, 320], camera([0.0, 1.2, 0.0], 3.0, 0.18, 26.0), PI - 0.45),
                (_, "face") => ([320, 320], camera([0.0, 1.66, 0.0], 1.05, 0.08, 26.0), -0.4),
                (_, "hat") => ([320, 320], camera([0.0, 1.95, 0.0], 1.5, 0.18, 26.0), -0.45),
                (_, "emote") => ([400, 320], camera([0.0, 1.0, 0.0], 5.6, 0.3, 26.0), -0.35),
                (_, "dye") => ([420, 252], camera([0.0, 1.63, 0.0], 1.25, 0.16, 26.0), -0.35),
                (_, "fx") => ([320, 320], camera([0.0, 1.95, 0.0], 2.2, 0.1, 26.0), -0.3),
                (_, "head") => ([280, 280], camera([0.0, 1.72, 0.0], 1.75, 0.21, 26.0), -0.3),
                // solo.2.30.hat.tophat+dye.gold: whoever won, 2.3 metres high with their hat.
                (_, "solo") => ([1440, 810], camera([0.0; 3], 1.0, 0.0, 26.0), Solo::stands() - PI),
                _ => ([460, 460], camera([0.0, 1.0, 0.0], 6.4, 0.32, 26.0), -0.5),
            };
            match group {
                "body" => dress.body = people().body(id)?,
                "dye" => dress.paint = *people().paint(id)?,
                "robot" | "head" | "emote" | "solo" => {}
                "fx" => {
                    dress.effect = Some(ig_render::effect(id)?);
                    dress.gear[0] = Some(Gear { item: wardrobe().find("hat.cap")?, tint: None, festive: false });
                }
                _ => dress.gear[worn?] = Some(Gear { item: wardrobe().find(id)?, tint: None, festive: false }),
            }
            // robot.hat.crown+face.visor+dye.koi: everything at once.
            let all_of = id.split_once('.').filter(|_| matches!(group, "robot" | "head" | "solo")).map_or("", |i| i.1);
            let all_of = if group == "solo" { all_of.get(5..)? } else { all_of };
            for more in all_of.split('+').filter(|m| !m.is_empty()) {
                match more.split('.').next()? {
                    "body" => dress.body = people().body(more)?,
                    "dye" => dress.paint = *people().paint(more)?,
                    "gun" => dress.gun.finish = all().finish(more)?,
                    "skin" => dress.paint = Paint::plain([0.8, 0.1, 0.1]),
                    g => {
                        let at = ["hat", "face", "back"].iter().position(|w| *w == g)?;
                        dress.gear[at] = Some(Gear { item: wardrobe().find(more)?, tint: None, festive: false });
                    }
                }
            }
            let who = who.insert(Figure::new(&dress, 0.0, false));
            who.close = true;
            let armed = !thing && !matches!(group, "head" | "dye");
            who.hero((group == "solo").then(|| people().hero.still));
            for _ in 0..if thing { 24 } else { 120 } {
                who.stand([0.0; 3], PI + turn, armed, false, 1.0 / 60.0);
            }
            // emote.wave@0.42: so far into it.
            if let Some((kind, far)) = id.split_once('@').filter(|_| group == "emote") {
                let which = people().taunt(kind);
                who.strike(which, people().taunt_lasts(which) * far.parse::<f32>().ok()?);
                who.stand([0.0; 3], PI + turn, armed, false, 0.0);
            }
            Some((size, camera, Subject::Robot { who, body: !thing }))
        }
    }
}

/// Kept for good: this program ends soon.
fn known(id: &str) -> Option<&'static str> {
    Some(Box::leak(id.into()))
}

/// What the pictures in the shop wear: #c3ccda.
const COLOR: [f32; 3] = [0.546, 0.604, 0.701];

fn main() -> Result<(), Fail> {
    let mut words = std::env::args().skip(1);
    let folder = PathBuf::from(words.next().ok_or("where to?")?);
    ig_render::read_with(read);
    let gpu = Gpu::headless()?;
    let assets = Assets {
        env: Pack::read(&read("env.pack")?)?,
        body: Pack::read(&read("character.pack")?)?,
        gun: Pack::read(&read("railgun.pack")?)?,
    };
    let mut renderer = Renderer::new(&gpu, aim_gpu::ENCODED, &assets, Quality::HIGH);
    for id in words {
        let mut who = None;
        let Some((size, camera, what)) = exhibit(&id, &mut who) else {
            eprintln!("{id}: nothing of that name");
            continue;
        };
        let target = Target::new(&gpu, size[0], size[1]);
        let at = [0.0, 0.0, size[0] as f32, size[1] as f32];
        let shown = [Exhibit { at, within: at, camera, what }];
        for _ in 0..500 {
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            // Light needs something dark behind it.
            clear(
                &mut encoder,
                &target,
                if id.starts_with("fx.") { wgpu::Color::BLACK } else { wgpu::Color::TRANSPARENT },
            );
            let time = FRAC_PI_2;
            let here = match (&shown[0].what, id.strip_prefix("solo.")) {
                (Subject::Robot { who, .. }, Some(rest)) => {
                    let now = Solo { who, top: rest[..4].parse()?, down: 0.0, far: 1.0 };
                    renderer.solo(&gpu, &mut encoder, &target.encoded, target.size, &now, (time, false))
                }
                _ => renderer.show(&gpu, &mut encoder, &target.encoded, target.size, &shown, (time, false)),
            };
            gpu.queue.submit([encoder.finish()]);
            if here {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        gpu.check()?;
        target.save_png(&gpu, &folder.join(format!("{id}.png")))?;
    }
    Ok(())
}

fn clear(encoder: &mut wgpu::CommandEncoder, target: &Target, color: wgpu::Color) {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &target.encoded,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(color), store: wgpu::StoreOp::Store },
        })],
        ..Default::default()
    });
}
