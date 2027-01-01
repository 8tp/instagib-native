//! What a page shows in three dimensions: robots, guns, things to wear, shots, cases and cars, each
//! lit and looked at as in the web game's studio (`src/screens/stage/studio.ts`). They are drawn
//! over what is behind the page and before the page itself.

use std::f32::consts::PI;

use aim_gpu::Gpu;
use aim_ui::geom::{Rect, rect};
use ig_items::{Loadout, Look, Slot};
use ig_render::{
    Beam, Camera, Dress, Exhibit, Figure, GunLook, MOST_SHOWN, Renderer, Subject, Thing, Trigger, joined, people,
    placed,
};
use ig_shell::{Doll, Shown};

use crate::people::{SKINS, Worn, worn};
use crate::show::linear;

/// A robot without a hat, in metres: that much is as high as its place on the page.
const TALL: f32 = 1.86;
/// What is seen around it, for hats, wings and guns: below the soles, above them, to both sides.
const AROUND: [f32; 3] = [0.5, 2.8, 2.0];
/// From where a robot is looked at.
const ROBOT: Camera = Camera { look: [0.0, 0.0, 0.0], dist: 6.4, up: 0.32, fov: 0.0, roll: 0.0 };
/// How it stands when nobody turned it (`places.ts`).
const STANDS: f32 = PI - 0.3;
/// What is not worn by anybody is as grey as in the pictures of the shop: #c3ccda.
const GREY: &str = "c3ccda";
/// A taunt that is shorter is shown twice.
const SHORT: f32 = 2.8;
/// A new robot has stood there for a while.
const SETTLED: u32 = 30;
const SEED: f32 = 0.3;

/// What one place of a page remembers from picture to picture.
struct Stand {
    who: Figure,
    camera: Camera,
    /// In pixels of the page, and the part of it that may be drawn on.
    at: Rect,
    within: Rect,
    part: Part,
    /// The taunt that was asked for, how long the page says it goes on, and when it ends.
    act: Option<(u8, f32, f32)>,
}

enum Part {
    Robot,
    /// Only what it has on.
    Worn,
    Gun(f32, GunLook),
    Beam(Beam),
    Car(String, f32),
    Case(String, f32, f32),
}

#[derive(Default)]
pub struct Dolls {
    stands: Vec<Stand>,
    shown: usize,
    time: f32,
    calm: bool,
}

fn camera(look: [f32; 3], dist: f32, up: f32, fov: f32) -> Camera {
    Camera { look, dist, up, fov: fov.to_radians(), roll: 0.0 }
}

/// Our own place for a robot is as high as it is; the picture reaches further.
fn robot_frame(d: &Doll) -> (Camera, Rect, Rect) {
    let Rect { x, y, w, h } = d.at;
    let metre = h / TALL * d.near;
    let [below, above, side] = AROUND;
    let (middle, half) = ((above - below) / 2.0, (above + below) / 2.0);
    let soles = y + h / 2.0 + h / 2.0 * d.near;
    let at = rect(x + w / 2.0 - side * metre, soles - above * metre, side * 2.0 * metre, half * 2.0 * metre);
    let fov = 2.0 * (half / ROBOT.dist).atan();
    let within = if d.near == 1.0 { at } else { d.at };
    (Camera { look: [0.0, middle, 0.0], fov, ..ROBOT }, at, within)
}

/// As large as it fits into its place, `wide` times as wide as high.
fn framed(d: &Doll, wide: f32) -> Rect {
    let high = d.at.h.min(d.at.w / wide) * d.near;
    let middle = d.at.center();
    rect(middle.x - high * wide / 2.0, middle.y - high / 2.0, high * wide, high)
}

/// From where a hat, a mask or something on a back is looked at, and how it is turned.
fn thing_frame(id: &str) -> (Camera, f32) {
    match id.split('.').next() {
        Some("face") => (camera([0.0, 1.66, 0.0], 1.05, 0.08, 26.0), PI - 0.4),
        // A small thing between the shoulders: seen from nearer than a cape.
        Some("back") if id == "back.windup" => (camera([0.0, 1.36, 0.12], 1.75, 0.3, 26.0), 0.95),
        Some("back") => (camera([0.0, 1.2, 0.0], 3.0, 0.18, 26.0), -0.45),
        _ => (camera([0.0, 1.95, 0.0], 1.5, 0.18, 26.0), PI - 0.45),
    }
}

fn wearing(slot: Slot, look: &Look) -> Worn {
    let mut looks = Loadout::default();
    looks.set(slot, Some(look.clone()));
    worn(&looks, "")
}

/// What the robot of a place wears, if there is one.
fn dressed(what: &Shown) -> Dress {
    let bare = || Dress::plain(linear(GREY), [0.0; 3]);
    match what {
        Shown::Robot { looks, skin, .. } => {
            let hex = format!("{:06x}", SKINS[skin % SKINS.len()].1);
            worn(looks, "").seen(None, None, linear(&hex))
        }
        Shown::Thing(look) => {
            ig_items::item(&look.id).map_or_else(bare, |i| wearing(i.slot, look).seen(None, None, linear(GREY)))
        }
        _ => bare(),
    }
}

