//! What stands behind a page: robots, guns and shots, each in a place of its own, lit like the web
//! game's studio. All of them are drawn into one clear picture, which is then laid over the page.

use aim_gpu::Gpu;
use bytemuck::Zeroable;

use crate::cloud::draw::{Clouds, Eye};
use crate::driver::{Driver, GunNow, Trigger};
use crate::extras::Extras;
use crate::figure::{Dress, Figure};
use crate::figures::FigureBatch;
use crate::frame::{Camera, Frame, on_page, with};
use crate::guns::{Closeness, GunBatch, Sparks};
use crate::looks::{self, GunLook};
use crate::make::{Kind, Pipe, Slot, layout, shader, uniform};
use crate::math::Mat4;
use crate::moments::{Played, Stagehand};
use crate::rails::{Beam, Rails};
use crate::scene::{COMMON, Renderer};
use crate::sheet::{Sheet, overs};
use crate::stock::Shelf;
use crate::things::Thing;

/// More than any page shows.
pub const MOST_SHOWN: usize = 12;

pub struct Exhibit<'a> {
    /// Where its picture is, in pixels: left, top, wide, high. It may reach over the edge.
    pub at: [f32; 4],
    /// The part of the target it may draw on, like `at`.
    pub within: [f32; 4],
    pub camera: Camera,
    pub what: Subject<'a>,
}

#[derive(Clone, Copy, Debug)]
pub enum Subject<'a> {
    Gun {
        place: Mat4,
        look: GunLook,
        trigger: Trigger,
    },
    Beam(Beam),
    /// Somebody, or only what they wear.
    Robot {
        who: &'a Figure,
        body: bool,
    },
    /// Somebody, and what happens to them. One at a time.
    Played(Played<'a>),
    Thing {
        place: Mat4,
        what: Thing<'a>,
    },
}

struct Stand {
    numbers: wgpu::Buffer,
    group: wgpu::BindGroup,
    driver: Driver,
    robot: FigureBatch,
    sparks: Sparks,
    extras: Extras,
    clouds: Clouds,
    rails: Rails,
}

/// What takes long to make, and is made on the thread that fetches.
pub(crate) struct Tools {
    pub layout: wgpu::BindGroupLayout,
    /// How what was drawn is laid over the rest: as on a page, and as a portrait.
    pub overs: [wgpu::RenderPipeline; 2],
    /// What a robot throws on the ground that the page has drawn.
    shade: wgpu::RenderPipeline,
}

pub(crate) struct Showcase {
    pub tools: Shelf<Tools>,
    /// For what is played. It is asked for with the first page, before one plays anything.
    pub hand: Shelf<Box<Stagehand>>,
    stands: Stands,
    pub sheet: Option<Sheet>,
}

/// Where everything stands that is drawn into one sheet.
pub(crate) struct Stands {
    /// As many as there were at once.
    all: Vec<Stand>,
    guns: GunBatch,
    /// Which of the guns each has, and from how near it is seen.
    held: [Option<(u32, Closeness)>; MOST_SHOWN],
}

/// Which pixels of a target of `size` a part of it has.
fn pixels(part: [f32; 4], size: (u32, u32)) -> Option<[u32; 4]> {
    let low = |v: f32, most: u32| v.round().clamp(0.0, most as f32) as u32;
    let (x0, y0) = (low(part[0], size.0), low(part[1], size.1));
    let (x1, y1) = (low(part[0] + part[2], size.0), low(part[1] + part[3], size.1));
    (x1 > x0 && y1 > y0).then(|| [x0, y0, x1 - x0, y1 - y0])
}

impl Tools {
    fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout, format: wgpu::TextureFormat, samples: u32) -> Tools {
        let layout = layout(gpu, "page", &[Slot::Texture]);
        let code = shader(gpu, "soft shadow", &[COMMON, include_str!("shaders/shade.wgsl")]);
        let (groups, entries, kind) = (&[frame], ["vertex", "fragment"], Kind::Cover);
        let (label, shader) = ("soft shadow", &code);
        Tools {
            overs: overs(gpu, &layout, format),
            shade: Pipe { gpu, label, groups, shader, entries, vertex: None, kind, samples, constants: &[] }.build(),
            layout,
        }
    }
}

impl Stand {
    fn new(gpu: &Gpu, r: &Renderer) -> Stand {
        let numbers = uniform(gpu, "on a page", &Frame::zeroed());
        Stand {
            group: r.stand(gpu, &numbers),
            numbers,
            driver: Driver::default(),
            // (Somebody is back while they still lie there in pieces.)
            robot: r.figures.batch(gpu, 3),
            sparks: Sparks::new(gpu, &r.guns, 8),
            extras: Extras::new(gpu, &r.guns, 1),
            clouds: r.cloud_kit.batch(gpu, 1),
            rails: r.rail_kit.batch(gpu, r.guns.numbers_layout()),
        }
    }
}

