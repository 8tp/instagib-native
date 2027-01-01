//! The system's own pointer, report by report. Windows and X11 say where it is, but only now: of
//! several reports read at once, this tells how far it had come at each.

/// Of what was learned of the pointer's speed, this much stays with every read.
const KEEP: f64 = 0.98;

fn length([x, y]: [f64; 2]) -> f64 {
    x.abs() + y.abs()
}

/// The pointer's way through the reports of one read.
#[derive(Default)]
pub(crate) struct Trail {
    /// Where it was after the read before, and is after this one.
    from: [f64; 2],
    to: Option<[f64; 2]>,
    /// The counts of this read: their sum, how far they went, and both up to the report at hand.
    sum: [f64; 2],
    path: f64,
    gone: ([f64; 2], f64),
    /// How far pointer and counts went lately. One by the other is its speed.
    learned: [f64; 2],
    said: Option<[f32; 2]>,
}

impl Trail {
    /// The pointer is at `to` after reports with these counts.
    pub fn read(&mut self, [x, y]: [f32; 2], counts: impl Iterator<Item = [f64; 2]>) {
        let to = [x.into(), y.into()];
        self.from = self.to.replace(to).unwrap_or(to);
        (self.sum, self.path, self.gone) = Default::default();
        for by in counts {
            self.sum = [0, 1].map(|i| self.sum[i] + by[i]);
            self.path += length(by);
        }
        let went = length([0, 1].map(|i| to[i] - self.from[i]));
        // To and fro teaches nothing: the pointer was further out than it ends.
        if self.path > 0.0 && length(self.sum) == self.path {
            self.learned = [self.learned[0] * KEEP + went, self.learned[1] * KEEP + self.path];
        }
    }

    /// Where it was after the next report, with these counts. None: where it was before.
    ///
    /// As far as the pointer's speed says, and what that is off at the end of the read is shared out.
    pub fn step(&mut self, by: [f64; 2]) -> Option<[f32; 2]> {
        let to = self.to?;
        self.gone = ([0, 1].map(|i| self.gone.0[i] + by[i]), self.gone.1 + length(by));
        let at = if self.gone.1 < self.path {
            let speed = if self.learned[1] > 0.0 { self.learned[0] / self.learned[1] } else { 0.0 };
            let part = self.gone.1 / self.path;
            [0, 1].map(|i| {
                let off = to[i] - self.from[i] - speed * self.sum[i];
                self.from[i] + speed * self.gone.0[i] + off * part
            })
        } else {
            to
        };
        let at = at.map(|v| v as f32);
        (self.said.replace(at) != Some(at)).then_some(at)
    }

    /// Where it was after the last read.
    pub fn last(&self) -> Option<[f32; 2]> {
        self.to.map(|at| at.map(|v| v as f32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(trail: &mut Trail, to: [f32; 2], counts: &[[f64; 2]]) -> Vec<Option<[f32; 2]>> {
        trail.read(to, counts.iter().copied());
        counts.iter().map(|by| trail.step(*by)).collect()
    }

    #[test]
    fn of_a_late_read_every_report_has_its_own_place() {
        let mut trail = Trail::default();
        assert_eq!(read(&mut trail, [100.0, 50.0], &[[0.0; 2]]), [Some([100.0, 50.0])], "where it rests");
        // Four reports at once: 10 counts, 10, a click that did not move, and 20.
        let all = read(&mut trail, [140.0, 30.0], &[[8.0, -2.0], [8.0, -2.0], [0.0; 2], [16.0, -4.0]]);
        let near = |at: Option<[f32; 2]>, x: f32, y: f32| at.is_some_and(|a| (a[0] - x).hypot(a[1] - y) < 3.0);
        assert!(near(all[0], 110.0, 45.0) && near(all[1], 120.0, 40.0), "{all:?}");
        assert_eq!(all[2], None, "the click is where the second went");
        assert_eq!(all[3], Some([140.0, 30.0]));
        assert_eq!(trail.last(), Some([140.0, 30.0]));
    }

    /// There and back between two reads. Only the pointer's speed can tell how far out it was.
    #[test]
    fn a_click_at_the_far_end_is_found() {
        let mut trail = Trail::default();
        read(&mut trail, [100.0, 100.0], &[[0.0; 2]]);
        for i in 1..=20 {
            read(&mut trail, [100.0 + 6.0 * i as f32, 100.0], &[[4.0, 0.0]]);
        }
        let all = read(&mut trail, [220.0, 100.0], &[[40.0, 0.0], [0.0; 2], [-40.0, 0.0]]);
        assert_eq!(all, [Some([280.0, 100.0]), None, Some([220.0, 100.0])]);
    }

    #[test]
    fn a_pointer_that_something_else_moved_is_where_it_is() {
        let mut trail = Trail::default();
        assert_eq!(read(&mut trail, [1.0, 1.0], &[[3.0, 0.0]]), [Some([1.0, 1.0])], "nothing is known of before");
        // The window moved under it: a click without a count.
        assert_eq!(read(&mut trail, [31.0, 1.0], &[[0.0; 2]]), [Some([31.0, 1.0])]);
        // At the edge of the screen it stays.
        assert_eq!(read(&mut trail, [31.0, 1.0], &[[5.0, 0.0]]), [None]);
    }
}