impl Stand {
    fn new(d: &Doll) -> Stand {
        let who = Figure::new(&dressed(&d.what), SEED, false);
        let (at, camera) = (d.at, ROBOT);
        let mut new = Stand { who, camera, at, within: at, part: Part::Robot, act: None };
        new.who.close = true;
        new.show(d);
        for _ in 0..SETTLED {
            new.step(d, 1.0 / 60.0, false);
        }
        new
    }

    /// Takes over what the page wants to have here now.
    fn show(&mut self, d: &Doll) {
        self.who.wear(&dressed(&d.what));
        (self.at, self.within) = (d.at, d.at);
        self.part = match &d.what {
            Shown::Robot { .. } => {
                (self.camera, self.at, self.within) = robot_frame(d);
                Part::Robot
            }
            Shown::Thing(look) => {
                (self.camera, _) = thing_frame(&look.id);
                self.at = framed(d, 1.0);
                Part::Worn
            }
            Shown::Gun(look) => {
                (self.camera, self.at) = (camera([0.0; 3], 2.6, 0.3, 20.0), framed(d, 2.0));
                let slot = if look.id.starts_with("mark.") { Slot::Mark } else { Slot::Finish };
                Part::Gun(d.turn, wearing(slot, look).dress.gun)
            }
            Shown::Beam(look, far) => {
                (self.camera, self.at) = (camera([0.0; 3], 5.2, 0.0, 20.0), framed(d, 2.0));
                let (life, look) = (Beam::lasts(false, false), wearing(Slot::Beam, look).rail);
                let (from, to) = ([-1.5, -0.42, 0.3], [1.5, 0.42, -0.3]);
                Part::Beam(Beam { from, to, age: far.clamp(0.0, 1.0) * life, look, ours: false, life, seed: SEED })
            }
            Shown::Car(look) => {
                (self.camera, self.at) = (camera([0.0, 0.85, 0.0], 13.0, 2.6, 20.0), framed(d, 1.6));
                Part::Car(look.id.clone(), d.turn)
            }
            Shown::Case(id, open) => {
                (self.camera, self.at) = (camera([0.0, 0.44, 0.0], 3.9, 0.9, 22.0), framed(d, 320.0 / 260.0));
                Part::Case(id.clone(), *open, d.turn)
            }
        };
    }

    fn step(&mut self, d: &Doll, dt: f32, calm: bool) {
        match &d.what {
            Shown::Robot { doing, .. } => {
                self.taunt(doing.as_ref(), dt);
                self.who.stand([0.0; 3], STANDS + d.turn, true, calm, dt);
            }
            Shown::Thing(look) => self.who.stand([0.0; 3], thing_frame(&look.id).1 + d.turn, false, calm, dt),
            _ => {}
        }
    }

    /// Once from its beginning, and a short one twice. The page says since when it wants it: when
    /// that begins anew, so does the taunt.
    fn taunt(&mut self, doing: Option<&(String, f32)>, dt: f32) {
        let Some((id, since)) = doing else {
            if self.act.take().is_some() {
                self.who.taunt(None, 0.0);
            }
            return;
        };
        let which = people().taunt(id);
        match &mut self.act {
            Some((was, before, left)) if *was == which && *since >= *before => {
                *before = *since;
                if *left > 0.0 {
                    *left -= dt;
                    if *left <= 0.0 {
                        self.who.taunt(None, 0.0);
                    }
                }
            }
            _ => {
                let lasts = people().taunt_lasts(which);
                self.act = Some((which, *since, if lasts < SHORT { lasts * 2.0 } else { lasts }));
                self.who.taunt(Some(which), 0.0);
            }
        }
    }

    fn exhibit(&self, scale: f32) -> Exhibit<'_> {
        let pixels = |r: Rect| [r.x, r.y, r.w, r.h].map(|v| v * scale);
        Exhibit { at: pixels(self.at), within: pixels(self.within), camera: self.camera, what: self.subject() }
    }

    fn subject(&self) -> Subject<'_> {
        let turned = |yaw| placed([0.0; 3], [0.0, yaw, 0.0], 1.0);
        match &self.part {
            Part::Robot => Subject::Robot { who: &self.who, body: true },
            Part::Worn => Subject::Robot { who: &self.who, body: false },
            Part::Gun(turn, look) => {
                let pivot = placed([0.0; 3], [0.26, 1.12 + turn, -0.1], 1.0);
                let place = joined(&pivot, &placed([0.0, 0.0, 0.23], [0.0; 3], 1.0));
                Subject::Gun { place, look: *look, trigger: Trigger::READY }
            }
            Part::Beam(beam) => Subject::Beam(*beam),
            Part::Car(id, turn) => {
                Subject::Thing { place: turned(PI - 0.72 + turn), what: Thing::Car(id, linear(GREY)) }
            }
            Part::Case(id, open, turn) => Subject::Thing { place: turned(turn - 0.5), what: Thing::Case(id, *open) },
        }
    }
}

