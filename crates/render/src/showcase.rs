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
use crate::make::{DEPTH, Kind, LIGHT, Pipe, Slot, group, layout, shader, target, uniform};
use crate::math::Mat4;
use crate::moments::{Played, Stagehand};
use crate::rails::{Beam, Rails};
use crate::scene::{COMMON, Renderer};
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

struct Screen {
    size: (u32, u32),
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    light: wgpu::TextureView,
    group: wgpu::BindGroup,
}

/// What takes long to make, and is made on the thread that fetches.
struct Tools {
    layout: wgpu::BindGroupLayout,
    over: wgpu::RenderPipeline,
    /// What a robot throws on the ground that the page has drawn.
    shade: wgpu::RenderPipeline,
}

pub(crate) struct Showcase {
    tools: Shelf<Tools>,
    /// For what is played. It is asked for with the first page, before one plays anything.
    hand: Shelf<Box<Stagehand>>,
    /// As many as there were on a page at once.
    stands: Vec<Stand>,
    guns: GunBatch,
    screen: Option<Screen>,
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
            over: over(gpu, &layout, format),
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

impl Showcase {
    fn new(gpu: &Gpu, r: &Renderer) -> Showcase {
        let guns = r.guns.batch(gpu, MOST_SHOWN);
        Showcase { tools: Shelf::new(1), hand: Shelf::new(1), stands: Vec::new(), guns, screen: None }
    }

    /// Nothing yet without the tools.
    fn fit(&mut self, gpu: &Gpu, size: (u32, u32), samples: u32) {
        let Some(tools) = self.tools.get(0).filter(|_| self.screen.as_ref().is_none_or(|s| s.size != size)) else {
            return;
        };
        // Only the finished picture is kept in memory: the samples never leave the card's own.
        let light = target(gpu, "page", size, LIGHT, 1);
        let once = |format| {
            let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TRANSIENT_ATTACHMENT;
            let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("page samples"),
                size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            texture.create_view(&Default::default())
        };
        let color = if samples > 1 { once(LIGHT) } else { light.clone() };
        let group = group(gpu, "page", &tools.layout, &[wgpu::BindingResource::TextureView(&light)]);
        self.screen = Some(Screen { size, color, depth: once(DEPTH), light, group });
    }
}

fn over(gpu: &Gpu, read: &wgpu::BindGroupLayout, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let code = shader(gpu, "page", &[include_str!("shaders/page.wgsl")]);
    let layout = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("page"),
        bind_group_layouts: &[Some(read)],
        immediate_size: 0,
    });
    gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("page"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &code,
            entry_point: Some("vertex"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &code,
            entry_point: Some("fragment"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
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
        let (samples, frame) = (self.quality().samples, &self.frame.layout);
        if case.tools.sort() {
            // What is needed at once goes before it.
            let seed = self.moments.for_pages();
            let (gpu, frame) = (gpu.clone(), frame.clone());
            case.hand.want(0, &self.porter, move || Ok(Box::new(Stagehand::new(&gpu, &frame, samples, seed))));
        }
        case.hand.sort();
        while case.stands.len() < exhibits.len() {
            let stand = Stand::new(gpu, self);
            case.stands.push(stand);
        }
        let mut all_here = self.guns.sort() & self.figures.sort();
        case.fit(gpu, size, self.quality().samples);
        case.guns.clear();
        let mut guns = [None; MOST_SHOWN];
        let mut held = 0;
        for (i, e) in exhibits.iter().enumerate() {
            let stand = &mut case.stands[i];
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
                all_here &= case.hand.get_mut(0).is_some_and(|hand| hand.set(gpu, &self.porter, now));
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
                case.guns.add(shape, now);
                guns[i] = Some((held, near));
                held += 1;
            }
            stand.sparks.write(gpu);
            stand.extras.write(gpu);
        }
        case.guns.write(gpu);

        let Some((screen, tools)) = case.screen.as_ref().zip(case.tools.get(0)) else { return false };
        let several = self.quality().samples > 1;
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("on a page"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &screen.color,
                    depth_slice: None,
                    resolve_target: several.then_some(&screen.light),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: if several { wgpu::StoreOp::Discard } else { wgpu::StoreOp::Store },
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &screen.depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            for (i, e) in exhibits.iter().enumerate() {
                let Some([x, y, w, h]) = pixels(e.within, size) else { continue };
                // Each has a part of the depth to itself, so none reaches into another.
                let share = |i: usize| i as f32 / MOST_SHOWN as f32;
                pass.set_viewport(e.at[0], e.at[1], e.at[2], e.at[3], share(i), share(i + 1));
                pass.set_scissor_rect(x, y, w, h);
                let stand = &case.stands[i];
                pass.set_bind_group(0, &stand.group, &[]);
                let played = matches!(e.what, Subject::Played(_));
                let hand = case.hand.get(0).filter(|_| played);
                if played || matches!(e.what, Subject::Robot { body: true, .. }) {
                    pass.set_pipeline(&tools.shade);
                    pass.draw(0..6, 0..1);
                }
                if let Some(hand) = hand {
                    hand.draw_solid(&mut pass);
                }
                stand.robot.draw(&self.figures, &mut pass, false);
                if let Some(hand) = hand {
                    hand.draw_dying(&mut pass);
                }
                if let Some((which, near)) = guns[i] {
                    case.guns.draw_near(&self.guns, &mut pass, which, near);
                }
                stand.extras.draw(&self.guns, &mut pass);
                stand.clouds.draw(&self.cloud_kit, &mut pass);
                stand.sparks.draw(&self.guns, &mut pass, true);
                stand.rails.draw(&self.rail_kit, &mut pass);
                stand.sparks.draw(&self.guns, &mut pass, false);
                if let Some(hand) = hand {
                    hand.draw_light(&mut pass);
                }
            }
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("page"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: to,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&tools.over);
        pass.set_bind_group(0, &screen.group, &[]);
        let all = exhibits.iter().filter_map(|e| pixels(e.within, size));
        if let Some([x0, y0, x1, y1]) = all
            .map(|[x, y, w, h]| [x, y, x + w, y + h])
            .reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
        {
            pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
            pass.draw(0..3, 0..1);
        }
        all_here && self.guns.sort() & self.figures.sort()
    }
}
