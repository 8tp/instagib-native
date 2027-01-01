//! A picture of the lot, to look at beside the web's:
//!
//!   cargo run -p ig-plaza --features world --example lot -- out.png at=x,y,z,yaw,pitch size=1440,810 low
//!
//! `scene=file` has what the server would have said: {"cars": {"type": "hub-cars", ...}, ...}; `sec` how
//! long it has gone on, `after` the same again, but said only then, from another file. `shots=a,b,c`: a
//! picture after each of these seconds, as `out-a.png` and so on. `people=a,x,z,b,x,z`: who stands where.
//! `folk=sec`: with the robots who live there, as they are at that second of the clock everybody shares;
//! `poses=trade,even`: two who stand there like this, with the one before in their bones from `was=`;
//! `near=x,z`: where we stand for them, if it is not where the picture is taken from.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use aim_gpu::{Gpu, Target};
use ig_items::{Loadout, Slot};
use ig_pack::{Map, Pack};
use ig_plaza::Plaza;
use ig_plaza::inside::{Happened, Inside};
use ig_plaza::pose::Pose;
use ig_plaza::seam::{Body, Drawn, Frame, Left, Other};
use ig_plaza::view::Shot;
use ig_plaza::wire::Heard;
use ig_plaza::world::World;
use ig_render::{Assets, Dress, Gear, GunLook, Paint, Paper, Quality, Renderer, Scene, View};
use ig_sim::Arena;

type Fail = Box<dyn std::error::Error>;
const DT: f64 = 1.0 / 60.0;

fn read(name: &str) -> Result<Vec<u8>, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    std::fs::read(root.join(name)).map_err(|e| format!("{name}: {e}"))
}

/// About as the game dresses people: `people::worn`.
fn dress(looks: &Loadout, _name: &str, plain: [f32; 3]) -> Dress {
    let (all, people, wardrobe) = (ig_render::all(), ig_render::people(), ig_render::wardrobe());
    // A free colour is as good as the one that comes with the name.
    let hex = looks.get(Slot::Dye).and_then(|d| ig_items::item(&d.id)?.look.get("hex")?.as_str());
    let free = hex.and_then(aim_ui::prelude::Color::parse).map_or(plain, |c| [c.r, c.g, c.b]);
    let gear = |slot| Some(Gear { item: wardrobe.find(&looks.get(slot)?.id)?, tint: None, festive: false });
    Dress {
        body: people.body(looks.id(Slot::Body)).unwrap_or(0),
        paint: people.paint(looks.id(Slot::Dye)).copied().unwrap_or_else(|| Paint::plain(free)),
        gear: [Slot::Hat, Slot::Face, Slot::Back].map(gear),
        gun: GunLook { finish: all.finish(looks.id(Slot::Finish)).unwrap_or(0), ..GunLook::default() },
        ..Dress::plain(plain, all.rail(looks.id(Slot::Beam)).map_or([0.2, 0.9, 1.0], |r| r.glow))
    }
}

fn hear(inside: &mut Inside, file: &str) -> Result<(), Fail> {
    let all: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(&std::fs::read(file)?)?;
    for message in all.values() {
        let Some(heard) = Heard::read(message["type"].as_str().unwrap_or_default(), message) else { continue };
        // (What becomes news needs the pages to go on.) All of a battle is told at once here: who has won,
        // too, which would be the end of it.
        match heard {
            Heard::Battles { battles, .. } => {
                inside.battle.seen.extend(battles.into_iter().map(|b| (b.id, b)));
                continue;
            }
            Heard::Sold(sold) => {
                let seller = inside.cars.cars.get(&sold.place).map(|c| c.who.clone());
                inside.happened.push(Happened::Sold { sold, seller });
                continue;
            }
            _ => {}
        }
        let taken = inside.talk.hear(&heard)
            || inside.battle.hear(&heard)
            || inside.corner.hear(&heard)
            || inside.cars.hear(&heard);
        if !taken {
            inside.here.hear(&heard);
        }
    }
    Ok(())
}

