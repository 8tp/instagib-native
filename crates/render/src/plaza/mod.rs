//! The Drive-in, apart from its walls, which are a map like any other: shapes in the light of that map, marks
//! and puddles, the big screen with its film and the shadows on it, the market's cars, and whatever comes and
//! goes there.
//!
//! Nothing in here knows what happens. Before each picture the game says what there is ([`Town`]), who may
//! stand in the film's light ([`Caster`]) and, when it is another one, what the screen shows. The games hall's
//! digits come from a sheet of ours; every other picture from pages the game paints ([`Plaza::paint`]).

mod cards;
mod cars;
mod crates;
mod files;
mod flats;
mod folk;
mod ground;
mod page;
mod pipe;
mod shade;
mod small;
mod statue;
mod still;

use aim_gpu::Gpu;
use ig_pack::Rgb;

pub use cards::Card;
pub use cars::Car;
pub use crates::Crate;
pub use files::{Files, Kind, Piece};
pub use flats::{Flat, How, Sheet};
pub use folk::{Kept, Layers, Local, Moment};
pub use page::PAGE;
pub use shade::Caster;
pub use small::Small;

use crate::driver::GunNow;
use crate::figure::Figure;
use crate::figures::{FigureBatch, FigureKit};
use crate::guns::{GunBatch, GunKit};
use crate::looks::GunLook;
use crate::make::{Picture, both, picture};
use crate::math::Mat4;
use crate::stock::Porter;

/// A place and a tint.
const TINTED: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: 6 * 4,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
};
/// A place, and another in a picture.
const PAINTED: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: 5 * 4,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2],
};
/// Our own robots, and whoever has left in the middle of a battle.
const MOST_LOCALS: usize = 16;
/// Robots that stand there as things.
const MOST_STATUES: usize = 8;
const MOST_GUNS: usize = 4;

/// What all parts of it are made with.
struct Kit<'a> {
    gpu: &'a Gpu,
    frame: &'a wgpu::BindGroupLayout,
    samples: u32,
    /// Not on a slow machine.
    rich: bool,
    smooth: wgpu::Sampler,
}

/// A gun nobody holds.
#[derive(Clone, Copy, Debug)]
pub struct Shown {
    pub gun: GunLook,
    pub rail: Rgb,
    pub at: Mat4,
}

/// Everything that is there just now and may be another in the next picture.
#[derive(Debug, Default)]
pub struct Town {
    /// The games hall is open.
    pub games: bool,
    /// The film runs; otherwise a still of it hangs there.
    pub film: bool,
    pub cars: Vec<Car>,
    pub small: Vec<Small>,
    pub flats: Vec<Flat>,
    pub crates: Vec<Crate>,
    /// Ring by ring, from the back to the front.
    pub cards: Vec<Card>,
    /// Whoever no match has: our own robots and those who have left.
    pub folk: Vec<Local>,
    /// Robots that nobody is, as they stand by now.
    pub statues: Vec<Figure>,
    pub guns: Vec<Shown>,
}

impl Town {
    /// For the next picture. The robots stay: they move on from where they are.
    pub fn clear(&mut self) {
        self.cars.clear();
        self.small.clear();
        self.flats.clear();
        self.crates.clear();
        self.cards.clear();
        self.guns.clear();
    }
}

pub struct Plaza {
    still: still::Still,
    ground: ground::Ground,
    shade: shade::Shade,
    cars: cars::Cars,
    smalls: small::Smalls,
    flats: flats::Flats,
    crates: crates::Crates,
    cards: cards::Cards,
    press: page::Press,
    /// Those with a shadow, and the others.
    folk: [FigureBatch; 2],
    statues: FigureBatch,
    guns: GunBatch,
    games: bool,
}

/// What of the renderer's the town is drawn with too.
pub(crate) struct Others<'a> {
    pub figures: &'a mut FigureKit,
    pub guns: &'a mut GunKit,
    pub porter: &'a Porter,
}

