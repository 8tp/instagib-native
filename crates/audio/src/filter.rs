//! The two filters of WebAudio that the web game's mix needs, with its formulas.

/// The sound of something between us and the world: water, a wall, a recording.
#[derive(Clone, Copy, Default)]
pub(crate) struct Filter {
    b: [f32; 3],
    a: [f32; 2],
    /// For each ear: the last two that came in, and the last two that went out.
    past: [[f32; 4]; 2],
}

impl Filter {
    /// Lets everything through.
    pub fn open() -> Filter {
        Filter { b: [1.0, 0.0, 0.0], ..Filter::default() }
    }

    fn set(&mut self, b: [f32; 3], a: [f32; 3]) {
        (self.b, self.a) = (b.map(|v| v / a[0]), [a[1] / a[0], a[2] / a[0]]);
    }

    /// What is above `hz` goes. `q` in decibels, as there. At half the rate it does nothing at all.
    pub fn low(&mut self, hz: f32, q: f32, rate: f32) {
        if hz >= rate * 0.5 {
            return self.set([1.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        }
        let (sin, cos) = (std::f32::consts::TAU * hz / rate).sin_cos();
        let alpha = sin / (2.0 * 10f32.powf(q / 20.0));
        self.set([(1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0], [1.0 + alpha, -2.0 * cos, 1.0 - alpha]);
    }

    /// Louder or softer around `hz`, by so many decibels.
    pub fn peak(&mut self, hz: f32, q: f32, db: f32, rate: f32) {
        let (sin, cos) = (std::f32::consts::TAU * hz / rate).sin_cos();
        let (alpha, much) = (sin / (2.0 * q), 10f32.powf(db / 40.0));
        self.set(
            [1.0 + alpha * much, -2.0 * cos, 1.0 - alpha * much],
            [1.0 + alpha / much, -2.0 * cos, 1.0 - alpha / much],
        );
    }

    #[inline]
    pub fn pass(&mut self, v: [f32; 2]) -> [f32; 2] {
        std::array::from_fn(|e| {
            let [x1, x2, y1, y2] = self.past[e];
            let y = self.b[0] * v[e] + self.b[1] * x1 + self.b[2] * x2 - self.a[0] * y1 - self.a[1] * y2;
            // So small that nobody hears it, and slow to reckon with.
            let y = if y.abs() < 1e-20 { 0.0 } else { y };
            self.past[e] = [v[e], x1, y, y1];
            y
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How loud a tone comes out, in decibels.
    fn through(mut f: Filter, hz: f32) -> f32 {
        let mut most = 0.0f32;
        for i in 0..48_000 {
            let v = (std::f32::consts::TAU * hz * i as f32 / 48_000.0).sin();
            let out = f.pass([v, 0.0])[0];
            if i > 24_000 {
                most = most.max(out.abs());
            }
        }
        20.0 * most.log10()
    }

    #[test]
    fn they_take_away_what_they_should() {
        let mut low = Filter::open();
        low.low(650.0, 0.0, 48_000.0);
        assert!(through(low, 60.0).abs() < 0.1);
        assert!((through(low, 2600.0) + 24.0).abs() < 1.5, "{}", through(low, 2600.0));
        low.low(24_000.0, 1.0, 48_000.0);
        assert!(through(low, 9000.0).abs() < 0.01);
        let mut dip = Filter::open();
        dip.peak(300.0, 0.35, -18.0, 48_000.0);
        assert!((through(dip, 300.0) + 18.0).abs() < 0.1);
        assert!(through(dip, 12_000.0).abs() < 0.5);
    }
}
