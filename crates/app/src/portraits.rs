//! The small pictures of people and their things that the pages ask for by what is to be seen on them
//! (`ig_shell::portrait`): each is drawn as in the web game's studio (`src/screens/stage/studio.ts`), one
//! after another and a little in each frame, and nobody waits for it.

use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use aim_gpu::Gpu;
use ig_render::{Renderer, Taken};
use ig_shell::portrait::{Drawn, Portrait};

mod cut;
mod pose;

use cut::{Cut, Form};
use pose::Sitter;

/// So many may be under way: drawn, and not cut out yet.
const MOST_OUT: usize = 3;
/// Whoever was not drawn by then never is: the card was lost that often, or something they wear never came.
const TRIES: u8 = 3;
/// Whatever is not here by then, whoever wears it makes room for the next one.
const PATIENCE: Duration = Duration::from_secs(8);
/// Nobody asked for so many frames: what is large is given back.
const RESTS: u32 = 120;

/// One that was asked for.
struct Job {
    name: String,
    what: Portrait,
    /// The camera on its side, for something long.
    roll: f32,
    tries: u8,
}

/// What the thread that cuts says: its job, and the picture.
type Made = (Job, Option<Cut>);

pub struct Portraits {
    todo: VecDeque<Job>,
    /// The one that is next, as it is to be drawn, and since when it waits for that.
    sits: Option<(Job, Sitter, Instant)>,
    /// Drawn, and on their way back from the card.
    taken: Vec<(Job, Form, Taken)>,
    cutting: usize,
    cut: Sender<(Job, Form, Taken)>,
    made: Receiver<Made>,
    done: Vec<(String, Drawn)>,
    idle: u32,
}

impl Default for Portraits {
    fn default() -> Portraits {
        let (cut, asked) = channel::<(Job, Form, Taken)>();
        let (give, made) = channel();
        // Without the thread every page keeps its stand-ins.
        let _ = std::thread::Builder::new().name("portraits".into()).spawn(move || {
            for (job, form, taken) in asked {
                let size = taken.size;
                let cut = taken.texels().map(|texels| form.cut(&texels, size));
                if give.send((job, cut)).is_err() {
                    return;
                }
            }
        });
        Portraits {
            todo: VecDeque::new(),
            sits: None,
            taken: Vec::new(),
            cutting: 0,
            cut,
            made,
            done: Vec::new(),
            idle: 0,
        }
    }
}

impl Portraits {
    /// The names a page asked for: `Pictures::to_draw`.
    pub fn want(&mut self, names: impl Iterator<Item = String>) {
        let job = |name: String| {
            let (_, what) = Portrait::read(&name)?;
            Some(Job { name, what, roll: 0.0, tries: 0 })
        };
        self.todo.extend(names.filter_map(job));
    }

    /// The card is another one. What was on its way back from the last never comes.
    pub fn new_gpu(&mut self) {
        self.todo.extend(self.taken.drain(..).map(|(job, ..)| job));
    }

    /// A small part of the work, once a frame. `may`: nobody would feel it; else nothing is done at all.
    pub fn step(&mut self, world: &mut Renderer, gpu: &Gpu, may: bool) {
        if !may {
            return;
        }
        if !self.busy() {
            self.idle = self.idle.saturating_add(1);
            if self.idle == RESTS {
                world.rest_stills();
            }
            return;
        }
        self.idle = 0;
        if !self.taken.is_empty() {
            // (When this fails the card is gone, and each of them says so itself.)
            let _ = gpu.device.poll(wgpu::PollType::Poll);
        }
        while let Some(i) = self.taken.iter().position(|t| t.2.ready()) {
            // Without the thread they are lost, and nobody waits for them.
            self.cutting += usize::from(self.cut.send(self.taken.remove(i)).is_ok());
        }
        while let Ok((job, cut)) = self.made.try_recv() {
            self.cutting -= 1;
            match cut {
                Some(Cut::Out(drawn)) => self.done.push((job.name, drawn)),
                Some(Cut::Leans(roll)) => self.todo.push_front(Job { roll, ..job }),
                Some(Cut::Empty) => {}
                None => self.again(job),
            }
        }
        if self.taken.len() + self.cutting >= MOST_OUT {
            return;
        }
        // One takes its place, and is drawn in the next frame, or when everything on them is here.
        let Some((job, sitter, since)) = self.sits.take() else {
            let next = std::iter::from_fn(|| self.todo.pop_front());
            self.sits = next.filter_map(|job| Sitter::of(&job.what, job.roll).map(|s| (job, s, Instant::now()))).next();
            return;
        };
        match world.still(gpu, &sitter.still()) {
            Some(taken) => self.taken.push((job, sitter.form, taken)),
            None if since.elapsed() > PATIENCE => self.again(job),
            None => self.sits = Some((job, sitter, since)),
        }
    }

