//! Text shadows and dark edges, made on the CPU once per glyph.

/// Grows a coverage bitmap by `spread` pixels, then blurs it. Returns the larger bitmap and
/// how far it grew on each side.
pub(super) fn shadow(mask: &[u8], w: u32, h: u32, spread: f32, sigma: f32) -> (Vec<u8>, u32) {
    let (grown, out) = if spread > 0.0 {
        grow(mask, w, h, spread)
    } else {
        (mask.to_vec(), 0)
    };
    if sigma <= 0.0 {
        return (grown, out);
    }
    let (soft, pad) = soften(&grown, w + 2 * out, h + 2 * out, sigma);
    (soft, out + pad)
}

/// Every pixel takes the strongest coverage within `r`, with a soft last step.
///
/// Only what lies at an edge has to spread. Fully covered with four fully covered neighbours, a
/// pixel is always further away than one of those. A word as high as a third of the window took
/// 30 ms when every pixel did.
fn grow(mask: &[u8], w: u32, h: u32, r: f32) -> (Vec<u8>, u32) {
    let reach = r.ceil() as usize;
    let (w, h, side) = (w as usize, h as usize, 2 * reach + 1);
    let gw = w + 2 * reach;
    let mut out = vec![0u8; gw * (h + 2 * reach)];
    let far = |i: usize| i as f32 - reach as f32;
    let near: Vec<f32> = (0..side * side)
        .map(|i| (far(i % side), far(i / side)))
        .map(|(x, y)| (r + 1.0 - (x * x + y * y).sqrt()).clamp(0.0, 1.0))
        .collect();
    let mut stamp = vec![0u8; side * side];
    let mut strength = 0;
    for (i, v) in mask.iter().enumerate().filter(|(_, v)| **v > 0) {
        let (x, y) = (i % w, i / w);
        let inside = *v == 255 && x > 0 && y > 0 && x + 1 < w && y + 1 < h;
        if inside && [i - 1, i + 1, i - w, i + w].iter().all(|n| mask[*n] == 255) {
            out[(y + reach) * gw + x + reach] = 255;
            continue;
        }
        if strength != *v {
            strength = *v;
            for (s, n) in stamp.iter_mut().zip(&near) {
                *s = (f32::from(strength) * n) as u8;
            }
        }
        for (dy, row) in stamp.chunks_exact(side).enumerate() {
            let to = &mut out[(y + dy) * gw + x..][..side];
            for (t, s) in to.iter_mut().zip(row) {
                *t = (*t).max(*s);
            }
        }
    }
    (out, reach as u32)
}

