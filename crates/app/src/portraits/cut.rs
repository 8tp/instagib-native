//! Cuts a picture to what is drawn on it, on a thread of its own: `Studio.draw` of the web game.

use std::f32::consts::FRAC_PI_4;

use aim_ui::prelude::ImageData;
use ig_shell::portrait::Drawn;

/// What is fainter does not count.
const SOLID: u8 = 24;
/// Something that covers less of its place, corner to corner squared, is long and thin.
const SLIVER: f32 = 0.13;

/// How one is cut.
#[derive(Clone, Copy, Debug, Default)]
pub struct Form {
    /// A thing that is drawn again, lying across the picture, if it is a sliver.
    pub long: bool,
    /// A podium: where each stands, and to how far on both sides a name over them reaches. In widths.
    pub over: Option<[[f32; 3]; 3]>,
}

pub enum Cut {
    Out(Drawn),
    /// To be drawn with the camera on its side like this.
    Leans(f32),
    /// Nothing at all is to be seen.
    Empty,
}

impl Form {
    /// `texels`: from the upper left corner.
    pub fn cut(&self, texels: &[u8], (w, h): (u32, u32)) -> Cut {
        let (w, h) = (w as usize, h as usize);
        let rows = || texels.chunks_exact(w * 4);
        let solid = |row: &[u8], x: usize| row[x * 4 + 3] >= SOLID;
        let (mut left, mut right, mut top, mut bottom, mut count) = (w, 0, h, 0, 0);
        for (y, row) in rows().enumerate() {
            let here = (0..w).filter(|x| solid(row, *x));
            let Some(first) = here.clone().next() else { continue };
            (left, right) = (left.min(first), right.max((0..w).rfind(|x| solid(row, *x)).unwrap_or(first)));
            (top, bottom) = (top.min(y), y);
            count += here.count();
        }
        if count == 0 {
            return Cut::Empty;
        }
        let (wide, high) = ((right - left) as f32, (bottom - top) as f32);
        if self.long && (count as f32) < SLIVER * (wide * wide + high * high) {
            // Where its upper and its lower tenth are, in the middle.
            let middle = |from: usize, to: usize| {
                let all = rows().take(to + 1).skip(from).flat_map(|row| (left..=right).filter(|x| solid(row, *x)));
                let (sum, n) = all.fold((0, 0), |(sum, n), x| (sum + x, n + 1));
                if n > 0 { sum as f32 / n as f32 } else { (left + right) as f32 / 2.0 }
            };
            let tenth = ((high / 10.0).round() as usize).max(1);
            let over = middle(top, top + tenth) - middle(bottom - tenth.min(bottom), bottom);
            let lean = over.atan2(high - tenth as f32);
            return Cut::Leans(if lean > 0.0 { FRAC_PI_4 } else { -FRAC_PI_4 } - lean);
        }
        // The podium keeps its whole width, so that the empty one and the full one lie exactly over each other.
        let mut tops = [[0.0; 2]; 3];
        if let Some(over) = self.over {
            (left, right) = (0, w - 1);
            tops = over.map(|[at, from, to]| {
                let pixel = |share: f32| ((share * w as f32).round().max(0.0) as usize).min(w - 1);
                let any = |row: &[u8]| (pixel(from)..=pixel(to)).any(|x| solid(row, x));
                let first = rows().position(any).unwrap_or(bottom);
                [at, (bottom - first.min(bottom)) as f32 / w as f32]
            });
        }
        let (cw, ch) = (right - left + 1, bottom - top + 1);
        let mut kept = Vec::with_capacity(cw * ch * 4);
        rows().skip(top).take(ch).for_each(|row| kept.extend_from_slice(&row[left * 4..(right + 1) * 4]));
        let picture = ImageData::from_rgba(cw as u32, ch as u32, kept);
        Cut::Out(Drawn { picture, size: [cw as f32 / w as f32, ch as f32 / h as f32], tops })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(size: (u32, u32), on: impl Fn(u32, u32) -> bool) -> Vec<u8> {
        let all = (0..size.1).flat_map(|y| (0..size.0).map(move |x| (x, y)));
        all.flat_map(|(x, y)| [200, 100, 50, if on(x, y) { 255 } else { SOLID - 1 }]).collect()
    }

    #[test]
    fn a_picture_is_as_large_as_what_is_on_it() {
        let size = (40, 20);
        let box_ = drawn(size, |x, y| (10..30).contains(&x) && (5..20).contains(&y));
        let Cut::Out(out) = Form::default().cut(&box_, size) else { panic!() };
        assert_eq!((out.picture.size(), out.size), ((20, 15), [0.5, 0.75]));
        assert!(matches!(Form::default().cut(&drawn(size, |_, _| false), size), Cut::Empty));
    }

    #[test]
    fn a_sword_is_turned_to_lie_across_it() {
        let size = (100, 100);
        // From the lower left to the upper right, steeper than the corners.
        let sword = drawn(size, |x, y| (x as f32 - (70.0 - y as f32 * 0.4)).abs() < 2.0);
        let long = Form { long: true, over: None };
        let Cut::Leans(roll) = long.cut(&sword, size) else { panic!("it is a sliver") };
        assert!((roll - (FRAC_PI_4 - 0.4f32.atan())).abs() < 0.02, "{roll}");
        assert!(matches!(Form::default().cut(&sword, size), Cut::Out(_)));
        let cape = drawn(size, |x, _| (30..70).contains(&x));
        assert!(matches!(long.cut(&cape, size), Cut::Out(_)));
    }

    #[test]
    fn a_podium_keeps_its_width_and_says_how_high_each_reaches() {
        let size = (90, 60);
        // Three columns, the middle one higher, and something beside the last that no name lies over.
        let high = |x: u32| [30, 10, 40][(x / 30) as usize];
        let all = drawn(size, |x, y| x > 5 && y >= if x > 85 { 2 } else { high(x) } && y < 50);
        let over = [[0.17, 0.1, 0.3], [0.5, 0.35, 0.6], [0.83, 0.7, 0.9]];
        let Cut::Out(out) = (Form { long: false, over: Some(over) }).cut(&all, size) else { panic!() };
        assert_eq!(out.picture.size(), (90, 48));
        let tops = out.tops.map(|[x, y]| (x, (y * 90.0).round()));
        assert_eq!(tops, [(0.17, 19.0), (0.5, 39.0), (0.83, 9.0)]);
    }
}