fn main() -> Result<(), Fail> {
    let mut words = std::env::args().skip(1);
    let to = PathBuf::from(words.next().ok_or("where to?")?);
    let said: HashMap<String, String> =
        words.map(|w| w.split_once('=').map_or((w.clone(), String::new()), |(k, v)| (k.into(), v.into()))).collect();
    let numbers = |name: &str, otherwise: &str| {
        let text = said.get(name).map_or(otherwise, String::as_str);
        text.split(',').filter_map(|v| v.parse::<f64>().ok()).collect::<Vec<_>>()
    };
    ig_render::read_with(read);
    let gpu = Gpu::headless()?;
    let assets = Assets {
        env: Pack::read(&read("env.pack")?)?,
        body: Pack::read(&read("character.pack")?)?,
        gun: Pack::read(&read("railgun.pack")?)?,
    };
    let (low, shut) = (said.contains_key("low"), said.contains_key("shut"));
    let mut renderer = Renderer::new(&gpu, aim_gpu::ENCODED, &assets, if low { Quality::LOW } else { Quality::HIGH });
    renderer.load(&gpu, &Pack::read(&read("maps/plaza.map")?)?);
    let at = numbers("at", "-26,1.62,40,-0.3,0.05");
    let [x, y, z, yaw, pitch] = std::array::from_fn(|i| at.get(i).copied().unwrap_or(0.0));
    let size = numbers("size", "1440,810");
    let target = Target::new(&gpu, size[0] as u32, size[1] as u32);
    let fov = numbers("fov", "73")[0];
    let plaza = Plaza::default();
    let arena: Arena = Pack::<Map>::read(&read("maps/plaza.map")?)?.head.arena();
    plaza.arrive(&arena, "me");
    if let Some(file) = said.get("scene") {
        hear(&mut plaza.inside(), file)?;
    }
    plaza.inside().hall = Some(!shut);
    let words: Vec<&str> = said.get("people").map_or(Vec::new(), |w| w.split(',').collect());
    let at = |w: &str| w.parse().unwrap_or(0.0);
    let feet: Vec<(&str, [f64; 3])> = words.as_chunks().0.iter().map(|[id, x, z]| (*id, [at(x), 0.0, at(z)])).collect();
    let others: Vec<Other> = feet.iter().map(|(id, feet)| Other { id, feet: *feet, yaw: 0.0, pitch: 0.0 }).collect();
    let body = |o: &Other| Body { feet: o.feet, yaw: 0.0, pitch: 0.0, pose: None, plate: false, shown: true };
    let mut drawn = Drawn {
        shot: Shot { at: [x, y, z], yaw, pitch, fov },
        others: others.iter().map(body).collect(),
        ..Drawn::default()
    };
    let folk = said.get("folk").map(|s| at(s));
    let near = numbers("near", "");
    let ours = match near[..] {
        [x, z] => [x, 0.0, z],
        _ => [x, y - 1.62, z],
    };
    let pose_of = |name: &str| Pose::ALL.into_iter().find(|p| p.name() == name);
    let named = |key: &str| said.get(key).map_or(Vec::new(), |w| w.split(',').map(pose_of).collect::<Vec<_>>());
    let (poses, were) = (named("poses"), named("was"));
    for i in 0..poses.len() {
        let looks = [("body.classic", "skin.jade"), ("body.chunk", "skin.amber")][i % 2];
        let looks = serde_json::json!({ "body": { "d": looks.0 }, "dye": { "d": looks.1 } });
        let feet = [[-0.47, 0.0, -5.0], [0.47, 0.0, -5.0]][i % 2];
        let yaw = [-1.0, 1.0][i % 2] * std::f64::consts::FRAC_PI_2;
        let body = Body { feet, yaw, pitch: 0.0, pose: None, plate: false, shown: true };
        drawn.left.push(Left {
            id: i.to_string(),
            name: i.to_string(),
            looks: serde_json::from_value(looks).ok(),
            body,
        });
    }
    let change = numbers("change", "0")[0];
    let mut world = World::new(read, dress);
    let mut shots = numbers("shots", "");
    let many = !shots.is_empty();
    if !many {
        shots = numbers("sec", "1");
    }
    let ends = shots.iter().copied().fold(0.0, f64::max);
    let (mut i, mut waits) = (0, 0);
    // It goes on once everything has been read.
    while f64::from(i) * DT <= ends || (!world.done() && waits < 400) {
        let sec = f64::from(i) * DT;
        if said.get("after").is_some_and(|_| i == 1)
            && let Some(file) = said.get("after")
        {
            hear(&mut plaza.inside(), file)?;
        }
        let moves = world.done();
        let frame = Frame {
            dt: if moves { DT } else { 0.0 },
            now: 10.0 + sec,
            clock: folk.map_or(1e9, |s| s * 1000.0) + sec * 1000.0,
            feet: ours,
            lag: 0.0,
            vel: [0.0; 3],
            yaw,
            pitch,
            fov,
            size: [size[0], size[1]],
            others: &others,
            playing: true,
            taunt: None,
            games: !shut,
            calm: !said.contains_key("film") && !said.contains_key("lively"),
            fine: !low,
        };
        if folk.is_some() {
            let shot = drawn.shot;
            plaza.frame(&frame, &mut drawn);
            // (Who is in the picture is asked with the one before, which is the same here.)
            drawn.shot = shot;
        }
        for (i, left) in drawn.left.iter_mut().enumerate() {
            let now = if sec >= change { &poses } else { &were };
            left.body.pose = now.get(i).copied().flatten().map(|p| (p, 0.0));
        }
        world.show((&gpu, &mut renderer), &plaza, &frame, &drawn, &[]);
        let view = View {
            eye: [x, y, z].map(|v| v as f32),
            yaw: yaw as f32,
            pitch: pitch as f32,
            fov: (fov as f32).to_radians(),
        };
        let paper = Paper::default();
        let time = frame.now as f32;
        let scene = Scene { view, time, people: &[], hands: None, beams: &[], wrecks: &[], paper: &paper, lamp: None };
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        renderer.draw(&gpu, &mut encoder, &target.encoded, target.size, &scene, None);
        gpu.queue.submit([encoder.finish()]);
        if moves {
            if many && shots.iter().any(|s| (s / DT).round() as i64 == i64::from(i)) {
                let name = format!("{}-{:.0}.png", to.with_extension("").display(), sec * 1000.0);
                target.save_png(&gpu, Path::new(&name))?;
            }
            i += 1;
        } else {
            waits += 1;
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    gpu.check()?;
    if !many {
        target.save_png(&gpu, &to)?;
    }
    Ok(())
}