/// Blurs a coverage bitmap. Returns the larger bitmap and how far it grew on each side.
///
/// A wide blur leaves nothing fine, so it is made of a smaller picture and drawn large again. The
/// glow of a word as high as a third of the window took 10 ms a letter in full size.
fn soften(mask: &[u8], w: u32, h: u32, sigma: f32) -> (Vec<u8>, u32) {
    let pad = (sigma * 2.5).ceil() as usize;
    let (w, h) = (w as usize, h as usize);
    let step = (sigma / 4.0) as usize;
    let bytes = |v: &[f32]| v.iter().map(|v| (v + 0.5) as u8).collect();
    if step < 2 {
        let mask: Vec<f32> = mask.iter().map(|v| f32::from(*v)).collect();
        let kernel = gaussian(sigma, pad, pad as f32);
        return (bytes(&blurred(&mask, w, h, &kernel)), pad as u32);
    }
    let (sw, sh) = (w.div_ceil(step), h.div_ceil(step));
    let mut small = vec![0.0f32; sw * sh];
    let share = 1.0 / (step * step) as f32;
    for (y, from) in mask.chunks_exact(w).enumerate() {
        let to = &mut small[y / step * sw..][..sw];
        for (t, few) in to.iter_mut().zip(from.chunks(step)) {
            *t += few.iter().map(|v| u32::from(*v)).sum::<u32>() as f32 * share;
        }
    }
    // Making it small and large again blurs as well, by a quarter of a step squared.
    let own = ((sigma / step as f32).powi(2) - 0.25).sqrt();
    let edge = pad.div_ceil(step) + 1;
    let end = (pad as f32 + 0.5) / step as f32 - 0.5;
    let small = blurred(&small, sw, sh, &gaussian(own, edge, end));
    let (sw, gw, gh) = (sw + 2 * edge, w + 2 * pad, h + 2 * pad);
    // Which two of the small ones a pixel lies between, and how near to the second.
    let between = |i: usize| {
        let at = (i as f32 - pad as f32 + 0.5) / step as f32 - 0.5 + edge as f32;
        (at as usize, at.fract())
    };
    let across: Vec<(usize, f32)> = (0..gw).map(between).collect();
    let wide: Vec<f32> = small
        .chunks_exact(sw)
        .flat_map(|row| across.iter().map(|(i, k)| row[*i] + (row[*i + 1] - row[*i]) * k))
        .collect();
    let mut out = vec![0u8; gw * gh];
    for (y, to) in out.chunks_exact_mut(gw).enumerate() {
        let (i, k) = between(y);
        let (a, b) = (&wide[i * gw..][..gw], &wide[(i + 1) * gw..][..gw]);
        for ((t, a), b) in to.iter_mut().zip(a).zip(b) {
            *t = (a + (b - a) * k + 0.5) as u8;
        }
    }
    (out, pad as u32)
}

/// Both passes add whole rows, which the compiler turns into vector code. Adding up pixel by pixel
/// took a frame.
fn blurred(mask: &[f32], w: usize, h: usize, kernel: &[f32]) -> Vec<f32> {
    let pad = kernel.len() / 2;
    let gw = w + 2 * pad;
    let mut across = vec![0.0f32; gw * h];
    for (from, to) in mask.chunks_exact(w).zip(across.chunks_exact_mut(gw)) {
        for (i, k) in kernel.iter().enumerate() {
            add(&mut to[2 * pad - i..][..w], from, *k);
        }
    }
    let mut down = vec![0.0f32; gw * (h + 2 * pad)];
    for (y, from) in across.chunks_exact(gw).enumerate() {
        for (i, k) in kernel.iter().enumerate() {
            add(&mut down[(y + 2 * pad - i) * gw..][..gw], from, *k);
        }
    }
    down
}

fn add(to: &mut [f32], from: &[f32], k: f32) {
    for (t, f) in to.iter_mut().zip(from) {
        *t += f * k;
    }
}

