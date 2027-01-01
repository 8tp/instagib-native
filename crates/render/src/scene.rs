//! The whole picture.

use aim_gpu::Gpu;
use bytemuck::Zeroable;
use ig_pack::{Character, Env, Gun, Light, Map, Pack, Shading};
use wgpu::BindingResource::{Sampler, TextureView};

use crate::boards::Boards;
use crate::cloud::draw::{CloudKit, Clouds, Eye};
use crate::driver::GunNow;
use crate::extras::Extras;
use crate::figure::{Dress, Figure, Wreck};
use crate::figures::{FigureBatch, FigureKit, MOST};
use crate::frame::{Frame, MIRRORS, NEAR, axes, halves, in_hands, looking, with};
use crate::guns::{GunBatch, GunKit};
use crate::held::{Hands, Held};
use crate::make::{DEPTH, Ground, LIGHT, Setting, Slot, both, group, layout, target, uniform};
use crate::map::{MapModel, MapPipes};
use crate::math::{Mat4, V3, cross, dot, unit};
use crate::moments::{Graded, MomentsKit};
use crate::outline::{Outline, light_of};
use crate::paper::{Paper, Papers};
use crate::plaza::{Caster, Files, Others, Plaza, Town};
use crate::post::{Post, PostTargets};
use crate::program::Numbers;
use crate::rails::{Beam, RailKit, Rails};
use crate::showcase::Showcase;
use crate::still::StillKit;
use crate::stock::Porter;
use crate::world::{Detail, Life, WallLook, WorldKit};

pub const COMMON: &str = include_str!("shaders/common.wgsl");

/// Our gun has the nearest tenth of the depth to itself, so it never sticks in a wall.
const HANDS_FROM: f32 = 0.9;
/// How far up its own direction the sun stands, and how far ahead of us its box is.
const SUN_FAR: f32 = 80.0;
const SUN_AHEAD: f32 = 10.0;
/// What a new player's settings say.
const BLOOM: f32 = 0.8;

#[derive(Clone, Copy, Debug)]
pub struct View {
    pub eye: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    /// Up and down, in radians.
    pub fov: f32,
}

/// A light for the players alone, where they are to be looked at.
#[derive(Clone, Copy, Debug)]
pub struct Lamp {
    pub at: [f32; 3],
    pub to: [f32; 3],
    pub color: [f32; 3],
    /// From its middle to its edge, in radians.
    pub angle: f32,
}

pub struct Scene<'a> {
    pub view: View,
    /// Seconds, for what moves by itself.
    pub time: f32,
    pub people: &'a [Figure],
    pub hands: Option<Hands>,
    pub beams: &'a [Beam],
    /// Those who were just shot.
    pub wrecks: &'a [Wreck],
    pub paper: &'a Paper,
    pub lamp: Option<Lamp>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quality {
    pub samples: u32,
    /// Texels across the sun's box, 0 for none.
    pub shadows: u32,
    pub glow: bool,
    pub corners: bool,
    /// Water in its simplest form, where nothing glows: for a computer whose processor draws.
    pub plain_water: bool,
    /// No flashes, nothing that flickers.
    pub calm: bool,
}

impl Quality {
    pub const HIGH: Quality =
        Quality { samples: 4, shadows: 4096, glow: true, corners: true, plain_water: false, calm: false };
    pub const LOW: Quality =
        Quality { samples: 1, shadows: 0, glow: false, corners: false, plain_water: false, calm: false };

    fn detail(&self) -> Detail {
        match (self.glow, self.plain_water) {
            (true, _) => Detail::Rich,
            (false, false) => Detail::Simple,
            (false, true) => Detail::Plain,
        }
    }
}

pub struct Assets {
    pub env: Pack<Env>,
    pub body: Pack<Character>,
    pub gun: Pack<Gun>,
}

struct Loaded {
    model: MapModel,
    life: Life,
    light: Light,
    shading: Shading,
    lightmap: f32,
}