impl Plaza {
    /// `light`: the light that is baked for the map. `bind`: the group of a picture's numbers, for the lens.
    pub(crate) fn new(
        gpu: &Gpu,
        frame: &wgpu::BindGroupLayout,
        (samples, rich): (u32, bool),
        light: &wgpu::TextureView,
        files: &Files,
        (figures, guns): (&FigureKit, &GunKit),
        bind: impl Fn(&wgpu::Buffer) -> wgpu::BindGroup,
    ) -> Plaza {
        let smooth = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("plaza"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        });
        let kit = Kit { gpu, frame, samples, rich, smooth };
        let head = &files.scenery.head;
        let shade = shade::Shade::new(gpu, &head.screen, rich, figures, bind);
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let pixels = &soaked(files.scenery.bytes(head.corner.pixels));
        let corner = picture(gpu, "plaza corner", Picture { size: head.corner.size, format, mips: true, pixels });
        let cars = || cars::Cars::new(&kit, &files.cars);
        let ground = || ground::Ground::new(&kit, &files.scenery, &shade.view);
        let battle = || (crates::Crates::new(&kit, &files.battle), cards::Cards::new(&kit, &files.battle));
        let rest = || (still::Still::new(&kit, &files.scenery, light), small::Smalls::new(&kit, &files.small));
        let (cars, (ground, ((crates, cards), (still, smalls)))) = both(cars, || both(ground, || both(battle, rest)));
        Plaza {
            still,
            ground,
            shade,
            cars,
            smalls,
            flats: flats::Flats::new(&kit, &corner),
            crates,
            cards,
            press: page::Press::new(gpu),
            folk: [figures.batch(gpu, MOST_LOCALS), figures.batch(gpu, MOST_LOCALS)],
            statues: figures.batch(gpu, MOST_STATUES),
            guns: guns.batch(gpu, MOST_GUNS),
            games: true,
        }
    }

    /// Paints a page anew, `size` pixels large, as [`page::Press::paint`]. Flats and cards show it by its
    /// number.
    pub fn paint<B>(
        &mut self,
        gpu: &Gpu,
        page: (u8, [u32; 2]),
        brush: &mut B,
        ready: impl FnOnce(&mut B, &mut wgpu::CommandEncoder),
        draw: impl FnOnce(&mut B, &mut wgpu::RenderPass),
    ) {
        let which = usize::from(page.0);
        if self.press.paint(gpu, (which, page.1), brush, ready, draw)
            && let Some(view) = self.press.view(which)
        {
            self.flats.page(gpu, which, view);
            self.cards.page(gpu, which, view);
        }
    }

    /// What hangs on the screen while no film runs: RGBA as it is in its file.
    pub fn still(&mut self, gpu: &Gpu, size: [u32; 2], pixels: &[u8]) {
        self.ground.still(gpu, &self.shade.view, size, pixels);
    }

    /// The film's picture of now, whenever it is another one.
    pub fn film(&mut self, gpu: &Gpu, size: [u32; 2], pixels: &[u8]) {
        self.ground.film(gpu, &self.shade.view, size, pixels);
    }

    /// Is there light of the film on somebody whose feet are here?
    pub fn lights(&self, feet: [f32; 3]) -> bool {
        self.shade.lights(feet)
    }

    /// `time`, `calm`: as in the scene. `dt`: seconds since the last picture.
    pub(crate) fn set(
        &mut self,
        gpu: &Gpu,
        with: Others,
        casters: &[Caster],
        town: &Town,
        (time, dt, calm): (f32, f32, bool),
    ) {
        let Others { figures, guns, porter } = with;
        self.shade.set(gpu, figures, porter, casters, dt);
        self.games = town.games;
        self.ground.set(gpu, town.games, town.film, self.shade.cast > 0);
        self.cars.set(gpu, &town.cars);
        self.smalls.set(gpu, &town.small);
        self.flats.set(gpu, &town.flats);
        self.folk.iter_mut().for_each(FigureBatch::clear);
        for l in town.folk.iter().filter(|l| l.shown).take(MOST_LOCALS) {
            figures.want(gpu, porter, l.figure.dress(), false);
            self.folk[usize::from(!l.casts)].add(gpu, figures, porter, &l.figure, true);
        }
        self.folk.iter_mut().for_each(|b| b.write(gpu));
        self.statues.clear();
        for f in town.statues.iter().take(MOST_STATUES) {
            figures.want(gpu, porter, f.dress(), f.close);
            self.statues.add(gpu, figures, porter, f, true);
        }
        self.statues.write(gpu);
        self.crates.set(gpu, &town.crates);
        self.cards.set(gpu, &town.cards);
        self.guns.clear();
        for s in town.guns.iter().take(MOST_GUNS) {
            let shape = guns.shape(gpu, porter, s.gun.finish);
            self.guns.add(shape, GunNow::theirs(s.at, &s.gun, s.rail, 9.0, time, calm));
        }
        self.guns.sort();
        self.guns.write(gpu);
    }

    /// Before the scene: the shadows on the screen.
    pub(crate) fn draw_cast(&self, encoder: &mut wgpu::CommandEncoder, figures: &FigureKit) {
        self.shade.draw(encoder, figures);
    }

    pub(crate) fn draw_shadow(&self, pass: &mut wgpu::RenderPass, figures: &FigureKit) {
        self.still.draw_shadow(pass);
        self.folk[0].draw(figures, pass, true);
        self.crates.draw(pass, true);
    }

    /// After the walls, before whoever walks there.
    pub(crate) fn draw_solid(&self, pass: &mut wgpu::RenderPass, figures: &FigureKit, guns: &GunKit) {
        self.still.draw(pass, self.games);
        self.cars.draw(pass);
        self.smalls.draw(pass, false);
        self.flats.draw(pass, true);
        self.crates.draw(pass, false);
        self.folk.iter().for_each(|b| b.draw(figures, pass, false));
        self.statues.draw(figures, pass, false);
        self.guns.draw(guns, pass, false);
        self.ground.draw(pass);
    }

    /// After everything solid.
    pub(crate) fn draw_light(&self, pass: &mut wgpu::RenderPass) {
        self.still.draw_words(pass, self.games);
        self.ground.draw_beam(pass);
        self.smalls.draw(pass, true);
        self.cards.draw(pass);
        self.flats.draw(pass, false);
    }
}