    /// Later, unless it was tried often enough.
    fn again(&mut self, job: Job) {
        if job.tries + 1 < TRIES {
            self.todo.push_back(Job { tries: job.tries + 1, ..job });
        }
    }

    fn busy(&self) -> bool {
        self.sits.is_some() || !self.todo.is_empty() || !self.taken.is_empty() || self.cutting > 0
    }

    /// Everything that was asked for, however long that takes: for a picture of a page.
    pub fn finish(&mut self, world: &mut Renderer, gpu: &Gpu) {
        while self.busy() {
            self.step(world, gpu, true);
            std::thread::sleep(std::time::Duration::from_micros(300));
        }
    }

    /// Those that were finished since, for `Pictures::drawn`.
    pub fn done(&mut self) -> std::vec::Drain<'_, (String, Drawn)> {
        self.done.drain(..)
    }
}

#[cfg(test)]
mod tests {
    use ig_items::{Loadout, Look};
    use ig_shell::portrait::{BUST, HEAD, Person, ROBOT};

    use super::*;

    fn who(things: &[&str]) -> Person {
        let mut looks = Loadout::default();
        for id in things {
            looks.set(ig_items::item(id).unwrap().slot, Some(Look { id: (*id).into(), ..Look::default() }));
        }
        Person { looks, color: 0x27b8ff, spots: 0 }
    }

    /// Asked for again in each frame until it is drawn, as by [`Portraits::step`].
    fn texels(world: &mut Renderer, gpu: &Gpu, what: &Portrait) -> Vec<u8> {
        let sitter = Sitter::of(what, 0.0).unwrap();
        loop {
            if let Some(taken) = world.still(gpu, &sitter.still()) {
                gpu.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                return taken.texels().unwrap();
            }
            // The end of a frame.
            gpu.queue.submit([]);
        }
    }

    #[test]
    fn what_was_on_its_way_from_a_lost_card_is_drawn_by_the_next_one() {
        ig_render::read_with(crate::world::read);
        let assets = crate::picture::assets().unwrap();
        let card = || {
            let gpu = Gpu::headless().unwrap();
            (Renderer::new(&gpu, aim_gpu::ENCODED, &assets, ig_render::Quality::HIGH), gpu)
        };
        let (mut world, gpu) = card();
        let mut all = Portraits::default();
        let job = |i: u32| Job { name: i.to_string(), what: Portrait::Head(who(&[])), roll: 0.0, tries: 0 };
        all.todo.extend((0..5).map(job));
        while all.taken.is_empty() {
            all.step(&mut world, &gpu, true);
        }
        // From here on nobody asks the first one how far it is.
        let (mut world, gpu) = card();
        all.new_gpu();
        assert!(all.taken.is_empty());
        all.finish(&mut world, &gpu);
        assert_eq!(all.done().count(), 5);
    }

    #[test]
    fn everybody_wears_it_all_from_the_first_and_is_as_large_as_the_pages_count_on() {
        let gpu = Gpu::headless().unwrap();
        ig_render::read_with(crate::world::read);
        let assets = crate::picture::assets().unwrap();
        let mut world = Renderer::new(&gpu, aim_gpu::ENCODED, &assets, ig_render::Quality::HIGH);

        let three = [who(&["back.wings.angel"]), who(&["hat.crown"]), who(&["body.dart", "back.cape.royal"])];
        let podium = Portrait::Podium { three: three.map(Some), beat: 0.0 };
        // Nothing they wear was fetched yet. For the second one everything is there.
        let [first, second] = [(); 2].map(|_| texels(&mut world, &gpu, &podium));
        assert!(first == second, "somebody was drawn before what they wear was here");

        let robot = Portrait::Robot { who: who(&[]), taunt: None, turn: -0.5, px: 460 };
        let plain = [
            ("head", Portrait::Head(who(&[])), HEAD),
            ("bust", Portrait::Bust(who(&[])), BUST),
            ("robot", robot, ROBOT),
        ];
        let mut all = Portraits::default();
        let job = |(name, what, _): &(&str, Portrait, f32)| Job {
            name: (*name).into(),
            what: what.clone(),
            roll: 0.0,
            tries: 0,
        };
        all.todo.extend(plain.iter().map(job));
        all.step(&mut world, &gpu, false);
        assert!(all.sits.is_none() && all.todo.len() == 3, "nothing happens while somebody plays");
        all.finish(&mut world, &gpu);
        gpu.check().unwrap();
        let drawn: std::collections::HashMap<String, Drawn> = all.done().collect();
        for (name, _, share) in plain {
            let is = drawn[name].size[1];
            assert!((is / share - 1.0).abs() < 0.01, "{name}: {is}, and the pages count on {share}");
        }
    }
}