/// What every picture is drawn with, whoever's eye it is seen through.
pub(crate) struct Frames {
    pub layout: wgpu::BindGroupLayout,
    studio: wgpu::TextureView,
    smooth: wgpu::Sampler,
    edge: wgpu::Sampler,
    /// Where no shadow falls.
    pub none: wgpu::TextureView,
}

impl Frames {
    pub fn bind(&self, gpu: &Gpu, numbers: &wgpu::Buffer, shadow: &wgpu::TextureView) -> wgpu::BindGroup {
        let parts = [
            numbers.as_entire_binding(),
            TextureView(&self.studio),
            Sampler(&self.smooth),
            TextureView(shadow),
            Sampler(&self.edge),
        ];
        group(gpu, "frame", &self.layout, &parts)
    }
}

struct Screen {
    size: (u32, u32),
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    post: PostTargets,
}

pub struct Renderer {
    /// How strongly things glow, 0 to 1.5, where [`Quality::glow`] is on. This and the next two may
    /// change at any time.
    pub bloom: f32,
    /// Pixels drawn for one of the window's, along a side.
    pub scale: f32,
    /// Around whoever is [`Figure::outlined`].
    pub outline: Option<Outline>,
    pub(crate) quality: Quality,
    look: WallLook,
    numbers: wgpu::Buffer,
    sun_numbers: wgpu::Buffer,
    hand_numbers: wgpu::Buffer,
    group: wgpu::BindGroup,
    sun_group: wgpu::BindGroup,
    hand_group: wgpu::BindGroup,
    shadow_map: wgpu::TextureView,
    pub(crate) frame: Frames,
    pub(crate) format: wgpu::TextureFormat,
    pub(crate) studio: [f32; 9],
    walls: MapPipes,
    /// What stands there besides the map: signs and the like.
    pub boards: Boards,
    world: WorldKit,
    pub(crate) figures: FigureKit,
    people: FigureBatch,
    /// Those who were just shot.
    dead: FigureBatch,
    /// Ourselves once more, who keep our colours while those of the world are gone.
    spared: FigureBatch,
    pub(crate) porter: Porter,
    pub(crate) guns: GunKit,
    their_guns: GunBatch,
    their_lights: Extras,
    pub(crate) cloud_kit: CloudKit,
    clouds: Clouds,
    held: Held,
    pub(crate) rail_kit: RailKit,
    rails: Rails,
    paper: Papers,
    /// Told apart from the rest, before each picture.
    pub moments: MomentsKit,
    /// The Drive-in, while its map is the one that is loaded: [`Renderer::open_plaza`].
    pub plaza: Option<Box<Plaza>>,
    post: Post,
    map: Option<Loaded>,
    screen: Option<Screen>,
    /// For a picture besides the window's.
    other: Option<Screen>,
    pub(crate) showcase: Option<Box<Showcase>>,
    /// Since somebody asked for a picture of its own.
    pub(crate) stills: Option<Box<StillKit>>,
    count: u32,
}