/// It ends `end` from its middle, which may be in the middle of one.
fn gaussian(sigma: f32, reach: usize, end: f32) -> Vec<f32> {
    let k: Vec<f32> = (0..=2 * reach)
        .map(|i| {
            let away = (i as f32 - reach as f32).abs();
            let d = away / sigma.max(0.01);
            (-0.5 * d * d).exp() * (end + 1.0 - away).clamp(0.0, 1.0)
        })
        .collect();
    let sum: f32 = k.iter().sum();
    k.iter().map(|v| v / sum).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn what_lies_inside_changes_nothing() {
        // A letter with a hole, thick and thin parts and soft edges.
        let (w, h) = (31u32, 23u32);
        let of = |i: u32| {
            let (x, y) = ((i % w) as f32 - 15.0, (i / w) as f32 - 11.0);
            let ring = 5.5 - ((x * x + y * y).sqrt() - 7.0).abs();
            let bar = 1.2 - (y - 0.3 * x).abs();
            (ring.max(bar).clamp(0.0, 1.0) * 255.0) as u8
        };
        let mask: Vec<u8> = (0..w * h).map(of).collect();
        for r in [0.25_f32, 1.0, 2.75, 6.5] {
            let (out, pad) = super::grow(&mask, w, h, r);
            let gw = (w + 2 * pad) as i32;
            for (i, got) in out.iter().enumerate() {
                let (x, y) = (i as i32 % gw - pad as i32, i as i32 / gw - pad as i32);
                let all = mask.iter().enumerate().map(|(k, v)| {
                    let (dx, dy) = (k as i32 % w as i32 - x, k as i32 / w as i32 - y);
                    let near = (r + 1.0 - ((dx * dx + dy * dy) as f32).sqrt()).clamp(0.0, 1.0);
                    let met = dx.abs().max(dy.abs()) <= pad as i32;
                    if met { (f32::from(*v) * near) as u8 } else { 0 }
                });
                assert_eq!(*got, all.max().unwrap_or(0), "{x} {y} at {r}");
            }
        }
    }

    #[test]
    fn an_edge_reaches_as_far_as_asked() {
        let (out, pad) = super::shadow(&[255], 1, 1, 1.0, 0.0);
        assert_eq!((pad, out[4], out[1], out[3]), (1, 255, 255, 255));
        assert!(
            out[0] > 100 && out[0] < 200,
            "corners are further away: {}",
            out[0]
        );
    }

    #[test]
    fn a_blur_keeps_the_ink_and_spreads_it() {
        let (out, pad) = super::soften(&[255; 100], 10, 10, 2.0);
        let w = 10 + 2 * pad as usize;
        let ink: u32 = out.iter().map(|v| *v as u32).sum();
        assert!((ink as i32 - 25_500).abs() < 900, "{ink}");
        assert!(out[w * (pad as usize + 5) + pad as usize + 5] > 200);
        assert!(out[0] < 3);
    }

    /// A wide one is made small on the way. Nobody can tell.
    #[test]
    fn a_wide_blur_is_the_same_as_in_full_size() {
        for (w, h, sigma) in [(61, 90, 8.0), (140, 133, 19.3), (200, 260, 59.0)] {
            let of = |i: usize| {
                let (x, y) = ((i % w) as f32 - 70.0, (i / w) as f32 - 60.0);
                let ring = 14.0 - ((x * x + y * y).sqrt() - 48.0).abs();
                let leg = 9.0 - (x - 0.2 * y).abs();
                ring.max(leg).clamp(0.0, 1.0) * 255.0
            };
            let mask: Vec<f32> = (0..w * h).map(of).map(f32::round).collect();
            let whole: Vec<u8> = mask.iter().map(|v| *v as u8).collect();
            let (got, pad) = super::soften(&whole, w as u32, h as u32, sigma);
            let kernel = super::gaussian(sigma, pad as usize, pad as f32);
            let right = super::blurred(&mask, w, h, &kernel);
            let off = got.iter().zip(&right).map(|(g, r)| (f32::from(*g) - r).abs());
            let most = off.fold(0.0, f32::max);
            assert!(most < 2.0, "{most} of 255 at {sigma}");
        }
    }

    /// Against the sum as the formula has it.
    #[test]
    fn a_blur_is_the_plain_sum() {
        let (w, h, sigma) = (23, 31, 3.7);
        let mask: Vec<u8> = (0..w * h).map(|i| (i * 7919 % 256) as u8).collect();
        let (out, pad) = super::soften(&mask, w as u32, h as u32, sigma);
        let pad = pad as i32;
        let kernel = super::gaussian(sigma, pad as usize, pad as f32);
        let k = |d: i32| {
            if d.abs() <= pad {
                kernel[(d + pad) as usize]
            } else {
                0.0
            }
        };
        for (i, v) in out.iter().enumerate() {
            let (x, y) = (
                i as i32 % (w + 2 * pad) - pad,
                i as i32 / (w + 2 * pad) - pad,
            );
            let ink = |i: usize| f32::from(mask[i]) * k(i as i32 % w - x) * k(i as i32 / w - y);
            let sum: f32 = (0..mask.len()).map(ink).sum();
            assert!((f32::from(*v) - sum).abs() < 0.51, "{x} {y}: {v}, {sum}");
        }
    }
}
