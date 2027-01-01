//! Nothing that is dead or flies about ever hides somebody who lives. For every finisher somebody is shot
//! right in front of an opponent, who is drawn in red and once more in blue: where the two pictures are the
//! same although the opponent stands there, they are covered.

use aim_gpu::{Gpu, Target};
use ig_render::{Clips, Dress, Fallen, Figure, Quality, Renderer, Scene, View};
use instagib::fx::{Finisher, Fx, Much, Shows};
use instagib::world::World;

const SIZE: (u32, u32) = (320, 320);
/// On open ground in Nuketown.
const FEET: [f32; 3] = [0.6, 0.0, 12.0];
const DT: f32 = 1.0 / 120.0;

struct Stage {
    gpu: Gpu,
    renderer: Renderer,
    target: Target,
    view: View,
}

impl Stage {
    fn picture(&mut self, fx: &Fx, people: &[Figure]) -> Vec<u8> {
        self.renderer.moments.tell(&self.gpu, fx.moments());
        let (wrecks, paper, beams) = (fx.wrecks(), fx.paper(), fx.beams());
        let scene = Scene { view: self.view, time: 1.0, people, hands: None, beams, wrecks, paper, lamp: None };
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        self.renderer.draw(&self.gpu, &mut encoder, &self.target.encoded, SIZE, &scene, None);
        self.gpu.queue.submit([encoder.finish()]);
        self.target.read(&self.gpu).unwrap()
    }
}

/// How far each pixel of two pictures is apart.
fn apart(a: &[u8], b: &[u8]) -> Vec<u32> {
    let (a, b) = (a.as_chunks::<4>().0, b.as_chunks::<4>().0);
    a.iter().zip(b).map(|(a, b)| (0..3).map(|i| u32::from(a[i].abs_diff(b[i]))).sum()).collect()
}

fn standing(color: [f32; 3], far: f32) -> Figure {
    let mut who = Figure::new(&Dress::plain(color, [0.038, 0.381, 1.0]), 0.0, true);
    (0..30).for_each(|_| who.stand([FEET[0], FEET[1], FEET[2] - far], 0.0, false, false, 1.0 / 60.0));
    who
}

#[test]
fn nobody_is_hidden_by_somebody_who_was_shot() {
    ig_render::read_with(instagib::world::read);
    let gpu = Gpu::headless().expect("a graphics card");
    let assets = instagib::picture::assets().unwrap();
    let clips = Clips::new(&assets.body);
    let world = World::load("nuketown").unwrap();
    // Four samples, as most have it, and no glow: that spreads light over everybody.
    let quality = Quality { samples: 4, ..Quality::LOW };
    let mut renderer = Renderer::new(&gpu, aim_gpu::ENCODED, &assets, quality);
    renderer.load(&gpu, &world.map);
    let eye = [FEET[0], 1.55, FEET[2] + 2.2];
    let view = View { eye, yaw: 0.0, pitch: -0.12, fov: 75f32.to_radians() };
    let target = Target::new(&gpu, SIZE.0, SIZE.1);
    let mut stage = Stage { gpu, renderer, target, view };
    let much = Much { calm: false, fine: true };
    let nothing = Fx::new(much);
    let (red, blue) = (standing([0.8, 0.03, 0.02], 2.4), standing([0.02, 0.06, 0.8], 2.4));
    let (red, blue) = (std::slice::from_ref(&red), std::slice::from_ref(&blue));
    let bare = stage.picture(&nothing, &[]);
    let alone = [red, blue].map(|who| stage.picture(&nothing, who));
    let seen = apart(&alone[0], &alone[1]);
    let theirs: Vec<usize> = (0..seen.len()).filter(|i| seen[*i] > 60).collect();
    assert!(theirs.len() > 600, "{} pixels of them", theirs.len());

    let all = ig_items::all().in_slot(ig_items::Slot::Finisher);
    let mut wrong = Vec::new();
    for item in all {
        for head in [false, true] {
            let mut fx = Fx::new(much);
            fx.step(&world, &clips, eye, much, 0.0);
            let victim = standing([0.1, 0.5, 0.2], 0.0);
            fx.killed_by(
                Finisher::of(&item.id),
                Fallen { vel: [0.0; 3], ..victim.fallen() },
                [0.1, 0.5, 0.2],
                head,
                Shows::All,
            );
            let (mut steps, mut over) = (0, 0);
            // (The star of the hit itself is there for the first 0.08 s, for every finisher.)
            for age in [0.1f32, 0.25, 0.5, 0.8, 1.2, 1.7] {
                while (steps as f32) < age / DT {
                    fx.step(&world, &clips, eye, much, DT);
                    steps += 1;
                }
                let only = apart(&stage.picture(&fx, &[]), &bare);
                over = over.max(theirs.iter().filter(|i| only[**i] > 60).count());
                let [a, b] = [red, blue].map(|who| stage.picture(&fx, who));
                let now = apart(&a, &b);
                // Lightning is so bright for a moment that nothing has a colour: that is light, not a body.
                let glare = |i: usize| a[i * 4..][..3].iter().all(|c| *c > 200);
                let gone = theirs.iter().filter(|i| now[**i] * 4 < seen[**i] && !glare(**i)).count();
                if gone * 100 > theirs.len() {
                    wrong.push(format!("{} at {age} s: {gone} of {} pixels", item.id, theirs.len()));
                }
            }
            assert!(over * 8 > theirs.len(), "{} is not in front of them at all: {over}", item.id);
        }
    }
    assert!(wrong.is_empty(), "covered:\n{}", wrong.join("\n"));
}