impl Renderer {
    /// `format` is what [`aim_gpu::Presenter::format`] says: bytes that are already encoded.
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, assets: &Assets, quality: Quality) -> Renderer {
        use Slot::{Comparison, Cube, Depth, Uniform};
        let samples = quality.samples;
        let frame = layout(gpu, "frame", &[Uniform, Cube, Slot::Sampler, Depth, Comparison]);
        let numbers = uniform(gpu, "frame", &Frame::zeroed());
        let sun_numbers = uniform(gpu, "sun", &Frame::zeroed());
        let hand_numbers = uniform(gpu, "hands", &Frame::zeroed());
        let smooth = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("smooth"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let edge = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let shadow_map = shadow_map(gpu, quality.shadows);
        // While the sun draws into its map, nobody can read it.
        let none = target(gpu, "no shadow", (1, 1), DEPTH, 1);
        let frames = Frames { layout: frame.clone(), studio: studio(gpu, &assets.env), smooth, edge, none };
        // A slow machine has neither shadows worth the name nor what only shows up close.
        let many = Numbers::layout(gpu);
        let guns = || GunKit::new(gpu, &frame, samples, quality.glow, &assets.gun, Setting::ARENA);
        let figures = || FigureKit::new(gpu, &frame, samples, &assets.body, Setting::ARENA);
        let moments = || MomentsKit::new(gpu, &frame, (format, samples), &assets.body);
        let walls = || MapPipes::new(gpu, &frame, samples, quality.detail());
        let small = || (RailKit::new(gpu, [&frame, &many], samples), CloudKit::new(gpu, &frame, samples));
        let (guns, (figures, (moments, (walls, (rail_kit, cloud_kit))))) =
            both(guns, || both(figures, || both(moments, || both(walls, small))));
        let mut new = Renderer {
            bloom: BLOOM,
            boards: Boards::new(gpu, &frame, samples),
            scale: 1.0,
            outline: None,
            quality,
            look: WallLook::default(),
            group: frames.bind(gpu, &numbers, &shadow_map),
            sun_group: frames.bind(gpu, &sun_numbers, &frames.none),
            hand_group: frames.bind(gpu, &hand_numbers, &frames.none),
            numbers,
            sun_numbers,
            hand_numbers,
            shadow_map,
            frame: frames,
            format,
            studio: assets.env.head.sh,
            world: WorldKit::new(gpu, [&frame, &walls.parts], samples, quality.detail()),
            walls,
            people: figures.batch(gpu, MOST),
            dead: figures.batch(gpu, MOST),
            spared: figures.batch(gpu, 1),
            porter: Porter::new(),
            their_guns: guns.batch(gpu, MOST),
            their_lights: Extras::new(gpu, &guns, MOST),
            clouds: cloud_kit.batch(gpu, MOST),
            cloud_kit,
            held: Held::new(gpu, &guns, &figures),
            figures,
            guns,
            rails: rail_kit.batch(gpu, &many),
            rail_kit,
            paper: Papers::new(gpu, &frame, samples, Ground::Match),
            moments,
            plaza: None,
            post: Post::new(gpu, format, samples),
            map: None,
            screen: None,
            other: None,
            showcase: None,
            stills: None,
            count: 0,
        };
        new.expect_pages(gpu);
        new
    }

    /// For one more eye, whose numbers these are.
    pub(crate) fn stand(&self, gpu: &Gpu, numbers: &wgpu::Buffer) -> wgpu::BindGroup {
        self.frame.bind(gpu, numbers, &self.frame.none)
    }

    /// How strong the soft light of this map is.
    pub(crate) fn around(&self) -> f32 {
        self.map.as_ref().map_or(0.0, |m| m.light.env)
    }

    pub fn quality(&self) -> Quality {
        self.quality
    }

    /// False when this takes another renderer: for other samples, the glow or other water, which are in
    /// what was built.
    pub fn change(&mut self, gpu: &Gpu, to: Quality) -> bool {
        let built = |q: Quality| (q.samples, q.glow, q.plain_water);
        if built(to) != built(self.quality) {
            return false;
        }
        if to.shadows != self.quality.shadows {
            self.shadow_map = shadow_map(gpu, to.shadows);
            self.group = self.frame.bind(gpu, &self.numbers, &self.shadow_map);
        }
        self.quality = to;
        true
    }

    pub fn load(&mut self, gpu: &Gpu, map: &Pack<Map>) {
        self.plaza = None;
        self.map = Some(Loaded {
            model: self.walls.load(gpu, map),
            life: self.world.load(gpu, &map.head),
            light: map.head.light,
            shading: map.head.shading,
            lightmap: map.head.lightmap.scale,
        });
        self.set_walls(gpu, self.look);
    }

    /// How the walls of maps are drawn, of this one and of those to come. It builds nothing, so it may
    /// change with every move of a slider.
    pub fn set_walls(&mut self, gpu: &Gpu, look: WallLook) {
        self.look = look;
        if let Some(map) = &mut self.map {
            self.world.dress(gpu, &mut map.model, &mut map.life, &look);
        }
    }

    /// What stands in the Drive-in besides its walls. Once its map is loaded; a moment later does too.
    pub fn open_plaza(&mut self, gpu: &Gpu, files: &Files) {
        let Some(map) = &self.map else { return };
        let fine = (self.quality.samples, self.quality.glow);
        let bind = |numbers: &wgpu::Buffer| self.frame.bind(gpu, numbers, &self.frame.none);
        let kits = (&self.figures, &self.guns);
        self.plaza = Some(Box::new(Plaza::new(gpu, &self.frame.layout, fine, &map.model.light, files, kits, bind)));
    }

    /// Before each picture of the Drive-in: who may stand in the film's light, and what there is.
    pub fn tell_plaza(&mut self, gpu: &Gpu, casters: &[Caster], town: &Town, (time, dt): (f32, f32)) {
        let Some(plaza) = &mut self.plaza else { return };
        let with = Others { figures: &mut self.figures, guns: &mut self.guns, porter: &self.porter };
        plaza.set(gpu, with, casters, town, (time, dt, self.quality.calm));
    }

    /// What moves in the map, for whoever knows what happens there.
    pub fn life(&mut self) -> Option<&mut Life> {
        self.map.as_mut().map(|m| &mut m.life)
    }

    /// A smaller picture besides the window's, with targets of its own. Its commands have to be handed
    /// in before the window's are drawn: both use the same numbers.
    pub fn beside(&mut self, gpu: &Gpu, to: &wgpu::TextureView, size: (u32, u32), scene: &Scene) {
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        std::mem::swap(&mut self.screen, &mut self.other);
        self.draw(gpu, &mut encoder, to, size, scene, None);
        std::mem::swap(&mut self.screen, &mut self.other);
        gpu.queue.submit([encoder.finish()]);
    }

    /// There is no such picture any more.
    pub fn alone(&mut self) {
        self.other = None;
    }

    /// `to` takes encoded bytes: `Frame::encoded`.
    pub fn draw(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        to: &wgpu::TextureView,
        size: (u32, u32),
        scene: &Scene,
        timer: Option<&aim_gpu::GpuTimer>,
    ) {
        let window = size;
        let drawn = |v: u32| ((v as f32 * self.scale).round() as u32).max(1);
        let size = (drawn(size.0), drawn(size.1));
        if self.screen.as_ref().is_none_or(|s| s.size != size) {
            let color = target(gpu, "light", size, LIGHT, self.quality.samples);
            let depth = target(gpu, "depth", size, DEPTH, self.quality.samples);
            let post = self.post.targets(gpu, size, &color);
            self.moments.fit(gpu, size, post.light());
            self.screen = Some(Screen { size, color, depth, post });
        }
        self.count = self.count.saturating_add(1);
        self.fetch(gpu, scene);
        if let Some(map) = &mut self.map {
            let aspect = size.0 as f32 / size.1.max(1) as f32;
            map.life.step(gpu, scene.time, scene.view.eye, self.quality.calm, aspect);
        }
        let (Some(screen), Some(map)) = (&self.screen, &self.map) else { return };

        let v = &scene.view;
        let [right, up, forward] = leaning(axes(v.yaw, v.pitch), self.moments.roll());
        let half = (v.fov / 2.0).tan();
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let world = looking(v.eye, [right, up, forward], half, aspect, NEAR);
        let (view, proj) = halves(v.eye, [right, up, forward], half, aspect, NEAR);
        let (air, [fog_from, fog_to]) =
            map.life.air().unwrap_or((map.light.fog.color, [map.light.fog.near, map.light.fog.far]));
        let (sun_view, shadow) = self.sun(&map.light, v.eye, forward);
        let (light, share) = (&map.light, &map.shading);
        let glow = if self.quality.glow { self.bloom } else { 0.0 };
        let (exposure, glow) = self.moments.exposed(light.exposure, glow);
        let line = self.outline.map_or([0.0; 4], |o| with(light_of(o.color, exposure), o.width));
        let calm = f32::from(u8::from(self.quality.calm));
        let times = |c: [f32; 3], k: f32| with(c.map(|v| v * k), k);
        let lamp = scene.lamp.unwrap_or(Lamp { at: [0.0; 3], to: [0.0, -1.0, 0.0], color: [0.0; 3], angle: 1.0 });
        let lamp_way = unit(std::array::from_fn(|i| lamp.at[i] - lamp.to[i]));
        let frame = Frame {
            view_proj: world,
            shadow,
            eye: with(v.eye, scene.time),
            right: with(right, 2.0 * half / size.1.max(1) as f32),
            up: with(up, size.1 as f32),
            forward: with(forward, calm),
            sun_dir: with(light.sun.dir, aspect),
            sun: times(light.sun.color, light.sun.intensity),
            fill_dir: with(light.fill.dir, 0.0),
            fill: times(light.fill.color, light.fill.intensity),
            hemi_sky: times(light.hemi.sky, light.hemi.intensity),
            hemi_ground: times(light.hemi.ground, light.hemi.intensity),
            fog: with(air, 0.0),
            range: [fog_from, fog_to, exposure, light.env],
            share: [share.sun, share.fill, share.hemi, share.ibl],
            grade: [share.saturation, share.chroma_cap, share.shadow_lift, map.lightmap],
            lamp_at: with(lamp.at, lamp.angle.cos()),
            // three.js calls the soft part of the edge the penumbra: seven tenths of the angle here.
            lamp_way: with(lamp_way, (lamp.angle * 0.3).cos()),
            lamp: with(lamp.color, f32::from(u8::from(scene.lamp.is_some()))),
            studio: self.studio.map(|v| [v, 0.0, 0.0, 0.0]),
            pulse_at: scene.paper.pulses.map(|p| with(p.at, p.reach)),
            pulse: scene.paper.pulses.map(|p| with(p.color, 0.0)),
            view,
            proj,
            rim_dir: [0.0; 4],
            rim: [0.0, 0.0, 0.0, MIRRORS],
            line,
            marks: [1.0, 0.0, 0.0, 0.0],
        };
        gpu.queue.write_buffer(&self.numbers, 0, bytemuck::bytes_of(&frame));
        gpu.queue.write_buffer(&self.sun_numbers, 0, bytemuck::bytes_of(&Frame { view_proj: sun_view, ..frame }));
        self.moments.light_row(gpu, &frame);
        self.people.clear();
        for f in scene.people {
            self.people.add(gpu, &mut self.figures, &self.porter, f, true);
        }
        self.people.write(gpu);
        self.dead.clear();
        for w in scene.wrecks {
            self.dead.add_wreck(gpu, &mut self.figures, &self.porter, w);
        }
        self.dead.write(gpu);
        self.moments.lay(gpu, &self.porter, aspect);
        let graded = self.moments.graded();
        if graded != Graded::Not {
            self.spared.clear();
            if let Some(f) = scene.people.last().filter(|_| self.moments.sees_us()) {
                self.spared.add(gpu, &mut self.figures, &self.porter, f, true);
            }
            self.spared.write(gpu);
        }
        let calm = self.quality.calm;
        self.their_guns.clear();
        self.their_lights.clear();
        for f in scene.people {
            let Some(place) = f.gun else { continue };
            let Dress { gun, rail, .. } = f.dress();
            let shape = self.guns.shape(gpu, &self.porter, gun.finish);
            let now = GunNow::theirs(place, gun, *rail, f.since_shot, scene.time, calm);
            self.their_lights.theirs(&now, gun);
            self.their_guns.add(shape, now);
        }
        self.their_lights.write(gpu);
        self.clouds.clear();
        let eye = Eye { at: v.eye, right, up, forward, half, aspect, rows: size.1 as f32 };
        for f in scene.people {
            self.clouds.add(f, &eye);
        }
        self.clouds.write(gpu);
        self.their_guns.sort();
        self.their_guns.write(gpu);
        self.rails.set(gpu, &self.rail_kit, scene.beams, size.1 as f32, (calm, self.moments.carry().bold));
        self.paper.set(gpu, scene.paper);
        if let Some(hands) = &scene.hands {
            let (hand_frame, turn) = in_hands(&frame, [right, up, forward], half, aspect);
            gpu.queue.write_buffer(&self.hand_numbers, 0, bytemuck::bytes_of(&hand_frame));
            let dense = if self.quality.glow { 1.0 } else { 0.4 };
            let tools = (gpu, &mut self.guns, &mut self.figures, &self.porter);
            self.held.set(tools, hands, &turn, (scene.time, calm, dense), 1.0 / frame.right[3], self.moments.carry());
        }
        self.post.set(gpu, exposure, glow, [self.quality.corners, size != window], self.count);

        if let Some(plaza) = &self.plaza {
            plaza.draw_cast(encoder, &self.figures);
        }
        if self.quality.shadows > 0 {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("sun"),
                depth_stencil_attachment: Some(depth(&self.shadow_map, 1.0)),
                timestamp_writes: timer.map(|t| t.writes(true, false)),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.sun_group, &[]);
            self.walls.draw_shadow(&mut pass, &map.model);
            if let Some(plaza) = &self.plaza {
                plaza.draw_shadow(&mut pass, &self.figures);
            }
            self.people.draw(&self.figures, &mut pass, true);
            self.dead.draw(&self.figures, &mut pass, true);
            self.moments.draw_shadow(&mut pass);
            self.their_guns.draw(&self.guns, &mut pass, true);
        }
        self.moments.shade_row(encoder, (&self.figures, &self.guns, &self.cloud_kit));
        {
            let begin = |encoder: &mut wgpu::CommandEncoder, color, depth, writes: [bool; 2]| {
                let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("scene"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &screen.color,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: color, store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: Some(depth),
                    timestamp_writes: timer.map(|t| t.writes(writes[0], writes[1])),
                    ..Default::default()
                });
                pass.forget_lifetime()
            };
            // To take the colours out of the world it has to be read first, and then it goes on.
            let twice = graded == Graded::Colors;
            let first = self.quality.shadows == 0;
            let clear = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
            let mut pass = begin(encoder, clear, kept(&screen.depth, 0.0, twice), [first, !twice]);
            let [w, h] = [size.0 as f32, size.1 as f32];
            if scene.hands.is_some() {
                pass.set_viewport(0.0, 0.0, w, h, HANDS_FROM, 1.0);
                pass.set_bind_group(0, &self.hand_group, &[]);
                self.held.draw(&self.guns, &self.figures, &mut pass);
            }
            pass.set_viewport(0.0, 0.0, w, h, 0.0, HANDS_FROM);
            pass.set_bind_group(0, &self.group, &[]);
            self.walls.draw(&mut pass, &map.model, self.world.walls(&map.life));
            if let Some(plaza) = &self.plaza {
                plaza.draw_solid(&mut pass, &self.figures, &self.guns);
            }
            // What flies about never hides a player.
            if graded == Graded::Not {
                self.paper.draw_solid(&mut pass);
                self.moments.draw_solid(&mut pass);
            }
            if self.outline.is_some() {
                self.people.draw_lines(&self.figures, &mut pass);
            }
            self.people.draw(&self.figures, &mut pass, false);
            self.their_guns.draw(&self.guns, &mut pass, false);
            // And neither does anybody who lies there or falls apart: see `solid` in common.wgsl.
            self.dead.draw_dead(&self.figures, &mut pass);
            self.moments.draw_dying(&mut pass);
            self.boards.draw(&mut pass);
            self.boards.draw_veils(&mut pass);
            if let Some(plaza) = &self.plaza {
                plaza.draw_light(&mut pass);
            }
            self.world.draw(&mut pass, &map.life);
            self.their_lights.draw(&self.guns, &mut pass);
            self.clouds.draw(&self.cloud_kit, &mut pass);
            if graded != Graded::Not {
                if twice {
                    drop(pass);
                    self.post.resolve(encoder, &screen.post);
                    let goes_on = wgpu::LoadOp::Load;
                    pass = begin(encoder, goes_on, again(&screen.depth), [false, true]);
                    pass.set_viewport(0.0, 0.0, w, h, 0.0, HANDS_FROM);
                }
                self.moments.draw_grade(&mut pass);
                pass.set_bind_group(0, &self.group, &[]);
                self.paper.draw_solid(&mut pass);
                self.moments.draw_solid(&mut pass);
                self.spared.draw(&self.figures, &mut pass, false);
                self.dead.draw_dead(&self.figures, &mut pass);
                self.moments.draw_dying(&mut pass);
            }
            self.rails.draw(&self.rail_kit, &mut pass);
            self.their_guns.draw_claws(&self.guns, &mut pass);
            self.paper.draw_light(&mut pass);
            self.moments.draw_light(&mut pass);
            self.world.draw_lens(&mut pass, &map.life);
            self.moments.draw_row(&mut pass, (&self.figures, &self.guns, &self.cloud_kit));
            if scene.hands.is_some() {
                pass.set_viewport(0.0, 0.0, w, h, HANDS_FROM, 1.0);
                pass.set_bind_group(0, &self.hand_group, &[]);
                self.held.draw_light(&self.guns, &mut pass);
            }
        }
        self.post.resolve(encoder, &screen.post);
        self.moments.swallow(encoder, screen.post.light());
        self.post.draw(encoder, &screen.post, self.quality.glow, to);
        self.moments.draw_over(encoder, to);
    }

    /// Asks for what the people of this picture wear and takes in what came. Before the first picture
    /// there is nothing to hold up, so it waits for all of it.
    fn fetch(&mut self, gpu: &Gpu, scene: &Scene) {
        let ours = scene.hands.iter().map(|h| h.gun);
        for gun in scene.people.iter().map(|f| f.dress().gun).chain(ours) {
            self.guns.shape(gpu, &self.porter, gun.finish);
        }
        if let Some(owner) = scene.hands.and_then(|h| h.owner) {
            // The others' too: a film is seen through somebody's eyes from its first picture on.
            for body in scene.people.iter().map(|f| f.dress().body).chain([owner.dress.body]) {
                self.figures.arms.ready(gpu, &self.porter, body);
            }
        }
        for f in scene.people {
            self.figures.want(gpu, &self.porter, f.dress(), f.close);
            self.moments.want(gpu, &self.porter, f.dress());
        }
        self.figures.warm(gpu, &self.porter);
        let began = std::time::Instant::now();
        while !(self.guns.sort() & self.figures.sort() & self.moments.sort())
            && self.count == 1
            && began.elapsed().as_secs() < 3
        {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    /// The sun's view of the part of the map ahead of us, and how a spot of the world is found in
    /// it. It moves by whole texels, or its edges would crawl.
    fn sun(&self, light: &Light, eye: V3, forward: V3) -> (Mat4, Mat4) {
        let to_sun = unit(light.sun.dir);
        let right = unit(cross([0.0, 1.0, 0.0], to_sun));
        let up = cross(to_sun, right);
        let level = forward[0].hypot(forward[2]).max(1e-4);
        let mut middle = eye;
        middle[0] += forward[0] / level * SUN_AHEAD;
        middle[2] += forward[2] / level * SUN_AHEAD;
        let texel = light.shadow_box / self.quality.shadows.max(1) as f32;
        let snap = |axis: V3| (dot(middle, axis) / texel).round() * texel;
        let (u, v, w) = (snap(right), snap(up), dot(middle, to_sun));
        let k = 2.0 / light.shadow_box;
        let deep = 1.0 / (2.0 * SUN_FAR);
        // Rows: right, up, and away from the sun, 0 at the sun and 1 as far behind the middle.
        let rows = |k: f32, flip: f32, shift: f32| {
            [
                [right[0] * k, right[1] * k, right[2] * k, -u * k + shift],
                [up[0] * k * flip, up[1] * k * flip, up[2] * k * flip, -v * k * flip + shift],
                [-to_sun[0] * deep, -to_sun[1] * deep, -to_sun[2] * deep, (w + SUN_FAR) * deep],
                [0.0, 0.0, 0.0, 1.0],
            ]
        };
        let columns = |m: Mat4| std::array::from_fn(|c| std::array::from_fn(|r| m[r][c]));
        if self.quality.shadows == 0 {
            // Nothing is inside the box.
            let mut nowhere = [[0.0; 4]; 4];
            nowhere[3] = [-9.0, -9.0, 0.0, 1.0];
            return (nowhere, nowhere);
        }
        (columns(rows(k, 1.0, 0.0)), columns(rows(k / 2.0, -1.0, 0.5)))
    }
}

/// `wide`: texels along a side, 0 for no shadows.
fn shadow_map(gpu: &Gpu, wide: u32) -> wgpu::TextureView {
    target(gpu, "shadow", (wide.max(1), wide.max(1)), DEPTH, 1)
}

fn depth(view: &wgpu::TextureView, far: f32) -> wgpu::RenderPassDepthStencilAttachment<'_> {
    kept(view, far, far == 1.0)
}

