//! What stands in the lot, as the renderer takes it: the film, the market with its cars, signs and things,
//! the board at the gate, what goes on at the machines, sales and case battles. [`World`] stays with whoever
//! draws the world, beside the [`Drawn`] of every picture.

mod boards;
mod dust;
mod film;
mod fly;
mod folk;
mod gate;
mod hall;
mod market;
mod paper;
mod show;
mod sold;
mod space;
mod star;
mod things;

use std::sync::mpsc::{Receiver, channel};

use aim_gpu::Gpu;
use ig_items::Loadout;
use ig_render::plaza::{Caster, Files, Town};
use ig_render::{Dress, Reader, Renderer};

use crate::Plaza;
use crate::inside::Happened;
use crate::seam::{Drawn, Frame};
pub use folk::Poses;
use space::{Eye, V3};

/// What somebody of this name wears, ready to be drawn; their colour where no dye is over it, as light.
pub type Dresser = fn(&Loadout, &str, V3) -> Dress;

/// Of a count that only goes up: not seen yet.
const NONE: u32 = u32::MAX;

/// Everything that is made from the files, once those are read.
struct Open {
    files: Files,
    film: film::Film,
    paper: paper::Paper,
    market: market::Market,
    gate: gate::Gate,
    hall: hall::Hall,
    sales: sold::Sales,
    shows: show::Shows,
    folk: folk::Folk,
    town: Town,
    fine: bool,
}

pub struct World {
    read: Reader,
    dress: Dresser,
    coming: Option<Receiver<Result<Files, String>>>,
    open: Option<Box<Open>>,
}

impl World {
    pub fn new(read: Reader, dress: Dresser) -> World {
        World { read, dress, coming: None, open: None }
    }

    /// Ahead of time, while the map is on its way: reads the files on a thread of its own. Without it the
    /// first picture does.
    pub fn fetch(&mut self) {
        if self.open.is_some() || self.coming.is_some() {
            return;
        }
        let (give, coming) = channel();
        let read = self.read;
        self.coming = Some(coming);
        // Without the thread nothing ever comes, and there is the place without its cars.
        _ = std::thread::Builder::new().name("drive-in".into()).spawn(move || _ = give.send(Files::read(read)));
    }

    /// Somewhere else: what it has takes room on the graphics card.
    pub fn close(&mut self) {
        (self.coming, self.open) = (None, None);
    }

    /// The files are read, and nothing is missing any more. For pictures of it.
    pub fn done(&self) -> bool {
        self.open.as_ref().is_some_and(|o| o.paper.done() && o.film.shown())
    }

    fn opened(&mut self, fine: bool) -> Option<&mut Open> {
        if self.open.as_ref().is_some_and(|o| o.fine != fine) {
            let was = self.open.take()?;
            self.open = Some(Box::new(Open::new(was.files, self.read, fine)));
        }
        if self.open.is_none() {
            self.fetch();
            match self.coming.as_ref()?.try_recv().ok()? {
                Ok(files) => self.open = Some(Box::new(Open::new(files, self.read, fine))),
                // (And `coming` stays as it is: it would fail again.)
                Err(e) => eprintln!("the drive-in: {e}"),
            }
        }
        self.open.as_deref_mut()
    }

    /// Once a frame, after [`Plaza::frame`] and once the map of the place is loaded: everything in the lot
    /// as it is now. `casters`: everybody the game draws, and we ourselves.
    pub fn show(
        &mut self,
        (gpu, renderer): (&Gpu, &mut Renderer),
        plaza: &Plaza,
        frame: &Frame,
        drawn: &Drawn,
        casters: &[Caster],
    ) {
        let dress = self.dress;
        let Some(open) = self.opened(frame.fine) else { return };
        open.step((gpu, renderer), plaza, frame, drawn, dress);
        let casters: Vec<Caster> = casters.iter().copied().chain(open.folk.casters(&open.town.folk)).collect();
        renderer.tell_plaza(gpu, &casters, &open.town, (frame.now as f32, frame.dt as f32));
    }
}

impl Open {
    fn new(files: Files, read: Reader, fine: bool) -> Open {
        Open {
            film: film::Film::new(read),
            paper: paper::Paper::new(fine),
            market: market::Market::new(&files),
            gate: gate::Gate::default(),
            hall: hall::Hall::new(&files, fine),
            sales: sold::Sales::new(&files, fine),
            shows: show::Shows::new(&files, fine),
            folk: folk::Folk::default(),
            town: Town::default(),
            files,
            fine,
        }
    }

    fn step(
        &mut self,
        (gpu, renderer): (&Gpu, &mut Renderer),
        plaza: &Plaza,
        f: &Frame,
        drawn: &Drawn,
        dress: Dresser,
    ) {
        let Open { files, film, paper, market, gate, hall, sales, shows, folk, town, fine } = self;
        if renderer.plaza.is_none() {
            renderer.open_plaza(gpu, files);
            paper.forget();
            film.forget();
        }
        // Without a map there is no place for any of it.
        let Some(scene) = &mut renderer.plaza else { return };
        let inside = &mut *plaza.inside();
        let eye = Eye::new(drawn.shot);
        let dt = f.dt as f32;

        for picture in film.step(f.clock, *fine && !f.calm) {
            match picture.still {
                true => scene.still(gpu, picture.size, &picture.pixels),
                false => scene.film(gpu, picture.size, &picture.pixels),
            }
        }
        town.clear();
        town.film = film.runs;
        town.games = inside.hall.unwrap_or(f.games);
        market.step(inside, &eye, (dt, f.clock, *fine, f.calm), files, dress, paper, town);
        for happened in std::mem::take(&mut inside.happened) {
            match happened {
                Happened::Won { win, ours } => hall.won(&win, ours, f.calm),
                Happened::Sold { sold, seller } => {
                    let buyer = sold.to.as_deref().and_then(|id| inside.name_of(id));
                    sales.sold(&sold, seller, buyer, &eye, paper);
                }
            }
        }
        hall.step(&inside.corner, town.games, &eye, (dt, f.calm), town);
        sales.step(&eye, (dt, f.calm), |id| inside.feet_of(id, f, drawn).map(space::small), paper, town);
        shows.step(inside, (f, drawn), &eye, files, paper, town);
        folk.step((f, drawn), &eye, files, dress, &mut town.folk);
        gate.step(&inside.corner, town.games, &inside.here, paper, &mut town.flats);
        paper.step(gpu, scene);
    }
}
