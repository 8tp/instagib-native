//! Things that are fetched when somebody first wears one. A thread of its own reads the file and
//! gives it to the graphics card; until then the thing is not there, and nobody waits for it.

use std::sync::mpsc::{Receiver, Sender, channel};

type Job = Box<dyn FnOnce() + Send>;

/// The thread that fetches. It ends when nobody can ask any more.
pub struct Porter(Sender<Job>);

impl Porter {
    pub fn new() -> Porter {
        let (ask, jobs) = channel::<Job>();
        // Without a thread nothing is ever fetched, and everybody looks plain.
        drop(std::thread::Builder::new().name("looks".into()).spawn(move || jobs.iter().for_each(|job| job())));
        Porter(ask)
    }
}

enum Place<T> {
    Empty,
    Asked,
    Here(T),
    /// The file is damaged or not there. It is not asked for again.
    Broken,
}

/// As many places as there are things of a kind.
pub struct Shelf<T> {
    places: Vec<Place<T>>,
    give: Sender<(usize, Result<T, String>)>,
    got: Receiver<(usize, Result<T, String>)>,
    asked: usize,
}

impl<T: Send + 'static> Shelf<T> {
    pub fn new(count: usize) -> Shelf<T> {
        let (give, got) = channel();
        Shelf { places: (0..count).map(|_| Place::Empty).collect(), give, got, asked: 0 }
    }

    /// One more place.
    pub fn room(&mut self) -> usize {
        self.places.push(Place::Empty);
        self.places.len() - 1
    }

    /// Asks for one that nobody asked for yet.
    pub fn want(&mut self, which: usize, porter: &Porter, make: impl FnOnce() -> Result<T, String> + Send + 'static) {
        let Some(place @ Place::Empty) = self.places.get_mut(which) else { return };
        let give = self.give.clone();
        *place = Place::Asked;
        self.asked += 1;
        // Fails only when the shelf or the thread is gone.
        drop(porter.0.send(Box::new(move || {
            // A thing that breaks while it is made must not take the thread with it.
            let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(make));
            drop(give.send((which, made.unwrap_or_else(|_| Err(format!("looks: number {which} could not be made"))))));
        })));
    }

    /// Takes in what was brought. True when nothing is under way.
    pub fn sort(&mut self) -> bool {
        while let Ok((which, thing)) = self.got.try_recv() {
            self.asked -= 1;
            self.places[which] = match thing {
                Ok(thing) => Place::Here(thing),
                Err(why) => {
                    eprintln!("{why}");
                    Place::Broken
                }
            };
        }
        self.asked == 0
    }

    /// For whoever keeps it from now on. Its place stays empty, and it can be asked for again.
    pub fn take(&mut self, which: usize) -> Option<T> {
        let place = self.places.get_mut(which).filter(|p| matches!(p, Place::Here(_)))?;
        match std::mem::replace(place, Place::Empty) {
            Place::Here(thing) => Some(thing),
            _ => None,
        }
    }

    pub fn get(&self, which: usize) -> Option<&T> {
        match self.places.get(which) {
            Some(Place::Here(thing)) => Some(thing),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thing_is_fetched_once_and_a_broken_one_is_not_asked_for_again() {
        let (porter, mut shelf) = (Porter::new(), Shelf::<u32>::new(3));
        let (tell, told) = channel();
        for _ in 0..3 {
            let tell = tell.clone();
            shelf.want(1, &porter, move || {
                let _ = tell.send(());
                Ok(5)
            });
            shelf.want(2, &porter, || Err("a file that is not there, as a test".into()));
            shelf.want(9, &porter, || Ok(1));
        }
        while !shelf.sort() {
            std::thread::yield_now();
        }
        assert_eq!((shelf.get(0), shelf.get(1), shelf.get(2)), (None, Some(&5), None));
        assert_eq!(told.try_iter().count(), 1);
    }
}
