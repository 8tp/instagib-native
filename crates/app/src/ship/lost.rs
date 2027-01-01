//! The graphics card goes, as with a new driver or an unplugged case, and the match goes on with another.

use aim_gpu::{Gpu, Policy, Presenter};
use ig_net::message::Mode;

use crate::menu::Page;
use crate::picture::stage;
use crate::settings::Settings;
use crate::stage::Stage;

const SIZE: (u32, u32) = (640, 360);

/// As it is now, without a moment passing.
fn picture(stage: &mut Stage) -> Vec<u8> {
    let now = aim_rt::clock::now_ns();
    stage.step(0.0, now).unwrap();
    let frame = stage.wait().unwrap().unwrap();
    stage.draw(frame);
    stage.presenter.offscreen_target().unwrap().read(&stage.gpu).unwrap()
}

#[test]
fn everything_on_a_lost_card_comes_back() {
    // A computer without any has nothing to lose.
    let Ok(other) = Gpu::headless() else { return };
    let settings = Settings { map: "reactor".into(), calm: true, ..Settings::default() };
    let (mut stage, _mouse) = stage(settings, SIZE).unwrap();
    stage.complete = true;
    for page in [Page::Home, Page::Pause] {
        if page == Page::Pause {
            stage.with_bots(Mode::Ffa).unwrap();
        }
        stage.page(page);
        let now = aim_rt::clock::now_ns();
        (0..30).for_each(|i| stage.step(0.016, now + i * 16_000_000).unwrap());
        let before = picture(&mut stage);

        stage.gpu.device.destroy();
        // It is heard of once the card is through with what it was given, which takes a slow one a moment.
        let heard = (0..250).any(|_| {
            // (One that is busy only says so when it is asked.)
            let _ = stage.gpu.device.poll(wgpu::PollType::Poll);
            let lost = stage.wait().is_err();
            if !lost {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            lost
        });
        assert!(heard && stage.gpu.is_lost());
        // Nobody sees it, and it goes on.
        assert_eq!(stage.frame(None), Ok(false));

        let gpu = if page == Page::Home { other.clone() } else { Gpu::headless().unwrap() };
        let presenter = Presenter::offscreen(&gpu, SIZE, Policy::Uncapped { cap: None });
        stage.new_gpu(gpu, presenter);
        let after = picture(&mut stage);
        // What moves has moved on a little.
        let other = before.iter().zip(&after).filter(|(a, b)| a.abs_diff(**b) > 24).count();
        let light = after.chunks(4).filter(|p| p[..3].iter().any(|c| *c > 60)).count();
        assert!(other * 10 < before.len(), "{page:?}: {other} of {}", before.len());
        assert!(light * 10 > after.len() / 4, "{page:?}: dark");
    }
}
