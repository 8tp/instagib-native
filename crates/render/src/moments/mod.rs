//! What is only there for a moment: how robots fall apart for each finisher, what a spawn and a kill
//! throw about, and what whoever got us leaves on our picture. All of it is made when the renderer
//! is, so that nothing of it is made in the middle of a match. Whoever plays says what there is now
//! ([`Moments`]); without that there is nothing.

pub mod clips;
mod dying;
mod grade;
pub mod intro;
mod over;
mod played;
mod row;
mod tables;
mod things;

use aim_gpu::Gpu;
use ig_pack::{Character, Pack};

use crate::figure::Dress;
use crate::make::Ground;
use crate::stock::{Porter, Shelf};
pub use dying::{BANDS, Dying, Fate};
pub(crate) use grade::Graded;
pub use played::Played;
pub(crate) use played::Stagehand;
pub use row::{Block, MOST_FLAKES, MOST_IN_ROW, Row, RowLight};
pub use tables::{Made, Motion, SPOTS, Spot, Tables, Tear, Timing, tables};
pub use things::{Bolt, Form, JOINTS, Things};

/// Told anew each frame.
#[derive(Default)]
pub struct Moments {
    pub dying: Vec<Dying>,
    pub things: Things,
    pub over: Over,
    pub carry: clips::Carry,
}

/// What lies over the whole picture, or changes it.
#[derive(Clone, Copy, Debug)]
pub struct Over {
    /// 1 as ever, 0 black.
    pub light: f32,
    /// How far the colours are gone out of the world, and how dark its edges are, 0 to 1.
    pub gone: f32,
    pub fly: f32,
    /// What whoever got us left on our screen, by its number, and the seconds since.
    pub parting: Option<(u8, f32)>,
    /// Theirs, as the screen has it.
    pub color: [f32; 3],
    pub calm: bool,
    /// Nothing that has to be mixed with the picture.
    pub low: bool,
    /// The camera leans, in radians.
    pub roll: f32,
    /// The last of the people is us, and keeps its colours.
    pub us: bool,
    /// What may come, a bit for each kind: it is made ready.
    pub ready: u16,
    /// How many times wider than high the picture is. Filled in by the renderer.
    pub aspect: f32,
}

impl Default for Over {
    fn default() -> Over {
        Over {
            light: 1.0,
            gone: 0.0,
            fly: 0.0,
            parting: None,
            color: [1.0; 3],
            calm: false,
            low: false,
            roll: 0.0,
            us: false,
            ready: 0,
            aspect: 16.0 / 9.0,
        }
    }
}

impl Moments {
    /// All that flies and falls: it is told anew for each picture. The gun stays as it is held.
    pub fn clear(&mut self) {
        self.dying.clear();
        self.things.clear();
        self.over = Over::default();
    }
}

/// What they are drawn with.
pub struct MomentsKit {
    dying: dying::DyingKit,
    things: things::ThingKit,
    grade: grade::GradeKit,
    over: over::OverKit,
    now: Over,
    carry: clips::Carry,
    /// After a match.
    row: Option<Box<row::RowKit>>,
    /// From the first one on that somebody wears.
    pub(crate) intro: Option<Box<intro::IntroKit>>,
    row_pipes: Shelf<row::RowPipes>,
    /// From the first replay on.
    pub(crate) solo: Option<Box<crate::solo::SoloKit>>,
}

impl MomentsKit {
    pub(crate) fn new(
        gpu: &Gpu,
        frame: &wgpu::BindGroupLayout,
        (format, samples): (wgpu::TextureFormat, u32),
        body: &Pack<Character>,
    ) -> MomentsKit {
        MomentsKit {
            dying: dying::DyingKit::new(gpu, frame, samples, dying::classic(gpu, body), Ground::Match),
            things: things::ThingKit::new(gpu, frame, samples, Ground::Match),
            grade: grade::GradeKit::new(gpu, samples),
            over: over::OverKit::new(gpu, format),
            now: Over::default(),
            carry: clips::Carry::default(),
            row: None,
            intro: None,
            row_pipes: Shelf::new(1),
            solo: None,
        }
    }

    /// What a page shares with a match.
    pub(crate) fn for_pages(&self) -> dying::Classic {
        self.dying.classic()
    }

    /// Before each picture.
    pub fn tell(&mut self, gpu: &Gpu, now: &Moments) {
        self.dying.set(gpu, &now.dying);
        self.things.set(gpu, &now.things);
        (self.now, self.carry) = (now.over, now.carry);
    }

    /// The window has another size: this is its picture, while it is light.
    pub(crate) fn fit(&mut self, gpu: &Gpu, size: (u32, u32), light: &wgpu::TextureView) {
        self.now.aspect = size.0 as f32 / size.1.max(1) as f32;
        self.grade.fit(gpu, size, light);
    }

    /// What lies over this picture.
    pub(crate) fn lay(&mut self, gpu: &Gpu, porter: &Porter, aspect: f32) {
        self.now.aspect = aspect;
        self.over.want(gpu, porter, self.now.ready);
        self.over.set(gpu, &self.now);
        self.grade.set(gpu, &self.now);
    }

    /// For whoever draws our own gun.
    pub fn carry(&self) -> &clips::Carry {
        &self.carry
    }

    /// How far the camera leans.
    pub(crate) fn roll(&self) -> f32 {
        self.now.roll
    }

    /// Somebody in these clothes is here.
    pub(crate) fn want(&mut self, gpu: &Gpu, porter: &Porter, dress: &Dress) {
        self.dying.want(gpu, porter, dress);
    }

    /// Takes in what was fetched. True when nothing more is on its way.
    pub(crate) fn sort(&mut self) -> bool {
        // (Whatever happens, the match does not wait for what lies over it.)
        self.over.sort();
        self.dying.sort()
    }

    pub(crate) fn draw_shadow(&self, pass: &mut wgpu::RenderPass) {
        self.dying.draw(pass, true);
    }

    /// The last of the people is us.
    pub(crate) fn sees_us(&self) -> bool {
        self.now.us
    }

    pub(crate) fn graded(&self) -> Graded {
        self.grade.graded()
    }

    /// Over the world, before what keeps its colours.
    pub(crate) fn draw_grade(&self, pass: &mut wgpu::RenderPass) {
        self.grade.draw(pass);
    }

    pub(crate) fn swallow(&self, encoder: &mut wgpu::CommandEncoder, light: &wgpu::TextureView) {
        self.grade.swallow(encoder, light);
    }

    /// Over the finished picture, and under everything that is written on it.
    pub(crate) fn draw_over(&self, encoder: &mut wgpu::CommandEncoder, to: &wgpu::TextureView) {
        self.over.draw(encoder, to);
    }

    /// Before the players: none of it ever hides one.
    pub(crate) fn draw_solid(&self, pass: &mut wgpu::RenderPass) {
        self.things.draw_solid(pass);
    }

    /// After the players, and never over one of them.
    pub(crate) fn draw_dying(&self, pass: &mut wgpu::RenderPass) {
        self.dying.draw(pass, false);
    }

    /// After everything solid.
    pub(crate) fn draw_light(&self, pass: &mut wgpu::RenderPass) {
        self.things.draw_light(pass);
    }
}
