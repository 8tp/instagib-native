//! The last words of the graphics library. Its errors only name the call that failed ("Invalid
//! surface"); what the system said to it goes to its log, which nobody would read otherwise.

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};

const KEPT: usize = 4;

static LAST: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

struct Words;

fn last() -> MutexGuard<'static, VecDeque<String>> {
    LAST.lock().unwrap_or_else(PoisonError::into_inner)
}

impl log::Log for Words {
    fn enabled(&self, about: &log::Metadata) -> bool {
        about.level() <= log::Level::Warn && about.target().starts_with("wgpu")
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            let mut last = last();
            last.truncate(KEPT - 1);
            last.push_front(record.args().to_string());
        }
    }

    fn flush(&self) {}
}

/// Warnings and errors only, so that a frame costs one look at a number.
pub fn listen() {
    if log::set_logger(&Words).is_ok() {
        log::set_max_level(log::LevelFilter::Warn);
    }
}

/// What was said until now, the newest first.
pub fn take() -> String {
    last().drain(..).map(|words| format!("\n{words}")).collect()
}
