//! The points of sharp corners. zeno leaves every corner under a right angle blunt.

use crate::geom::{Affine, Vec2, vec2};
use swash::zeno::{Command, PathBuilder, Point};

/// SVG's own: a point that is longer than this many line widths is not drawn.
const LIMIT: f32 = 4.0;

/// An outline for each point that is missing, in device pixels, for a line this wide. Only corners
/// between straight lines have one.
pub(super) fn tips(path: &[Command], m: Affine, wide: f32) -> Vec<Command> {
    let mut pen = Pen {
        reach: wide * 0.5,
        ..Pen::default()
    };
    let mut start = Vec2::ZERO;
    // The far end of the first line, for the corner where the path closes.
    let mut second = None;
    let mut fresh = true;
    let on = |p: Point| m.apply(vec2(p.x, p.y));
    for c in path {
        match *c {
            Command::MoveTo(p) => {
                (start, second, fresh) = (on(p), None, true);
                pen.lift_to(start);
                continue;
            }
            Command::LineTo(p) => {
                pen.line_to(on(p));
                second = second.or(fresh.then(|| on(p)));
            }
            Command::QuadTo(_, p) | Command::CurveTo(_, _, p) => pen.lift_to(on(p)),
            Command::Close => {
                pen.line_to(start);
                if let Some(second) = second {
                    pen.line_to(second);
                }
                pen.lift_to(start);
            }
        }
        fresh = false;
    }
    pen.out
}

#[derive(Default)]
struct Pen {
    reach: f32,
    /// Where the line that ends at `at` began.
    from: Option<Vec2>,
    at: Vec2,
    out: Vec<Command>,
}

impl Pen {
    fn lift_to(&mut self, p: Vec2) {
        (self.from, self.at) = (None, p);
    }

    fn line_to(&mut self, p: Vec2) {
        if (p - self.at).length() < 1e-3 {
            return;
        }
        if let Some(from) = self.from {
            self.corner(from, p);
        }
        (self.from, self.at) = (Some(self.at), p);
    }

    fn corner(&mut self, from: Vec2, to: Vec2) {
        let (a, b) = (unit(self.at - from), unit(to - self.at));
        let cos = a.x * b.x + a.y * b.y;
        let half = (1.0 + cos) * 0.5;
        if cos >= 0.0 || half * LIMIT * LIMIT < 1.0 {
            return;
        }
        // Both edges of the line on the outer side of the turn.
        let side = self.reach.copysign(a.x * b.y - a.y * b.x);
        let (a, b) = (vec2(a.y, -a.x) * side, vec2(b.y, -b.x) * side);
        for (i, p) in [Vec2::ZERO, a, (a + b) * (0.5 / half), b]
            .into_iter()
            .enumerate()
        {
            let p = self.at + p;
            match i {
                0 => self.out.move_to([p.x, p.y]),
                _ => self.out.line_to([p.x, p.y]),
            };
        }
        self.out.close();
    }
}

fn unit(v: Vec2) -> Vec2 {
    v * (1.0 / v.length())
}

#[cfg(test)]
mod tests {
    use super::*;
    use swash::zeno::PathData;

    /// The far end of each point.
    fn ends(d: &str) -> Vec<(f32, f32)> {
        let path: Vec<Command> = d.commands().collect();
        let all = tips(&path, Affine::IDENTITY, 2.0);
        all.chunks(5)
            .map(|c| {
                if let Command::LineTo(p) = c[2] {
                    (p.x.round(), p.y.round())
                } else {
                    panic!()
                }
            })
            .collect()
    }

    #[test]
    fn a_sharp_corner_gets_its_point_wherever_it_is() {
        // Twice as high as wide: the points at the top and the bottom are missing.
        assert_eq!(ends("M12 2L17 12L12 22L7 12Z"), [(12.0, 24.0), (12.0, 0.0)]);
        assert_eq!(ends("M7 12L12 2L17 12"), [(12.0, 0.0)]);
        assert_eq!(ends("M7 12L12 22L17 12"), [(12.0, 24.0)]);
    }

    #[test]
    fn others_need_none() {
        assert!(ends("M0 0H10V10H0Z").is_empty(), "zeno draws right angles");
        assert!(ends("M0 0L100 1L0 2").is_empty(), "longer than the limit");
        assert!(
            ends("M0 0C0 5 5 5 5 0C5 5 9 5 9 0").is_empty(),
            "between curves"
        );
    }
}
