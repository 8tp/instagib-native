//! A sheet of kills and of people coming back, five in a row, from where the web game's own sheet
//! (`/fxlab`) looks at them:
//!
//!   cargo run -p instagib --example moments -- <picture> <seconds after> [pulse nova spawn.rift …]
//!     [hs] [calm] [low] [less] [grade3] [far20] [side] [near] [map-reactor] [at1.5,0,3]

use std::path::PathBuf;

use aim_gpu::{Gpu, Target};
use ig_render::{Clips, Dress, Fallen, Figure, Quality, Renderer, Scene, View};
use instagib::fx::{Finisher, Fx, Levels, Much, Shot, Shows, Spawn};
use instagib::show::Parting;
use instagib::world::World;

type Fail = Box<dyn std::error::Error>;

fn main() -> Result<(), Fail> {
    let mut words = std::env::args().skip(1);
    let to = PathBuf::from(words.next().ok_or("where to?")?);
    let after: f32 = words.next().ok_or("how long after it?")?.parse()?;
    let words: Vec<String> = words.collect();
    let has = |w: &str| words.iter().any(|v| v == w);
    let number = |w: &str| words.iter().find_map(|v| v.strip_prefix(w)?.parse::<f32>().ok());
    let known = |w: &&String| w.contains("spawn.") || w.contains("parting.") || Finisher::of(w).id() == **w;
    let all: Vec<String> = match words.iter().filter(known) {
        some if some.clone().next().is_some() => some.cloned().collect(),
        _ => ig_items::all().in_slot(ig_items::Slot::Finisher).map(|i| i.id.clone()).collect(),
    };
    // "at-12.5,0,3" and "map-reactor": where.
    let map = words.iter().find_map(|w| w.strip_prefix("map-")).unwrap_or("nuketown");
    let at = words.iter().find_map(|w| w.strip_prefix("at")).unwrap_or("0.6,0,12");
    let mut at = at.split(',').filter_map(|v| v.parse().ok());
    let feet: [f32; 3] = std::array::from_fn(|_| at.next().unwrap_or(0.0));
    let much = Much { calm: has("calm"), fine: !has("low") };

    ig_render::read_with(instagib::world::read);
    let gpu = Gpu::headless()?;
    let assets = instagib::picture::assets()?;
    let clips = Clips::new(&assets.body);
    let quality = Quality { calm: much.calm, ..if much.fine { Quality::HIGH } else { Quality::LOW } };
    let mut renderer = Renderer::new(&gpu, aim_gpu::ENCODED, &assets, quality);
    let world = World::load(map)?;
    renderer.load(&gpu, &world.map);

    let dist = number("far").unwrap_or(4.6);
    // As the web's sheet has it: a little from the side.
    let (x, high) = if has("side") { (dist, 1.3) } else { (dist * 0.28, 1.65) };
    let z = if has("side") { 0.4 } else { dist };
    let eye = [feet[0] + x, high, feet[2] + z];
    let way = [feet[0] - eye[0], 1.0 - eye[1], feet[2] - eye[2]];
    let view =
        View { eye, yaw: (-way[0]).atan2(-way[2]), pitch: way[1].atan2(way[0].hypot(way[2])), fov: 70f32.to_radians() };
    let size = (number("wide").unwrap_or(384.0) as u32, number("high").unwrap_or(300.0) as u32);
    let (cols, row) = ((number("cols").unwrap_or(5.0) as usize).min(all.len()), size.0 as usize * 4);
    let mut sheet = vec![0u8; all.len().div_ceil(cols) * cols * row * size.1 as usize];
    for (i, id) in all.iter().enumerate() {
        let skins = &assets.body.head.skins;
        let color = instagib::show::linear(&skins[i % skins.len()]);
        let dress = Dress::plain(color, [0.038, 0.381, 1.0]);
        let mut who = Figure::new(&dress, 0.0, !much.fine);
        (0..30).for_each(|_| who.stand(feet, 0.4, false, false, 1.0 / 60.0));
        let mut fx = Fx::new(much);
        fx.levels(Levels { kills: if has("less") { 0.5 } else { 1.0 }, ..Levels::default() });
        let dt = 1.0 / 120.0;
        fx.step(&world, &clips, eye, much, 0.0);
        let coming = id.starts_with("spawn.");
        let parting = id.starts_with("parting.");
        if parting {
            let over = &mut fx.moments_mut().over;
            over.parting = Some((Parting::of(id) as u8, after));
            over.color = [1.0, 0.0, 0.667];
            (over.calm, over.low, over.ready) = (has("calm"), has("low"), !0);
            over.gone = number("gone").unwrap_or(0.0);
            over.fly = number("fly").unwrap_or(0.0);
            over.light = number("light").unwrap_or(1.0);
            over.roll = number("roll").unwrap_or(0.0);
            over.us = has("us");
        } else if coming {
            fx.came(Spawn::of(id), feet, has("near"));
        } else {
            if has("shot") {
                let (from, to) = ([feet[0] - 5.0, 1.25, feet[2] + 2.6], [feet[0] + 7.0, 0.5, feet[2] - 3.4]);
                let rail = instagib::show::plain_rail();
                fx.shot(&world, Shot { eye: from, muzzle: from, to, wall: false, ours: false, rail });
            }
            let body = Fallen { vel: [0.0; 3], ..who.fallen() };
            fx.killed_by(Finisher::of(id), body, color, has("hs"), Shows::All);
            fx.graded(number("grade").unwrap_or(0.0) as u8);
        }
        for _ in 0..if parting { 0 } else { (after / dt).round() as u32 } {
            fx.step(&world, &clips, eye, much, dt);
        }
        let people = if coming || parting { std::slice::from_ref(&who) } else { &[] };
        let target = Target::new(&gpu, size.0, size.1);
        for _ in 0..if parting { 60 } else { 3 } {
            if parting {
                // Its pictures are fetched beside the match.
                std::thread::sleep(std::time::Duration::from_millis(8));
            }
            renderer.moments.tell(&gpu, fx.moments());
            let scene = Scene {
                view,
                time: 1.0,
                people,
                hands: None,
                beams: fx.beams(),
                wrecks: fx.wrecks(),
                paper: fx.paper(),
                lamp: None,
            };
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            renderer.draw(&gpu, &mut encoder, &target.encoded, size, &scene, None);
            gpu.queue.submit([encoder.finish()]);
            gpu.check()?;
        }
        let first = i / cols * cols * row * size.1 as usize + i % cols * row;
        for (k, line) in target.read(&gpu)?.chunks_exact(row).enumerate() {
            sheet[first + k * cols * row..][..row].copy_from_slice(line);
        }
    }
    let rows = all.len().div_ceil(cols) as u32;
    aim_gpu::write_png(&to, (size.0 * cols as u32, size.1 * rows), &sheet)?;
    Ok(())
}
