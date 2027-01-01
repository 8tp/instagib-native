//! Whoever won, or whose play it was, alone over the whole window: from their hat to their belt, a little
//! right of the middle, lit the same on every map (`full` in `game/replay-stage.ts`). What is behind them
//! the page has drawn, and nothing of the world is.

use std::f32::consts::PI;

use aim_gpu::Gpu;
use bytemuck::Zeroable;

use crate::cloud::draw::Eye;
use crate::figure::{Dress, Figure};
use crate::frame::{Frame, NEAR, axes, halves, looking, with};
use crate::lit::{Crew, Lit, lamp_way, moved};
use crate::math::V3;
use crate::robot::people;
use crate::scene::Renderer;

/// What they mirror is turned this far against the lens: small lights, a dark gun. Here everything else is
/// turned instead.
const TURNED: f32 = -200.0 * PI / 180.0;
/// Up and down, in radians.
const FOV: f32 = 24.0 * PI / 180.0;
/// The smallest and the largest height of what they wear, in metres.
const TOPS: [f32; 2] = [1.86, 2.75];
/// Metres from the hat to the belt: as a rule, and with a tall hat.
const SPANS: [f32; 2] = [1.0, 1.3];
/// So far right of the middle of a window that is 1440 wide and 810 high.
const SIDE: f32 = 420.0;
const WINDOW: [f32; 2] = [1440.0, 810.0];
/// Nothing is ever seen of them left of this, in widths of the window.
const EMPTY: f32 = 0.3;
/// The way to the lamps, as the lens has it: to the right, back and up.
const KEY: V3 = [-3.2, 5.0, 4.6];
const RIM: V3 = [4.0, -4.5, 3.2];
/// Linear: 0xfff4e2 twice and 0xbcd6ff 1.9 times as bright, and what comes from above and below: white
/// and 0x3a3f4a, 0.62 times.
const KEY_LIGHT: V3 = [2.0, 1.8093, 1.521];
const RIM_LIGHT: V3 = [0.9555, 1.2776, 1.9];
const SKY: V3 = [0.62; 3];
const GROUND: V3 = [0.0262, 0.0308, 0.0425];
/// The least of a map's soft light.
const AROUND: f32 = 0.55;
/// The most that a surface mirrors where somebody is this large.
const MIRRORS: f32 = 0.7;

/// Told anew for each picture.
pub struct Solo<'a> {
    /// At the middle of the world, and turned like [`Solo::stands`].
    pub who: &'a Figure,
    /// How high it goes with all they wear, in metres.
    pub top: f32,
    /// So many heights of the window lower than where they belong.
    pub down: f32,
    /// So many times as far away.
    pub far: f32,
}