impl Stands {
    /// `most` of them hold a gun, or are one.
    pub fn new(gpu: &Gpu, r: &Renderer, most: usize) -> Stands {
        Stands { all: Vec::new(), guns: r.guns.batch(gpu, most), held: [None; MOST_SHOWN] }
    }
}

impl Showcase {
    fn new(gpu: &Gpu, r: &Renderer) -> Showcase {
        let stands = Stands::new(gpu, r, MOST_SHOWN);
        Showcase { tools: Shelf::new(1), hand: Shelf::new(1), stands, sheet: None }
    }

    /// True when there is a sheet: not without the tools.
    pub fn fit(&mut self, gpu: &Gpu, size: (u32, u32), samples: u32) -> bool {
        if let Some(tools) = self.tools.get(0).filter(|_| self.sheet.as_ref().is_none_or(|s| s.size != size)) {
            self.sheet = Some(Sheet::new(gpu, &tools.layout, size, samples));
        }
        self.sheet.is_some()
    }
}

impl Renderer {
    /// A page may show something soon.
    pub(crate) fn expect_pages(&mut self, gpu: &Gpu) {
        let case = Showcase::new(gpu, self);
        let case = self.showcase.insert(Box::new(case));
        let (gpu, frame, format) = (gpu.clone(), self.frame.layout.clone(), self.format);
        let samples = self.quality.samples;
        case.tools.want(0, &self.porter, move || Ok(Tools::new(&gpu, &frame, format, samples)));
    }

    /// Draws these over what `to` shows already, which takes encoded bytes. `time` in seconds, for
    /// what moves by itself. True when everything they wear is here.
    pub fn show(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        to: &wgpu::TextureView,
        size: (u32, u32),
        exhibits: &[Exhibit],
        (time, calm): (f32, bool),
    ) -> bool {
        let Some(mut case) = self.showcase.take() else { return false };
        let all_here = self.show_in(&mut case, gpu, encoder, to, size, exhibits, (time, calm));
        self.showcase = Some(case);
        all_here
    }

    #[expect(clippy::too_many_arguments, reason = "what `show` is given, and where it is drawn")]
    fn show_in(
        &mut self,
        case: &mut Showcase,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        to: &wgpu::TextureView,
        size: (u32, u32),
        exhibits: &[Exhibit],
        (time, calm): (f32, bool),
    ) -> bool {
        let exhibits = &exhibits[..exhibits.len().min(MOST_SHOWN)];
        if case.tools.sort() {
            // What is needed at once goes before it.
            self.want_hand(gpu, case);
        }
        case.hand.sort();
        case.fit(gpu, size, self.quality().samples);
        let all_here =
            self.place(gpu, &mut case.stands, case.hand.get_mut(0).map(|hand| &mut **hand), exhibits, (time, calm));

        let Some((sheet, tools)) = case.sheet.as_ref().zip(case.tools.get(0)) else { return false };
        let mut pass = sheet.begin(encoder);
        self.draw_placed(
            &mut pass,
            &case.stands,
            (case.hand.get(0).map(|hand| &**hand), Some(&tools.shade)),
            exhibits,
            size,
        );
        drop(pass);
        let all = exhibits.iter().filter_map(|e| pixels(e.within, size));
        if let Some([x0, y0, x1, y1]) = all
            .map(|[x, y, w, h]| [x, y, x + w, y + h])
            .reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
        {
            sheet.lay(encoder, to, wgpu::LoadOp::Load, &tools.overs[0], [x0, y0, x1 - x0, y1 - y0]);
        }
        all_here
    }

    pub(crate) fn want_hand(&self, gpu: &Gpu, case: &mut Showcase) {
        let (samples, seed) = (self.quality().samples, self.moments.for_pages());
        let (gpu, frame) = (gpu.clone(), self.frame.layout.clone());
        case.hand.want(0, &self.porter, move || Ok(Box::new(Stagehand::new(&gpu, &frame, samples, seed))));
    }

