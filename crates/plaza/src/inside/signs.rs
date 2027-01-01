//! Where on the page something is that stands in the world: the card beside whoever we look at, what
//! the two of a trade say, the sums of a battle.

use ig_sim::Vec3;

use crate::view::{Shot, tan};

/// Metres from the middle of somebody to their card.
const BESIDE: f64 = 0.62;

/// In the page's pixels. None: it is behind us, or there is nothing.
pub type Place = Option<[f32; 2]>;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Signs {
    /// Beside the person we look at.
    pub near: Place,
    /// Over us and over the other one.
    pub heads: [Place; 2],
    /// Over the two cases.
    pub cases: [Place; 2],
    /// At the machine we could sit down at.
    pub seat: Place,
}

/// The picture, and the page it is shown on.
#[derive(Clone, Copy, Debug, Default)]
pub struct Lens {
    pub shot: Shot,
    pub size: [f64; 2],
}

impl Lens {
    pub fn aspect(&self) -> f64 {
        self.size[0] / self.size[1].max(1.0)
    }

    /// From the eye: to the right, up, and ahead.
    fn seen(&self, p: Vec3) -> Vec3 {
        let Shot { at, yaw, pitch, .. } = self.shot;
        let [x, y, z] = [p[0] - at[0], p[1] - at[1], p[2] - at[2]];
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let right = x * cy - z * sy;
        let level = -x * sy - z * cy;
        [right, y * cp - level * sp, level * cp + y * sp]
    }

    fn on_page(&self, [x, y, far]: Vec3) -> Place {
        if far < 0.1 {
            return None;
        }
        let half = tan(self.shot.fov) * far;
        let [w, h] = self.size;
        let at = [(x / (half * self.aspect()) * 0.5 + 0.5) * w, (0.5 - y / half * 0.5) * h];
        Some(at.map(|v| v as f32))
    }

    pub fn place(&self, feet: Vec3, up: f64) -> Place {
        self.on_page(self.seen([feet[0], feet[1] + up, feet[2]]))
    }

    /// The same, how far away that is, and how many pixels a metre has there.
    pub fn size_at(&self, feet: Vec3, up: f64) -> Option<([f32; 2], f64, f64)> {
        let seen = self.seen([feet[0], feet[1] + up, feet[2]]);
        let metre = self.size[1] / (2.0 * tan(self.shot.fov) * seen[2]);
        Some((self.on_page(seen)?, seen[2], metre))
    }

    /// The point that far ahead which is shown there on the page.
    pub fn there(&self, [x, y]: [f32; 2], far: f64) -> Vec3 {
        let Shot { at, yaw, pitch, fov } = self.shot;
        let ([w, h], half) = (self.size, tan(fov) * far);
        let right = (f64::from(x) / w - 0.5) * 2.0 * half * self.aspect();
        let up = (0.5 - f64::from(y) / h) * 2.0 * half;
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let level = far * cp - up * sp;
        [at[0] + right * cy - level * sy, at[1] + up * cp + far * sp, at[2] - right * sy - level * cy]
    }

    /// How far to the right on the page it is, also if it is beside it.
    pub fn across(&self, p: Vec3) -> f32 {
        let [x, _, far] = self.seen(p);
        ((x / (tan(self.shot.fov) * far.max(1e-4) * self.aspect()) * 0.5 + 0.5) * self.size[0]) as f32
    }

    /// The same a little to the right.
    pub fn beside(&self, feet: Vec3, up: f64) -> Place {
        let [x, y, far] = self.seen([feet[0], feet[1] + up, feet[2]]);
        self.on_page([x + BESIDE, y, far])
    }

    /// Something round might be in the picture.
    pub fn sees(&self, p: Vec3, r: f64) -> bool {
        let [x, y, far] = self.seen(p);
        let t = tan(self.shot.fov);
        let side = |v: f64, t: f64| v.abs() - far * t <= r * (1.0 + t * t).sqrt();
        far > -r && side(y, t) && side(x, t * self.aspect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_on_the_page_is_found_again_in_the_world() {
        let shot = Shot { at: [1.0, 2.0, 3.0], yaw: 2.1, pitch: -0.4, fov: 70.0 };
        let lens = Lens { shot, size: [1440.0, 810.0] };
        let p = lens.there([333.0, 222.0], 8.0);
        let ([x, y], far, _) = lens.size_at(p, 0.0).unwrap();
        assert!((x - 333.0).abs() < 1e-3 && (y - 222.0).abs() < 1e-3 && (far - 8.0).abs() < 1e-9);
        assert!((lens.across(p) - 333.0).abs() < 1e-3);
    }

    #[test]
    fn what_is_ahead_is_in_the_middle_of_the_page() {
        let shot = Shot { at: [1.0, 2.0, 3.0], yaw: 0.0, pitch: 0.0, fov: 90.0 };
        let lens = Lens { shot, size: [1600.0, 900.0] };
        assert_eq!(lens.place([1.0, 1.0, -7.0], 1.0), Some([800.0, 450.0]));
        // Ten metres ahead the picture is twenty high.
        let [x, y] = lens.place([1.0, 12.0, -7.0], 0.0).unwrap();
        assert!(x == 800.0 && y.abs() < 1e-3);
        assert_eq!(lens.place([1.0, 1.0, 9.0], 1.0), None);
        // Turned to the left it looks to -x.
        let lens = Lens { shot: Shot { yaw: std::f64::consts::FRAC_PI_2, ..shot }, ..lens };
        let [x, y] = lens.place([-9.0, 2.0, 3.0], 0.0).unwrap();
        assert!((x - 800.0).abs() < 1e-3 && (y - 450.0).abs() < 1e-3);
        assert!(lens.sees([-9.0, 2.0, 3.0], 0.5) && !lens.sees([9.0, 2.0, 3.0], 0.5));
    }
}