impl Solo<'_> {
    /// How somebody is turned who stands here.
    pub fn stands() -> f32 {
        PI + people().hero.turn + TURNED
    }

    fn frame(&self, size: (u32, u32), around: f32, sh: [f32; 9], (time, calm): (f32, bool)) -> Frame {
        let (w, h) = (size.0.max(1) as f32, size.1.max(1) as f32);
        let unit = (w / WINDOW[0]).min(h / WINDOW[1]);
        let top = self.top.clamp(TOPS[0], TOPS[1]);
        let span = ((top - 0.9) * 1.03).clamp(SPANS[0], SPANS[1]) * (h / WINDOW[1] / unit);
        let eye = top + 0.02 - (top - 1.62) * 0.35 - people().hero.low;
        // The lens stays level, and the picture is cut out around its middle.
        let (span, upper) = (span * self.far, top + 0.03 * self.far);
        let up = (eye - (upper - span / 2.0)) / span - self.down;

        let (half, aspect) = ((FOV / 2.0).tan(), w / h);
        let dist = span / 2.0 / half;
        let way = axes(TURNED, 0.0);
        let [right, above, forward] = way;
        let from_lens = |[x, back, y]: V3| std::array::from_fn(|i| right[i] * x - forward[i] * back + above[i] * y);
        let at = [-forward[0] * dist, eye, -forward[2] * dist];
        let (view, proj) = halves(at, way, half, aspect, NEAR);
        let mut frame = Frame {
            view_proj: looking(at, way, half, aspect, NEAR),
            view,
            proj,
            eye: with(at, time),
            right: with(right, 2.0 * half / h),
            up: with(above, h),
            forward: with(forward, f32::from(u8::from(calm))),
            sun_dir: lamp_way([0.0; 3], from_lens(KEY), aspect),
            sun: with(KEY_LIGHT, 1.0),
            fill_dir: lamp_way([0.0; 3], from_lens(RIM), 0.0),
            fill: with(RIM_LIGHT, 1.0),
            hemi_sky: with(SKY, 1.0),
            hemi_ground: with(GROUND, 1.0),
            range: [1e8, 2e8, 1.0, around.max(AROUND)],
            share: [1.0; 4],
            studio: sh.map(|v| [v, 0.0, 0.0, 0.0]),
            rim: [0.0, 0.0, 0.0, MIRRORS],
            ..Frame::zeroed()
        };
        moved(&mut frame, [2.0 * SIDE * unit / w, 2.0 * up]);
        frame
    }
}

pub(crate) struct SoloKit {
    lit: Lit,
    crew: Crew,
}

impl Renderer {
    /// These will stand there soon: everything that takes is made and fetched. True when it is here.
    pub fn expect_solo<'a>(&mut self, gpu: &Gpu, size: (u32, u32), all: impl Iterator<Item = &'a Dress>) -> bool {
        if self.moments.solo.is_none() {
            let lit = Lit::new(gpu, &self.frame, "alone", None);
            self.moments.solo = Some(Box::new(SoloKit { lit, crew: Crew::new(gpu, self, 1) }));
        }
        let samples = self.quality().samples;
        let fits = self.showcase.as_mut().is_some_and(|case| {
            case.tools.sort();
            case.fit(gpu, size, samples)
        });
        for dress in all {
            self.figures.want(gpu, &self.porter, dress, true);
            self.guns.shape(gpu, &self.porter, dress.gun.finish);
        }
        fits && self.guns.sort() & self.figures.sort()
    }

    /// Draws them over what `to` shows already, which takes encoded bytes. True when everything they wear
    /// is here.
    pub fn solo(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        to: &wgpu::TextureView,
        size: (u32, u32),
        now: &Solo,
        (time, calm): (f32, bool),
    ) -> bool {
        let mut all_here = self.expect_solo(gpu, size, std::iter::empty());
        let Some(mut kit) = self.moments.solo.take() else { return false };
        let frame = now.frame(size, self.around(), self.studio, (time, calm));
        // (Nothing here has a shadow, so it does not matter where the lamp stands.)
        kit.lit.tell(gpu, &frame, [0.0; 3]);
        let kits = (&mut self.figures, &mut self.guns, &self.porter);
        kit.crew.gather(gpu, kits, std::iter::once(now.who), Some(&Eye::of(&frame)), (time, calm));
        all_here &= self.guns.settled() && self.figures.settled();

        let kits = (&self.figures, &self.guns, &self.cloud_kit);
        if let Some((sheet, tools)) = self.showcase.as_ref().and_then(|c| c.sheet.as_ref().zip(c.tools.get(0))) {
            let x = (size.0 as f32 * EMPTY) as u32;
            let part = [x, 0, size.0 - x, size.1];
            let mut pass = sheet.begin(encoder);
            pass.set_scissor_rect(part[0], part[1], part[2], part[3]);
            pass.set_bind_group(0, &kit.lit.group, &[]);
            kit.crew.draw(kits, &mut pass);
            drop(pass);
            sheet.lay(encoder, to, wgpu::LoadOp::Load, &tools.overs[1], part);
        }
        self.moments.solo = Some(kit);
        all_here
    }
}
