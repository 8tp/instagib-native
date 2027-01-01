//! What time it is for those that have to wait for something, in seconds.

use std::time::Instant;

#[derive(Clone, Copy, Debug)]
pub struct Clock {
    began: Instant,
    /// For checks that don't want to wait.
    told: Option<f64>,
}

impl Default for Clock {
    fn default() -> Clock {
        Clock { began: Instant::now(), told: None }
    }
}

impl Clock {
    pub fn now(&self) -> f64 {
        self.told.unwrap_or_else(|| self.began.elapsed().as_secs_f64())
    }

    #[doc(hidden)]
    pub fn tell(&mut self, now: f64) {
        self.told = Some(now);
    }
}
