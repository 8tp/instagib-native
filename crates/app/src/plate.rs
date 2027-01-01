//! The picture before the first one. Windows takes seconds to make the shaders of a match ready, and whoever has
//! started the game would think for so long that nothing came of it.

use std::time::Duration;

use aim_gpu::{Gpu, Presenter};
use aim_ui::Ui;
use aim_ui::prelude::*;

use crate::kit::{self, BRIGHT, DIM, NIGHT};

/// Where it takes no longer, the game itself is the first thing to be seen.
pub const SOON: Duration = Duration::from_millis(300);

/// Draws it, for a window that has this size.
pub fn show(gpu: &Gpu, presenter: &mut Presenter, (ui, paint): (&mut Ui, &mut aim_ui::Renderer)) -> Result<(), String> {
    // Twice: words are measured in the first and stand in the second.
    for _ in 0..2 {
        ui.invalidate();
        ui.frame(0.0, |ui| {
            col().cover().center().align(Align::Center).gap(10.0).inert().show(ui, |ui| {
                text("Instagib Arena", kit::LABEL_L).color(BRIGHT).show(ui);
                text("Getting ready…", kit::TEXT).color(DIM).show(ui);
            });
        });
    }
    // No window to draw on just now: then nobody sees it.
    let Some(frame) = presenter.begin().map_err(|e| e.to_string())? else { return Ok(()) };
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    paint.prepare(&gpu.device, &gpu.queue, &mut encoder, ui);
    let night = wgpu::Color { r: f64::from(NIGHT.r), g: f64::from(NIGHT.g), b: f64::from(NIGHT.b), a: 1.0 };
    paint.render(&mut encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("plate"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &frame.encoded,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(night), store: wgpu::StoreOp::Store },
        })],
        ..Default::default()
    }));
    presenter.finish(frame, encoder.finish());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use aim_gpu::Policy;
    use aim_ui::Options;

    #[test]
    fn it_says_that_something_comes() {
        let Ok(gpu) = Gpu::headless() else { return };
        let size = (960, 540);
        let mut presenter = Presenter::offscreen(&gpu, size, Policy::Uncapped { cap: None });
        let mut ui = Ui::new(Options { system_fonts: false });
        ui.set_theme(kit::theme());
        ui.set_window(size.0, size.1, kit::scale(size.0, size.1));
        let mut paint = aim_ui::Renderer::new(&gpu.device, presenter.format());
        show(&gpu, &mut presenter, (&mut ui, &mut paint)).unwrap();
        let seen = presenter.offscreen_target().unwrap().read(&gpu).unwrap();
        let bright = |from: usize, to: usize| {
            let rows = seen.chunks(size.0 as usize * 4).skip(from).take(to - from);
            rows.flat_map(|row| row.chunks(4)).filter(|p| p[1] > 120).count()
        };
        assert!(bright(200, 340) > 200, "no words: {}", bright(200, 340));
        assert_eq!((bright(0, 200), bright(340, 540)), (0, 0));
    }
}