fn kept(view: &wgpu::TextureView, far: f32, stays: bool) -> wgpu::RenderPassDepthStencilAttachment<'_> {
    let store = if stays { wgpu::StoreOp::Store } else { wgpu::StoreOp::Discard };
    wgpu::RenderPassDepthStencilAttachment {
        view,
        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(far), store }),
        stencil_ops: None,
    }
}

/// As it was left.
fn again(view: &wgpu::TextureView) -> wgpu::RenderPassDepthStencilAttachment<'_> {
    let depth_ops = Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Discard });
    wgpu::RenderPassDepthStencilAttachment { view, depth_ops, stencil_ops: None }
}

/// The camera leans to its left by so much.
fn leaning([right, up, forward]: [V3; 3], roll: f32) -> [V3; 3] {
    let (s, c) = roll.sin_cos();
    let turned = |a: V3, b: V3, k: f32| std::array::from_fn(|i| a[i] * c + b[i] * k);
    if roll == 0.0 { [right, up, forward] } else { [turned(right, up, s), turned(up, right, -s), forward] }
}

fn studio(gpu: &Gpu, env: &Pack<Env>) -> wgpu::TextureView {
    let levels = &env.head.levels;
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("studio"),
        size: wgpu::Extent3d { width: levels[0].size, height: levels[0].size, depth_or_array_layers: 6 },
        mip_level_count: levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for (level, l) in (0..).zip(levels) {
        let to = wgpu::TexelCopyTextureInfo { mip_level: level, ..texture.as_image_copy() };
        let rows =
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(l.size * 2), rows_per_image: Some(l.size) };
        let size = wgpu::Extent3d { width: l.size, height: l.size, depth_or_array_layers: 6 };
        gpu.queue.write_texture(to, env.bytes(l.data), rows, size);
    }
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::Cube),
        ..Default::default()
    })
}
