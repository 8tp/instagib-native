//! A picture out of a match that nobody plays, to look at what people wear there:
//!
//!   cargo run -p ig-render --example scene -- out.png map=causeway at=x,y,z,yaw,pitch \
//!       hands=gun.dragon people=gun.fork+hat.crown,dye.koi+back.cape.royal far=4 shot=0.05 low
//!
//! `outline=2.5`: everybody has a line around them, so many pixels wide.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use aim_gpu::{Gpu, Target};
use ig_pack::Pack;
use ig_render::{
    Assets, Beam, Dress, Figure, Gear, GunLook, Hands, Now, Outline, Owner, Paper, Quality, Renderer, Scene, Trigger,
    View, all, carried, people, placed, wardrobe,
};

type Fail = Box<dyn std::error::Error>;

fn read(name: &str) -> Result<Vec<u8>, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    std::fs::read(root.join(name)).map_err(|e| format!("{name}: {e}"))
}

fn main() -> Result<(), Fail> {
    let mut words = std::env::args().skip(1);
    let to = PathBuf::from(words.next().ok_or("where to?")?);
    let said: HashMap<String, String> =
        words.map(|w| w.split_once('=').map_or((w.clone(), String::new()), |(k, v)| (k.into(), v.into()))).collect();
    let said = |name: &str, otherwise: &str| said.get(name).cloned().unwrap_or_else(|| otherwise.into());
    let numbers = |text: String| text.split(',').filter_map(|v| v.parse::<f32>().ok()).collect::<Vec<_>>();
    ig_render::read_with(read);
    let gpu = Gpu::headless()?;
    let assets = Assets {
        env: Pack::read(&read("env.pack")?)?,
        body: Pack::read(&read("character.pack")?)?,
        gun: Pack::read(&read("railgun.pack")?)?,
    };
    let quality = if std::env::args().any(|a| a == "low") { Quality::LOW } else { Quality::HIGH };
    let mut renderer = Renderer::new(&gpu, aim_gpu::ENCODED, &assets, quality);
    renderer.load(&gpu, &Pack::read(&read(&format!("maps/{}.map", said("map", "causeway")))?)?);

    let at = numbers(said("at", "0,0,0,0,0"));
    let [x, y, z, yaw, pitch] = std::array::from_fn(|i| at.get(i).copied().unwrap_or(0.0));
    let since_shot: f32 = said("shot", "9").parse()?;
    let far: f32 = said("far", "4").parse()?;
    let gun = |id: &str| GunLook { finish: all().finish(id).unwrap_or(0), ..GunLook::default() };
    let names = said("people", "");
    let names: Vec<&str> = names.split(',').filter(|p| !p.is_empty()).collect();
    let (sin, cos) = yaw.sin_cos();
    let turn: f32 = said("turn", "2.4").parse()?;
    let place = |i: usize| {
        let side = (i as f32 - (names.len() as f32 - 1.0) / 2.0) * 1.3;
        let feet = [x - sin * far + cos * side, y, z - cos * far - sin * side];
        Now { feet, yaw: yaw + turn, pitch: 0.0, floor: [0.0; 2] }
    };
    let figure = |(i, ids): (usize, &&str)| {
        let color = [[0.7, 0.3, 0.1], [0.1, 0.5, 0.7], [0.5, 0.6, 0.2]][i % 3];
        let mut dress = Dress::plain(color, [0.038, 0.381, 1.0]);
        for id in ids.split('+') {
            let gear = wardrobe().find(id).map(|item| Gear { item, tint: None, festive: false });
            match id.split('.').next().unwrap_or("") {
                "hat" => dress.gear[0] = gear,
                "face" => dress.gear[1] = gear,
                "back" => dress.gear[2] = gear,
                "body" => dress.body = people().body(id).unwrap_or(0),
                "fx" => dress.effect = ig_render::effect(id),
                "ks" => (dress.eyes, dress.gun.streak) = (ig_render::in_eyes(id), 12),
                "trail" => dress.trail = Some([0.55, 0.054, 0.023]),
                "dye" => dress.paint = people().paint(id).copied().unwrap_or(dress.paint),
                "gun" => dress.gun.finish = gun(id).finish,
                _ => {}
            }
        }
        let mut figure = Figure::new(&dress, i as f32 * 0.17, false);
        // emote.wave.embers: a taunt and the effect it has.
        if let Some(id) = ids.split('+').find(|id| id.starts_with("emote.")) {
            let (taunt, effect) = id[6..].split_once('.').unwrap_or((&id[6..], ""));
            figure.taunt(Some(people().taunt(&format!("emote.{taunt}"))), 0.0);
            figure.taunt_with(ig_render::effect(&format!("fx.{effect}")), 6.0);
        }
        figure.since_shot = since_shot;
        figure
    };
    let mut figures: Vec<Figure> = names.iter().enumerate().map(figure).collect();
    let hands = said("hands", "");
    // own=body.chunk+dye.koi: whose arms they are.
    let bare = placed([0.426, -0.406, -0.48], [0.035, 0.075, 0.0], 0.8);
    let owner = said("own", "");
    let owner = (!owner.is_empty()).then(|| Owner {
        dress: *figure((0, &owner.as_str())).dress(),
        quiet: 0.0,
        air: 0.0,
        swing: 0.0,
    });
    let charge = (since_shot / 1.2).min(1.0);
    let hands = (!hands.is_empty()).then(|| Hands {
        place: if owner.is_some() { carried(&bare, &bare) } else { bare },
        trigger: Trigger { charge, since_shot, since_ready: 99.0, cooldown: 1.2 },
        flare: if since_shot < 0.1 { 1.0 - since_shot * 8.0 } else { 0.0 },
        flare_turn: 0.7,
        gun: gun(&hands),
        owner,
    });
    let rail = all().rail(&said("rail", "rail.crimson"));
    let beams: Vec<Beam> = rail
        .filter(|_| since_shot < 1.0)
        .map(|look| Beam {
            from: [x + cos * 0.2, y + 1.5, z],
            to: [x - sin * 40.0 + cos * 3.0, y + 3.0, z - cos * 40.0],
            age: since_shot,
            look,
            ours: true,
            life: Beam::lasts(true, false),
            seed: 0.4,
        })
        .into_iter()
        .collect();
    if let Ok(width) = said("outline", "").parse() {
        renderer.outline = Some(Outline { color: [1.0, 0.03, 0.5], width });
        figures.iter_mut().for_each(|f| f.outlined = true);
    }
    let size = numbers(said("size", "1440,810"));
    let target = Target::new(&gpu, size[0] as u32, size[1] as u32);
    let steps: usize = said("steps", "30").parse()?;
    // Everybody runs to the right, so many metres a second, and is in front of us at the end.
    let speed: f32 = said("speed", "0").parse()?;
    for i in 0..steps {
        for (n, f) in figures.iter_mut().enumerate() {
            let mut now = place(n);
            let back = (steps - 1 - i) as f32 / 60.0 * speed;
            now.feet = [now.feet[0] - cos * back, now.feet[1], now.feet[2] + sin * back];
            f.step(&now, [x, y + 1.62, z], false, 1.0 / 60.0);
        }
        let scene = Scene {
            view: View { eye: [x, y + 1.62, z], yaw, pitch, fov: 1.27 },
            time: 3.0 + i as f32 / 60.0,
            people: &figures,
            hands,
            beams: &beams,
            wrecks: &[],
            paper: &Paper::default(),
            lamp: None,
        };
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        renderer.draw(&gpu, &mut encoder, &target.encoded, target.size, &scene, None);
        gpu.queue.submit([encoder.finish()]);
    }
    gpu.check()?;
    target.save_png(&gpu, &to)?;
    Ok(())
}
