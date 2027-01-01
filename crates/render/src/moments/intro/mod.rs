//! The intros: two and a half seconds of whoever the Play of the Match belongs to, before it is shown, and
//! on a page where one is chosen (`game/intros/`). The exporter played them and wrote down what stands
//! there and how it moves; here that is drawn with whoever wears one. All that is needed is made on a
//! thread of its own, and until it is there nothing waits for it.

mod actor;
mod flow;
mod glow;
mod lens;
mod scenery;
mod script;
mod view;

use std::sync::{Arc, OnceLock};

use aim_gpu::Gpu;
use bytemuck::Zeroable;
use ig_pack::{Pack, Rgb};
use serde::Deserialize;

use crate::figure::Dress;
use crate::frame::{Frame, with};
use crate::looks;
use crate::math::{plus, unit};
use crate::robot::Clip;
use crate::scene::Renderer;
use crate::stock::Shelf;
use actor::{Actor, Cast, stoned};
use lens::{Film, Lens, Plates};
use scenery::{Hills, Part, Pipes, Scenery};
use script::{Head, Whose};
use view::{Camera, Views, boxed};

/// The motions of an intro are told apart from taunts by their numbers, from this one on.
pub(crate) const FIRST: u8 = 200;
const STONE: &str = include_str!("../shaders/intro_stone.wgsl");
/// Upright windows: the lens opens until this much is on it.
const NARROWEST: f32 = 1.25;
/// A longer pause is caught up with in steps like this.
const LONGEST: f32 = 0.05;
/// The most that a surface mirrors where somebody is this large: `large()` in `game/shine.ts`.
const MIRRORS: f32 = 0.7;
/// Where there is no fog in the web game, there is some that nothing reaches.
const CLEAR: [f32; 2] = [900.0, 1000.0];
/// What is far away has this part of the depth to itself.
const BEHIND: f32 = 0.1;
const NEAR_PHOTO: f32 = 0.02;

/// One of them, as the program knows it from the beginning.
#[derive(Debug, Deserialize)]
pub struct Intro {
    /// "touchdown" …; what is worn is called "intro." and this.
    pub id: String,
    pub sec: f32,
    /// When the name comes.
    pub name: f32,
    /// The name stands on the right.
    pub right: bool,
    clip: Clip,
}

static LIST: &[u8] = include_bytes!("../../../../../assets/moments/intros.json");

pub fn intros() -> &'static [Intro] {
    static ALL: OnceLock<Vec<Intro>> = OnceLock::new();
    // It is part of the program, and a test reads it.
    ALL.get_or_init(|| serde_json::from_slice(LIST).expect("the list is what the exporter writes"))
}

/// By the id of the item, if this program knows it.
pub fn named(id: &str) -> Option<&'static Intro> {
    let id = id.strip_prefix("intro.")?;
    intros().iter().find(|i| i.id == id)
}

pub(crate) fn clip(which: u8) -> Option<&'static Clip> {
    intros().get(usize::from(which)).map(|i| &i.clip)
}

/// A shader of the match as an intro needs it: the room has colours, and everything can be stone.
pub(crate) fn text(of: &str) -> String {
    let mut to = of
        .replace("fn studio_diffuse(n: vec3f) -> f32", "fn studio_diffuse(n: vec3f) -> vec3f")
        .replace(
            "fn studio_gloss(n: vec3f, v: vec3f, rough: f32) -> f32",
            "fn studio_gloss(n: vec3f, v: vec3f, rough: f32) -> vec3f",
        )
        .replace("rough * STUDIO_LEVELS).r;", "rough * STUDIO_LEVELS).rgb;")
        .replace("(n.x * n.x - n.y * n.y), 0.0);", "(n.x * n.x - n.y * n.y), vec3f(0.0));");
    for i in 0..9 {
        to = to.replace(&format!("(*c)[{i}].x"), &format!("(*c)[{i}].xyz"));
    }
    if of.contains("struct Frame {") {
        return to + STONE;
    }
    for name in ["body_fragment", "near", "far", "fragment"] {
        let begins = format!("@fragment\nfn {name}(v: Out");
        if let Some(at) = to.find(&begins)
            && let Some(open) = to[at..].find("{\n")
        {
            let here = at + open + 2;
            to.insert_str(
                here,
                "    if frame.lamp_at.w > 0.0 {\n        return in_stone(v.world, v.normal, v.at.xy);\n    }\n",
            );
        }
    }
    to
}

/// What is the same in all of them.
struct Tools {
    pipes: Arc<Pipes>,
    lens: Lens,
    cast: Cast,
}

