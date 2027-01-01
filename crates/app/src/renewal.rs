//! Another renderer, for settings that take one. Windows needs seconds for its shaders, and a match goes on
//! meanwhile: the one before draws until the new one is there.

use std::sync::Arc;
use std::thread::{Builder, JoinHandle};

use aim_gpu::Gpu;
use ig_pack::{Map, Pack};
use ig_render::{Assets, Quality, Renderer, WallLook};

use crate::world::read;

/// What the new one is to draw.
pub struct Wanted {
    pub format: wgpu::TextureFormat,
    pub quality: Quality,
    pub walls: WallLook,
    pub map: String,
}

#[derive(Default)]
pub struct Renewal {
    /// With the map it has loaded, if it has.
    next: Option<JoinHandle<(Renderer, Option<String>)>>,
    /// Goes with what it still makes.
    old: Option<JoinHandle<()>>,
}

impl Renewal {
    /// Where one is under way, whoever takes it sees that it is not the right one.
    pub fn begin(&mut self, gpu: &Gpu, assets: &Arc<Assets>, wanted: Wanted) {
        if self.next.is_some() {
            return;
        }
        let (gpu, assets) = (gpu.clone(), assets.clone());
        let make = move || {
            let Wanted { format, quality, walls, map } = wanted;
            let mut made = Renderer::new(&gpu, format, &assets, quality);
            // Some of the shaders are only made for a map that needs them.
            made.set_walls(&gpu, walls);
            let pack = read(&format!("maps/{map}.map")).ok().and_then(|file| Pack::<Map>::read(&file).ok());
            let loaded = pack.map(|pack| {
                made.load(&gpu, &pack);
                map
            });
            (made, loaded)
        };
        // Without a thread it stays as it was.
        self.next = Builder::new().name("renewal".into()).spawn(make).ok();
    }

    pub fn take(&mut self) -> Option<(Renderer, Option<String>)> {
        self.next.take_if(|next| next.is_finished())?.join().ok()
    }

    /// What is still being made for the one before would be waited for.
    pub fn put_away(&mut self, old: Renderer) {
        if let Some(before) = self.old.take() {
            let _ = before.join();
        }
        self.old = Builder::new().name("old renderer".into()).spawn(move || drop(old)).ok();
    }

    /// A driver does not like it when the program ends, or the card goes, in the middle of its compiler.
    pub fn finish(&mut self) {
        drop(self.next.take().map(JoinHandle::join));
        drop(self.old.take().map(JoinHandle::join));
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use ig_net::message::Mode;

    use crate::menu::{Ask, Page};
    use crate::picture::stage;
    use crate::settings::Settings;

    #[test]
    fn a_match_goes_on_until_the_other_renderer_is_there() {
        let settings = Settings { map: "reactor".into(), ..Settings::default() };
        let (mut stage, _mouse) = stage(settings, (320, 180)).unwrap();
        stage.watched = true;
        stage.with_bots(Mode::Ffa).unwrap();
        stage.page(Page::Match);
        let was = stage.quality();
        // Twice, and the second time before anything has come of the first.
        stage.settings.picture.smooth = was.samples == 1;
        stage.obey(Ask::Changed).unwrap();
        stage.settings.fine = false;
        stage.obey(Ask::Changed).unwrap();
        assert_eq!(stage.quality(), was, "it waits for it");
        let (begun, mut drawn) = (Instant::now(), 0);
        while stage.quality().glow {
            let frame = stage.wait().unwrap();
            drawn += u32::from(stage.frame(frame).unwrap());
            assert!(begun.elapsed().as_secs() < 120, "it never comes");
        }
        assert!(drawn > 1, "nothing was drawn meanwhile");
        for _ in 0..3 {
            let frame = stage.wait().unwrap();
            assert!(stage.frame(frame).unwrap());
        }
        let after = stage.presenter.offscreen_target().unwrap().read(&stage.gpu).unwrap();
        let light = after.chunks(4).filter(|p| p[..3].iter().any(|c| *c > 60)).count();
        assert!(light * 10 > after.len() / 4, "the map is not there: {light}");
        stage.close();
    }
}