    /// Everything takes its place, to be drawn by [`Renderer::draw_placed`]. True when all they wear is here.
    pub(crate) fn place(
        &mut self,
        gpu: &Gpu,
        stands: &mut Stands,
        mut hand: Option<&mut Stagehand>,
        exhibits: &[Exhibit],
        (time, calm): (f32, bool),
    ) -> bool {
        while stands.all.len() < exhibits.len() {
            stands.all.push(Stand::new(gpu, self));
        }
        let mut all_here = self.guns.sort() & self.figures.sort();
        stands.guns.clear();
        stands.held = [None; MOST_SHOWN];
        let mut held = 0;
        for (i, e) in exhibits.iter().enumerate() {
            let stand = &mut stands.all[i];
            let mut frame = on_page(&looks::all().studio, &e.camera, [e.at[2], e.at[3]], self.studio, (time, calm));
            if let Subject::Played(now) = &e.what {
                frame.pulse_at = now.paper.pulses.map(|p| with(p.at, p.reach));
                frame.pulse = now.paper.pulses.map(|p| with(p.color, 0.0));
            }
            gpu.queue.write_buffer(&stand.numbers, 0, bytemuck::bytes_of(&frame));
            stand.sparks.clear();
            stand.extras.clear();
            stand.clouds.clear();
            stand.robot.clear();
            let beams = match &e.what {
                Subject::Beam(beam) => std::slice::from_ref(beam),
                Subject::Played(now) => now.beams,
                _ => &[],
            };
            stand.rails.set(gpu, &self.rail_kit, beams, e.at[3], (calm, [1.0; 2]));
            if let Subject::Played(now) = &e.what {
                // Until it is there they stand in the page without what is around them.
                all_here &= hand.as_deref_mut().is_some_and(|hand| hand.set(gpu, &self.porter, now));
                for w in now.wrecks {
                    stand.robot.add_wreck(gpu, &mut self.figures, &self.porter, w);
                }
            }
            let gun = match &e.what {
                Subject::Beam(_) => None,
                Subject::Thing { place, what } => {
                    stand.robot.add_thing(gpu, &mut self.figures, &self.porter, what, place);
                    None
                }
                Subject::Gun { place, look, trigger } => {
                    let finish = looks::all().finishes.get(usize::from(look.finish));
                    let now = finish.map(|f| stand.driver.drive(*place, look, f, trigger, (time, calm, 1.0)));
                    now.map(|now| (*look, now, Closeness::Near))
                }
                Subject::Played(Played { who: None, .. }) => None,
                Subject::Robot { who, .. } | Subject::Played(Played { who: Some(who), .. }) => {
                    let body = &!matches!(e.what, Subject::Robot { body: false, .. });
                    stand.robot.add(gpu, &mut self.figures, &self.porter, who, *body);
                    stand.clouds.add(who, &Eye::of(&frame));
                    let Dress { gun, rail, .. } = who.dress();
                    let place = who.gun.filter(|_| *body);
                    let now = place.map(|p| GunNow::theirs(p, gun, *rail, who.since_shot, time, calm));
                    now.map(|now| (*gun, now, Closeness::Low))
                }
            };
            stand.robot.write(gpu);
            stand.clouds.write(gpu);
            if let Some((look, now, near)) = gun {
                let shape = self.guns.shape(gpu, &self.porter, look.finish);
                match near {
                    Closeness::Near => stand.extras.near(&self.guns, shape, &now, &look, time, calm),
                    Closeness::Low => stand.extras.theirs(&now, &look),
                }
                stand.sparks.add(&self.guns, shape, &now, near, 1.0 / frame.right[3], calm);
                stands.guns.add(shape, now);
                stands.held[i] = Some((held, near));
                held += 1;
            }
            stand.sparks.write(gpu);
            stand.extras.write(gpu);
        }
        stands.guns.write(gpu);
        all_here && self.guns.settled() && self.figures.settled()
    }

    /// `shade`: with what they throw on the ground.
    pub(crate) fn draw_placed(
        &self,
        pass: &mut wgpu::RenderPass,
        stands: &Stands,
        (hand, shade): (Option<&Stagehand>, Option<&wgpu::RenderPipeline>),
        exhibits: &[Exhibit],
        size: (u32, u32),
    ) {
        for (i, e) in exhibits.iter().enumerate() {
            let Some([x, y, w, h]) = pixels(e.within, size) else { continue };
            // Each has a part of the depth to itself, so none reaches into another.
            let share = |i: usize| i as f32 / MOST_SHOWN as f32;
            pass.set_viewport(e.at[0], e.at[1], e.at[2], e.at[3], share(i), share(i + 1));
            pass.set_scissor_rect(x, y, w, h);
            let stand = &stands.all[i];
            pass.set_bind_group(0, &stand.group, &[]);
            let played = matches!(e.what, Subject::Played(_));
            let hand = hand.filter(|_| played);
            if let Some(shade) = shade.filter(|_| played || matches!(e.what, Subject::Robot { body: true, .. })) {
                pass.set_pipeline(shade);
                pass.draw(0..6, 0..1);
            }
            if let Some(hand) = hand {
                hand.draw_solid(pass);
            }
            stand.robot.draw(&self.figures, pass, false);
            if let Some(hand) = hand {
                hand.draw_dying(pass);
            }
            if let Some((which, near)) = stands.held[i] {
                stands.guns.draw_near(&self.guns, pass, which, near);
            }
            stand.extras.draw(&self.guns, pass);
            stand.clouds.draw(&self.cloud_kit, pass);
            stand.sparks.draw(&self.guns, pass, true);
            stand.rails.draw(&self.rail_kit, pass);
            stand.sparks.draw(&self.guns, pass, false);
            if let Some(hand) = hand {
                hand.draw_light(pass);
            }
        }
    }
}