/// Who it is for. Another one, and it is made ready anew.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opening {
    /// Which of [`intros`].
    pub which: u8,
    pub dress: Dress,
    /// Of their shots, as the web game's screens have it.
    pub beam: Rgb,
    /// Less motion.
    pub calm: bool,
    /// Without blur, glow, mirrors and shadows.
    pub low: bool,
}

/// Of one that is ready or plays.
struct Show {
    of: Opening,
    scenery: Scenery,
    actor: Actor,
    views: Views,
    t: f32,
    /// What is drawn is as it is before the first second.
    begun: bool,
}

pub(crate) struct IntroKit {
    tools: Shelf<Tools>,
    here: Option<Box<Tools>>,
    made: Shelf<Box<Scenery>>,
    /// What is being made there now.
    asked: Option<(Opening, usize)>,
    show: Option<Show>,
    plates: Option<Plates>,
}

impl Show {
    /// All of it `dt` seconds later.
    fn step(&mut self, dt: f32) {
        self.t += dt;
        self.scenery.step(self.t, dt);
        let at = self.scenery.script.head.r#where;
        self.actor.step(self.t, dt, &at, self.scenery.now());
    }

    fn go_to(&mut self, t: f32) {
        let t = t.min(self.scenery.script.head.sec);
        if !self.begun {
            // (What the first one puts in place is seen from the second on.)
            self.begun = true;
            self.step(0.0);
            self.step(0.0);
        }
        while self.t < t - 1e-5 {
            self.step((t - self.t).min(LONGEST));
        }
    }