impl Dolls {
    /// Once a frame, with what the page has just asked for. `dt` in seconds.
    pub fn step(&mut self, dolls: &[Doll], dt: f32, calm: bool) {
        (self.time, self.calm) = (self.time + dt, calm);
        self.shown = dolls.len().min(MOST_SHOWN);
        for (i, d) in dolls[..self.shown].iter().enumerate() {
            match self.stands.get_mut(i) {
                Some(stand) => {
                    stand.show(d);
                    stand.step(d, dt, calm);
                }
                None => self.stands.push(Stand::new(d)),
            }
        }
    }

    /// Nothing of the next page is as it was on this one.
    pub fn clear(&mut self) {
        self.stands.clear();
        self.shown = 0;
    }

    /// Over what `to` shows, which takes encoded bytes and has `size` pixels, `scale` of them for one
    /// of the page's. True when everything they wear is here: until then a picture is not complete.
    pub fn draw(
        &self,
        world: &mut Renderer,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        to: &wgpu::TextureView,
        size: (u32, u32),
        scale: f32,
    ) -> bool {
        if self.shown == 0 {
            return true;
        }
        let shown: Vec<Exhibit> = self.stands[..self.shown].iter().map(|s| s.exhibit(scale)).collect();
        world.show(gpu, encoder, to, size, &shown, (self.time, self.calm))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With `DOLLS=folder` the picture is kept there, for looking at it.
    #[test]
    fn everything_a_page_can_ask_for_is_drawn_in_its_place() {
        let (size, scale) = ((1440, 810), 1.0);
        let gpu = Gpu::headless().unwrap();
        ig_render::read_with(crate::world::read);
        let assets = crate::picture::assets().unwrap();
        let mut world = Renderer::new(&gpu, aim_gpu::ENCODED, &assets, ig_render::Quality::HIGH);
        let look = |id: &str| Look { id: id.into(), ..Look::default() };
        let mut looks = Loadout::default();
        for id in ["hat.wizard", "face.shades", "back.cape.royal", "dye.kintsugi", "body.chunk", "gun.dragon"] {
            looks.set(ig_items::item(id).unwrap().slot, Some(look(id)));
        }
        let doll =
            |x: f32, y: f32, w: f32, h: f32, what: Shown| Doll { at: rect(x, y, w, h), what, turn: 0.0, near: 1.0 };
        let robot =
            |doing: Option<&str>| Shown::Robot { looks: looks.clone(), skin: 2, doing: doing.map(|d| (d.into(), 0.0)) };
        let all = [
            doll(60.0, 250.0, 500.0, 500.0, robot(None)),
            doll(520.0, 400.0, 350.0, 350.0, robot(Some("emote.wave"))),
            doll(900.0, 40.0, 200.0, 200.0, Shown::Thing(look("hat.crown"))),
            doll(1150.0, 40.0, 200.0, 200.0, Shown::Thing(look("back.katana"))),
            doll(900.0, 280.0, 240.0, 120.0, Shown::Gun(look("gun.tesla"))),
            doll(1160.0, 280.0, 240.0, 120.0, Shown::Beam(look("rail.crimson"), 0.1)),
            doll(900.0, 480.0, 240.0, 200.0, Shown::Car(look("car.muscle"))),
            doll(1160.0, 480.0, 240.0, 200.0, Shown::Case("hat".into(), 0.0)),
        ];
        let mut dolls = Dolls::default();
        let target = aim_gpu::Target::new(&gpu, size.0, size.1);
        let began = std::time::Instant::now();
        for frame in 0.. {
            dolls.step(&all, 1.0 / 20.0, false);
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            let pass = wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.encoded,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            };
            drop(encoder.begin_render_pass(&pass));
            let here = dolls.draw(&mut world, &gpu, &mut encoder, &target.encoded, size, scale);
            let work = gpu.queue.submit([encoder.finish()]);
            // A card made of software needs seconds for what others do in a millisecond: one frame at a time.
            let timeout = Some(std::time::Duration::from_secs(30));
            let wait = wgpu::PollType::Wait { submission_index: Some(work), timeout };
            gpu.device.poll(wait).expect("one frame in half a minute");
            assert!(began.elapsed().as_secs() < 120, "what they wear never came");
            if here && frame > 12 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        gpu.check().unwrap();
        if let Some(folder) = std::env::var_os("DOLLS") {
            target.save_png(&gpu, &std::path::Path::new(&folder).join("dolls.png")).unwrap();
        }
        let seen = target.read(&gpu).unwrap();
        for d in &all {
            let inside = |i: usize| {
                d.at.contains(aim_ui::geom::vec2((i % size.0 as usize) as f32, (i / size.0 as usize) as f32))
            };
            let lit = seen.chunks(4).enumerate().filter(|(i, p)| inside(*i) && p[..3].iter().any(|v| *v > 40)).count();
            assert!(lit as f32 > d.at.w * d.at.h * 0.01, "{:?}: {lit} pixels", d.what);
        }
    }
}
