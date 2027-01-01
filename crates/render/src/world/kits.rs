//! The programs the worlds are drawn with. The card's compiler may take a second over those of the
//! water, and some systems forget them as soon as the game is closed. So a thread makes them all while
//! one is still in the menu; a map that needs one sooner makes it itself, or waits for that one alone.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;

use aim_gpu::Gpu;

use crate::world::clock::ClockKit;
use crate::world::doors::DoorKit;
use crate::world::edge::EdgeKit;
use crate::world::hill::HillKit;
use crate::world::water::WaterKit;

pub struct Kits {
    gpu: Gpu,
    frame: wgpu::BindGroupLayout,
    wall: wgpu::BindGroupLayout,
    samples: u32,
    pub rich: bool,
    hill: OnceLock<HillKit>,
    edge: OnceLock<EdgeKit>,
    doors: OnceLock<DoorKit>,
    clock: OnceLock<ClockKit>,
    /// Of a pool, and of a building that stands over one.
    water: [OnceLock<WaterKit>; 2],
}

impl Kits {
    pub fn hill(&self) -> &HillKit {
        self.hill.get_or_init(|| HillKit::new(&self.gpu, &self.frame, self.samples))
    }

    pub fn edge(&self) -> &EdgeKit {
        self.edge.get_or_init(|| EdgeKit::new(&self.gpu, &self.frame, self.samples))
    }

    pub fn doors(&self) -> &DoorKit {
        self.doors.get_or_init(|| DoorKit::new(&self.gpu, &self.frame, self.samples))
    }

    pub fn clock(&self) -> &ClockKit {
        self.clock.get_or_init(|| ClockKit::new(&self.gpu, &self.frame, self.samples))
    }

    pub fn water(&self, rooms: bool) -> &WaterKit {
        self.water[usize::from(rooms)]
            .get_or_init(|| WaterKit::new(&self.gpu, [&self.frame, &self.wall], self.samples, (self.rich, rooms)))
    }
}

/// The thread that makes them.
pub struct Maker {
    pub kits: Arc<Kits>,
    enough: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Maker {
    pub fn new(gpu: &Gpu, [frame, wall]: [&wgpu::BindGroupLayout; 2], samples: u32, rich: bool) -> Maker {
        let kits = Arc::new(Kits {
            gpu: gpu.clone(),
            frame: frame.clone(),
            wall: wall.clone(),
            samples,
            rich,
            hill: OnceLock::new(),
            edge: OnceLock::new(),
            doors: OnceLock::new(),
            clock: OnceLock::new(),
            water: [OnceLock::new(), OnceLock::new()],
        });
        let enough = Arc::new(AtomicBool::new(false));
        let (theirs, stop) = (kits.clone(), enough.clone());
        let work = move || {
            let all: [&dyn Fn(); 6] = [
                &|| _ = theirs.hill(),
                &|| _ = theirs.edge(),
                &|| _ = theirs.doors(),
                &|| _ = theirs.clock(),
                &|| _ = theirs.water(false),
                &|| _ = theirs.water(true),
            ];
            for one in all {
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                one();
            }
        };
        // Without the thread each is made when it is needed.
        let thread = std::thread::Builder::new().name("worlds".into()).spawn(work).ok();
        Maker { kits, enough, thread }
    }
}

impl Drop for Maker {
    /// A driver does not like it when the program ends in the middle of its compiler.
    fn drop(&mut self) {
        self.enough.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