    fn camera(&self, size: (u32, u32)) -> Camera {
        let (at, now) = (&self.scenery.script.head.r#where, self.scenery.now());
        let three = |i: usize| [now[i], now[i + 1], now[i + 2]];
        let j = if self.of.calm { 0.0 } else { now[at.shake] };
        let t = self.t * 61.0;
        let eye = plus(three(at.pos), [(t * 1.13).sin() * 0.5, (t * 1.37 + 1.0).sin() * 0.7, 0.0], j);
        let look = plus(three(at.look), [(t * 0.91 + 2.0).sin() * 0.4, (t * 1.21).cos() * 0.6, 0.0], j);
        let roll = now[at.roll].to_radians() + (t * 0.83).sin() * 0.06 * j;
        let mut camera = Camera::at(eye, look, now[at.fov], roll);
        camera.half *= (NARROWEST * size.1 as f32 / size.0 as f32).max(1.0);
        camera
    }

    fn frame(&self) -> Frame {
        let (head, now) = (&self.scenery.script.head, self.scenery.now());
        let (at, l) = (&head.r#where, &head.light);
        let three = |i: usize| with([now[i], now[i + 1], now[i + 2]], 1.0);
        let key = unit(l.key);
        let mut nowhere = [[0.0; 4]; 4];
        nowhere[3] = [-9.0, -9.0, 0.0, 1.0];
        let [r, g, b, near, far] = l.fog.unwrap_or([0.0, 0.0, 0.0, CLEAR[0], CLEAR[1]]);
        let mut frame = Frame {
            shadow: if self.of.low { nowhere } else { boxed(key, l.shadow, true) },
            eye: [0.0, 0.0, 0.0, self.t],
            forward: [0.0, 0.0, 0.0, f32::from(u8::from(self.of.calm))],
            sun_dir: with(key, 1.0),
            sun: three(at.key),
            fill_dir: with(unit(l.rim), 0.0),
            fill: three(at.rim),
            hemi_sky: three(at.sky),
            hemi_ground: three(at.ground),
            fog: [r, g, b, 1.0],
            range: [near, far, 1.0, now[at.around]],
            share: [1.0; 4],
            studio: head.room.sh.map(|c| with(c, 0.0)),
            rim: [0.0, 0.0, 0.0, MIRRORS],
            ..Frame::zeroed()
        };
        stoned(&mut frame, head, now);
        frame
    }

    fn film(&self) -> Film {
        let (head, now) = (&self.scenery.script.head, self.scenery.now());
        let (at, l) = (&head.r#where, &head.light);
        let bright = f32::from(u8::from(!self.of.calm));
        Film {
            grade: head.grade,
            flash: [0, 1, 2].map(|i| now[at.flash + i] * bright),
            fade: now[at.fade],
            ink: l.ink,
            blur: if self.of.low { 0.0 } else { l.blur },
            low: self.of.low,
        }
    }
}

fn clear([r, g, b]: Rgb, a: f64) -> wgpu::Color {
    wgpu::Color { r: f64::from(r), g: f64::from(g), b: f64::from(b), a }
}

impl IntroKit {
    fn new() -> IntroKit {
        IntroKit { tools: Shelf::new(1), here: None, made: Shelf::new(0), asked: None, show: None, plates: None }
    }
}

impl Renderer {
    /// Somebody is here who has one: what all of them need is made on a thread of its own.
    pub fn expect_intros(&mut self, gpu: &Gpu) {
        let mut kit = self.moments.intro.take().unwrap_or_else(|| Box::new(IntroKit::new()));
        if kit.here.is_none() {
            self.want_tools(&mut kit, gpu);
        }
        self.moments.intro = Some(kit);
    }

    fn want_tools(&self, kit: &mut IntroKit, gpu: &Gpu) {
        let Some(read) = looks::reader() else { return };
        let (gpu, frame, format) = (gpu.clone(), self.frame.layout.clone(), self.format);
        let samples = self.quality().samples;
        kit.tools.want(0, &self.porter, move || {
            let hills = looks::pack::<Hills>(read, "moments/hills.pack")?;
            Ok(Tools {
                pipes: Arc::new(Pipes::new(&gpu, &frame, samples, text, &hills)),
                lens: Lens::new(&gpu, format, samples),
                cast: Cast::new(&gpu, &frame, samples, read)?,
            })
        });
    }

    /// As large as the game draws in a window of this size.
    fn plate(&self, size: (u32, u32)) -> (u32, u32) {
        let drawn = |v: u32| ((v as f32 * self.scale).round() as u32).max(2);
        (drawn(size.0), drawn(size.1))
    }

    /// Makes one ready that will be drawn at `size`. To be called for each picture until it says that it is;
    /// every call does a little.
    pub fn ready_intro(&mut self, gpu: &Gpu, of: &Opening, size: (u32, u32)) -> bool {
        let mut kit = self.moments.intro.take().unwrap_or_else(|| Box::new(IntroKit::new()));
        let ready = self.ready_in(&mut kit, gpu, of, size);
        self.moments.intro = Some(kit);
        ready
    }

    fn ready_in(&mut self, kit: &mut IntroKit, gpu: &Gpu, of: &Opening, size: (u32, u32)) -> bool {
        let (Some(read), Some(intro)) = (looks::reader(), intros().get(usize::from(of.which))) else { return false };
        let samples = self.quality().samples;
        kit.tools.sort();
        if kit.here.is_none() {
            kit.here = kit.tools.take(0).map(Box::new);
        }
        if kit.here.is_none() {
            self.want_tools(kit, gpu);
        }
        let size = self.plate(size);
        let Some(tools) = &mut kit.here else { return false };
        let dressed = tools.cast.ready(gpu, &self.porter, &of.dress);
        if kit.show.as_ref().is_none_or(|s| s.of != *of) {
            kit.show = None;
            kit.made.sort();
            let place = match kit.asked {
                Some((asked, place)) if asked == *of => place,
                _ => {
                    let place = kit.made.room();
                    kit.asked = Some((*of, place));
                    let (gpu, pipes) = (gpu.clone(), tools.pipes.clone());
                    let name = format!("moments/intro.{}.pack", intro.id);
                    let of = *of;
                    kit.made.want(place, &self.porter, move || {
                        let pack: Pack<Head> = looks::pack(read, &name)?;
                        let color = if pack.head.whose == Some(Whose::Beam) { of.beam } else { of.dress.paint.color };
                        Ok(Box::new(Scenery::new(&gpu, &pipes, pack, color)))
                    });
                    place
                }
            };
            let Some(scenery) = kit.made.take(place) else { return false };
            kit.asked = None;
            let armed = scenery.script.head.gun;
            let actor = Actor::new(gpu, &tools.cast, &self.cloud_kit, &of.dress, (of.which, armed), (of.calm, of.low));
            let views = Views::new(gpu, self, &scenery, samples, of.low);
            kit.show = Some(Show { of: *of, scenery: *scenery, actor, views, t: 0.0, begun: false });
            return false;
        }
        if kit.plates.as_ref().is_none_or(|p| p.size != size) {
            kit.plates = Some(tools.lens.plates(gpu, size));
            return false;
        }
        let Some(show) = kit.show.as_mut().filter(|_| dressed) else { return false };
        let at = show.scenery.script.head.r#where;
        show.actor.settle(&at, show.scenery.now())
    }

    /// The one that is ready, `t` seconds after it began, and nothing else on `to`. False when none is.
    pub fn draw_intro(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        to: &wgpu::TextureView,
        size: (u32, u32),
        t: f32,
    ) -> bool {
        let Some(mut kit) = self.moments.intro.take() else { return false };
        let drawn = self.draw_in(&mut kit, gpu, encoder, to, size, t);
        self.moments.intro = Some(kit);
        drawn
    }

    fn draw_in(
        &mut self,
        kit: &mut IntroKit,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        to: &wgpu::TextureView,
        size: (u32, u32),
        t: f32,
    ) -> bool {
        let (Some(tools), Some(show)) = (&mut kit.here, &mut kit.show) else { return false };
        let size = self.plate(size);
        if kit.plates.as_ref().is_none_or(|p| p.size != size) {
            kit.plates = Some(tools.lens.plates(gpu, size));
        }
        let Some(plates) = &kit.plates else { return false };
        show.go_to(t);
        let (frame, film, camera) = (show.frame(), show.film(), show.camera(size));
        let main = camera.see(&frame, size);
        let half = (plates.size.0 / 2, plates.size.1 / 2);
        let put = |to: &wgpu::Buffer, frame: &Frame| gpu.queue.write_buffer(to, 0, bytemuck::bytes_of(frame));
        put(&show.views.main.0, &main);
        put(&show.views.under.0, &camera.under().see(&frame, half));
        let (way, shadow, back, mirror) = {
            let light = &show.scenery.script.head.light;
            (unit(light.key), light.shadow, clear(light.back, 1.0), light.mirror && !show.of.low)
        };
        put(&show.views.sun.0, &Frame { view_proj: boxed(way, shadow, false), ..main });
        show.scenery.tell(gpu, show.t, camera.eye, camera.axes[2]);
        let now = show.scenery.now();
        let at = show.scenery.script.head.r#where;
        let due = |p: &scenery::Photo, t: f32| p.takes.iter().take_while(|one| one[0] <= t).count();
        let photo = show.scenery.photos.iter().any(|p| due(p, show.t) > p.taken);
        show.actor.tell(gpu, (&mut tools.cast, &self.porter), (&main, show.t), &at, now, photo);
        tools.lens.set(gpu, size, &film);

        if !show.of.low {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("intro shadow"),
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &show.views.shadow,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &show.views.sun.1, &[]);
            show.scenery.bind(&mut pass, &tools.pipes, &tools.pipes.dull);
            show.scenery.draw_shadow(&mut pass, &tools.pipes);
            if show.actor.seen() {
                show.actor.draw_shadow(&mut pass, &tools.cast);
            }
        }
        for (i, photo) in show.scenery.photos.iter_mut().enumerate() {
            let due = due(photo, show.t);
            if due <= photo.taken {
                continue;
            }
            photo.taken = due;
            let [_, x, y, z, a, b, c, fov, roll] = photo.takes[due - 1];
            let mut camera = Camera::at([x, y, z], [a, b, c], fov, roll.to_radians());
            camera.near = NEAR_PHOTO;
            put(&photo.numbers, &camera.see(&frame, photo.size));
            let mut pass = show.views.photo[i].begin(encoder, wgpu::Color::TRANSPARENT);
            pass.set_bind_group(0, &show.views.photos[i], &[]);
            show.actor.draw(&mut pass, &tools.cast);
            show.actor.draw_light(&mut pass, &tools.cast, &self.cloud_kit);
        }
        let floor = tools.pipes.mirrors(gpu, &plates.mirror);
        let whole = |pass: &mut wgpu::RenderPass, size: (u32, u32), from: f32, to: f32| {
            pass.set_viewport(0.0, 0.0, size.0 as f32, size.1 as f32, from, to);
        };
        let scene = |pass: &mut wgpu::RenderPass, part: Part, frame: &wgpu::BindGroup, upside_down: bool| {
            let mirror = if mirror && !upside_down { &floor } else { &tools.pipes.dull };
            let begin = |pass: &mut wgpu::RenderPass| {
                pass.set_bind_group(0, frame, &[]);
                show.scenery.bind(pass, &tools.pipes, mirror);
            };
            begin(pass);
            show.scenery.draw(pass, &tools.pipes, part, false, upside_down);
            if part == Part::Front && show.actor.seen() {
                show.actor.draw(pass, &tools.cast);
                show.actor.draw_light(pass, &tools.cast, &self.cloud_kit);
                begin(pass);
            }
            show.scenery.draw(pass, &tools.pipes, part, true, upside_down);
        };
        if film.blur > 0.0 {
            scene(&mut plates.back.begin(encoder, back), Part::Back, &show.views.main.1, false);
            tools.lens.soften(encoder, plates);
        }
        if mirror {
            let mut pass = plates.wet.begin(encoder, back);
            whole(&mut pass, half, 0.0, BEHIND);
            scene(&mut pass, Part::Back, &show.views.under.1, true);
            whole(&mut pass, half, BEHIND, 1.0);
            scene(&mut pass, Part::Front, &show.views.under.1, true);
            drop(pass);
            tools.lens.shrink(encoder, plates);
        }
        let mut pass = plates.front.begin(encoder, back);
        if film.blur > 0.0 {
            tools.lens.lay(&mut pass, plates);
        } else {
            whole(&mut pass, size, 0.0, BEHIND);
            scene(&mut pass, Part::Back, &show.views.main.1, false);
            whole(&mut pass, size, BEHIND, 1.0);
        }
        scene(&mut pass, Part::Front, &show.views.main.1, false);
        drop(pass);
        tools.lens.finish(encoder, plates, &film, to);
        true
    }

    /// The same one once more, from the beginning.
    pub fn rewind_intro(&mut self) {
        if let Some(show) = self.moments.intro.as_mut().and_then(|k| k.show.as_mut()) {
            show.scenery.rewind();
            show.actor.rewind();
            (show.t, show.begun) = (0.0, false);
        }
    }

    /// Nothing is on for a while: what is large goes. The tools stay.
    pub fn rest_intro(&mut self) {
        if let Some(kit) = &mut self.moments.intro {
            (kit.show, kit.plates, kit.asked) = (None, None, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::program::tests::sound;
    use crate::scene::COMMON;

    fn read(name: &str) -> Result<Vec<u8>, String> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        std::fs::read(root.join(name)).map_err(|e| e.to_string())
    }

    #[test]
    fn robots_and_guns_can_stand_in_another_light() {
        let wear = [COMMON, include_str!("../../shaders/wear.wgsl"), include_str!("../../shaders/made/wear.wgsl")];
        let body =
            [COMMON, include_str!("../../shaders/figures.wgsl"), include_str!("../../shaders/made/body_skin.wgsl")];
        let guns = include_str!("../../shaders/guns.wgsl");
        let gun =
            [COMMON, guns, include_str!("../../shaders/made/gun_skin.wgsl"), include_str!("../../shaders/gun.wgsl")];
        let custom =
            [COMMON, guns, include_str!("../../shaders/custom.wgsl"), include_str!("../../shaders/made/gun_far.wgsl")];
        let mut wrong = Vec::new();
        for (name, parts) in [("wear", &wear[..]), ("body", &body), ("gun", &gun), ("custom gun", &custom)] {
            let parts: Vec<_> = parts.iter().map(|p| text(p)).collect();
            assert!(parts.iter().any(|p| p.contains("return in_stone(")), "{name}");
            wrong.extend(sound(name, &parts.iter().map(String::as_str).collect::<Vec<_>>()));
        }
        wrong.extend(sound("scenery", &[&text(COMMON), scenery::TEXT]));
        wrong.extend(sound("lens", &[lens::TEXT]));
        let glow = glow::text();
        assert!(glow.contains("1.15, 2.15") && glow.contains("let c = tap(middle(at)"));
        wrong.extend(sound("glow", &[&glow]));
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn every_intro_has_all_that_it_speaks_of() {
        assert_eq!(intros().len(), 6);
        for intro in intros() {
            let pack: Pack<Head> = looks::pack(read, &format!("moments/intro.{}.pack", intro.id)).unwrap();
            assert_eq!(pack.head.sec, intro.sec, "{}", intro.id);
            let script = script::Script::new(pack);
            let mut now = vec![0.0; script.channels()];
            script.at(intro.sec, [1.0, 0.5, 0.2], &mut now);
            assert!(now.iter().all(|v| v.is_finite()), "{}", intro.id);
            let kinds = |kind| script.head.things.iter().filter(|t| t.kind == kind).count();
            let (flying, smoke) = (kinds(script::What::Bits), kinds(script::What::Smoke));
            assert!(script.thrown.iter().all(|t| t.which < flying), "{}", intro.id);
            assert!(script.puffs.iter().all(|p| p.which < smoke), "{}", intro.id);
            assert!(script.thrown.is_sorted_by(|a, b| a.t <= b.t) && script.puffs.is_sorted_by(|a, b| a.t <= b.t));
            for t in &script.head.things {
                assert!(t.at + 12 <= now.len() && t.geometry < script.head.shapes.len() as i32, "{}", intro.id);
            }
        }
    }
}
