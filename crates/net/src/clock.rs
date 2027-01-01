//! What time it is at the server, and how far in the past the others are drawn. Everything is in
//! milliseconds.

/// The best of this many pings: a delay only ever adds.
const PINGS: usize = 8;
const SLEW_HZ: f64 = 3.0;
const SNAP: f64 = 250.0;

/// The server's clock less ours.
#[derive(Clone, Debug, Default)]
pub struct Clock {
    pings: [Option<(f64, f64)>; PINGS],
    next: usize,
    offset: f64,
    target: f64,
    seeded: bool,
    rtt: f64,
}

impl Clock {
    /// From the greeting, which knows nothing of its way here.
    pub fn seed(&mut self, server: f64, now: f64) {
        if !self.seeded {
            (self.offset, self.target, self.seeded) = (server - now, server - now, true);
        }
    }

    pub fn pong(&mut self, sent: f64, server: f64, now: f64) {
        let rtt = now - sent;
        if !(0.0..5000.0).contains(&rtt) {
            return;
        }
        self.rtt = if self.rtt == 0.0 { rtt } else { self.rtt * 0.8 + rtt * 0.2 };
        self.pings[self.next] = Some((rtt, server + rtt / 2.0 - now));
        self.next = (self.next + 1) % PINGS;
        let best = self.pings.iter().flatten().min_by(|a, b| a.0.total_cmp(&b.0));
        self.target = best.map_or(self.target, |b| b.1);
        if !self.seeded {
            (self.offset, self.seeded) = (self.target, true);
        }
    }

    /// Once a frame, so that a correction is no jump.
    pub fn step(&mut self, dt: f64) {
        let gap = self.target - self.offset;
        self.offset += if gap.abs() > SNAP { gap } else { gap * (1.0 - (-SLEW_HZ * dt / 1000.0).exp()) };
    }

    pub fn server(&self, now: f64) -> f64 {
        now + self.offset
    }

    pub fn seeded(&self) -> bool {
        self.seeded
    }

    pub fn rtt(&self) -> f64 {
        self.rtt
    }
}

/// About four seconds of snapshots.
const AGES: usize = 256;
/// A single late one costs a moment of guessing, not seconds of delay.
const RANK: usize = 3;
const EVERY: f64 = 250.0;
const SNAPSHOT: f64 = 1000.0 / 64.0;
const MARGIN: f64 = 10.0;
const LEAST: f64 = 55.0;
const MOST: f64 = 220.0;
const RISE: f64 = 40.0;
const FALL: f64 = 20.0;

/// How long after they happen the others are drawn: as little as this line allows. The target is
/// the third oldest snapshot of the last seconds, and the delay goes there slowly, so nobody is
/// seen speeding up.
#[derive(Clone, Debug)]
pub struct Delay {
    ages: [f64; AGES],
    next: usize,
    count: usize,
    due: f64,
    now: f64,
    target: f64,
    /// Milliseconds from one snapshot to the next, and how many of them are looked at.
    every: f64,
    most: usize,
}

impl Default for Delay {
    fn default() -> Delay {
        Delay { ages: [0.0; AGES], next: 0, count: 0, due: 0.0, now: 110.0, target: 110.0, every: SNAPSHOT, most: AGES }
    }
}

impl Delay {
    /// For a place that sends fewer of them, `rate` a second.
    pub fn slower(rate: f64) -> Delay {
        let every = 1000.0 / rate.max(1.0);
        let now = every * 2.0 + MARGIN;
        Delay { now, target: now, every, most: AGES / 4, ..Delay::default() }
    }

    /// Nobody had moved before this one, `since` milliseconds after the last: how old that is says nothing
    /// of the line.
    pub fn rested(&self, since: f64) -> bool {
        self.every > SNAPSHOT && since > self.every * 1.5
    }

    pub fn arrived(&mut self, age: f64, now: f64) {
        self.ages[self.next] = age;
        self.next = (self.next + 1) % self.most;
        self.count = (self.count + 1).min(self.most);
        if self.count < self.most / 8 || now < self.due {
            return;
        }
        self.due = now + EVERY;
        let mut top = [f64::NEG_INFINITY; RANK];
        for &age in &self.ages[..self.count] {
            if let Some(at) = top.iter().position(|t| age > *t) {
                top[at..].rotate_right(1);
                top[at] = age;
            }
        }
        self.target = (top[RANK - 1] + self.every + MARGIN).clamp(LEAST, MOST - SNAPSHOT + self.every);
    }

    pub fn step(&mut self, dt: f64) {
        let gap = self.target - self.now;
        self.now += gap.clamp(-FALL * dt / 1000.0, RISE * dt / 1000.0);
    }

    pub fn ms(&self) -> f64 {
        self.now
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quickest_ping_sets_the_clock() {
        let mut clock = Clock::default();
        clock.seed(10_000.0, 0.0);
        // Ours is 9,970 behind; one way of 30 ms made it look like more.
        clock.pong(1000.0, 11_000.0, 1060.0);
        clock.pong(2000.0, 12_065.0, 2200.0);
        assert_eq!(clock.target, 9_970.0);
        for _ in 0..2000 {
            clock.step(4.0);
        }
        assert!((clock.server(0.0) - 9_970.0).abs() < 0.01);
    }

    #[test]
    fn the_delay_is_what_the_line_needs() {
        let mut delay = Delay::default();
        for i in 0..512 {
            // 20 ms old, and once in a while one that took 300.
            let age = if i % 200 == 7 { 300.0 } else { 20.0 + f64::from(i % 5) };
            delay.arrived(age, f64::from(i) * SNAPSHOT);
            delay.step(SNAPSHOT);
        }
        assert_eq!(delay.target, LEAST);
        assert!(delay.ms() < 110.0 && delay.ms() >= LEAST);
        for i in 512..1024 {
            delay.arrived(100.0, f64::from(i) * SNAPSHOT);
        }
        assert_eq!(delay.target, 100.0 + SNAPSHOT + MARGIN);
    }
}
