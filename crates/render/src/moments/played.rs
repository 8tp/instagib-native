//! What happens to somebody on a page: the Locker and the Market play what one wears. It is drawn as
//! in a match, but under the page's own lamps and into the page's own picture, and there is only one
//! of it at a time.

use aim_gpu::Gpu;

use super::dying::{Classic, DyingKit};
use super::things::ThingKit;
use super::{Moments, Over};
use crate::figure::{Figure, Wreck};
use crate::make::Ground;
use crate::paper::{Paper, Papers};
use crate::rails::Beam;
use crate::scene::Renderer;
use crate::stock::Porter;

/// Somebody, and all there is around them just now.
#[derive(Clone, Copy)]
pub struct Played<'a> {
    /// Nobody, while they lie in pieces.
    pub who: Option<&'a Figure>,
    pub beams: &'a [Beam],
    pub wrecks: &'a [Wreck],
    pub paper: &'a Paper,
    pub moments: &'a Moments,
}

impl std::fmt::Debug for Played<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.debug_struct("Played").field("who", &self.who.is_some()).finish_non_exhaustive()
    }
}

/// What it is drawn with.
pub(crate) struct Stagehand {
    paper: Papers,
    dying: DyingKit,
    things: ThingKit,
}

impl Stagehand {
    pub fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout, samples: u32, body: Classic) -> Stagehand {
        Stagehand {
            paper: Papers::new(gpu, frame, samples, Ground::Page),
            dying: DyingKit::new(gpu, frame, samples, body, Ground::Page),
            things: ThingKit::new(gpu, frame, samples, Ground::Page),
        }
    }

    /// Before the picture. True when all they are made of is here.
    pub fn set(&mut self, gpu: &Gpu, porter: &Porter, now: &Played) -> bool {
        if let Some(who) = now.who {
            self.dying.want(gpu, porter, who.dress());
        }
        self.paper.set(gpu, now.paper);
        self.dying.set(gpu, &now.moments.dying);
        self.things.set(gpu, &now.moments.things);
        self.dying.sort()
    }

    pub fn draw_solid(&self, pass: &mut wgpu::RenderPass) {
        self.paper.draw_solid(pass);
        self.things.draw_solid(pass);
    }

    pub fn draw_dying(&self, pass: &mut wgpu::RenderPass) {
        self.dying.draw(pass, false);
    }

    pub fn draw_light(&self, pass: &mut wgpu::RenderPass) {
        self.paper.draw_light(pass);
        self.things.draw_light(pass);
    }
}

impl Renderer {
    /// A Parting Shot over a page that the world is not behind. `to` takes encoded bytes. True when its
    /// pictures are here.
    pub fn lay_over(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        to: &wgpu::TextureView,
        over: &Over,
    ) -> bool {
        let kit = &mut self.moments.over;
        kit.want(gpu, &self.porter, over.ready | over.parting.map_or(0, |(kind, _)| 1 << kind));
        let here = kit.sort();
        kit.set(gpu, over);
        kit.draw(encoder, to);
        here
    }
}