/// A picture whose colours carry their alpha: nothing dark comes in at its edges when it is made smaller.
fn soaked(pixels: &[u8]) -> Vec<u8> {
    let mut all = pixels.to_vec();
    for p in all.as_chunks_mut::<4>().0 {
        let a = f32::from(p[3]) / 255.0;
        // (As light the alpha is its 2.2nd root on a screen: close enough for an edge.)
        let k = a.powf(1.0 / 2.2);
        for v in &mut p[..3] {
            *v = (f32::from(*v) * k + 0.5) as u8;
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use crate::map::WALLS;
    use crate::scene::COMMON;

    // On a card a mistake in one of these says no more than that there is one.
    #[test]
    fn every_shader_is_one() {
        let robots = concat!(include_str!("../shaders/figures.wgsl"), include_str!("../shaders/made/body_skin.wgsl"));
        let all = [
            ("walls", WALLS, ""),
            ("still", include_str!("shaders/still.wgsl"), ""),
            ("film", include_str!("shaders/film.wgsl"), ""),
            ("cars", robots, include_str!("shaders/cars.wgsl")),
            ("small", include_str!("shaders/small.wgsl"), ""),
            ("flats", include_str!("shaders/flats.wgsl"), ""),
            ("crates", include_str!("shaders/crates.wgsl"), ""),
            ("cards", &super::cards::text(7), ""),
        ];
        for (name, one, two) in all {
            let text = [COMMON, one, two].concat();
            if let Err(e) = wgpu::naga::front::wgsl::parse_str(&text) {
                panic!("{name}: {}", e.emit_to_string(&text));
            }
        }
        let page = include_str!("shaders/page.wgsl");
        if let Err(e) = wgpu::naga::front::wgsl::parse_str(page) {
            panic!("page: {}", e.emit_to_string(page));
        }
    }
}
