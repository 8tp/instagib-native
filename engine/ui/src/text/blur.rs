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
fn grow(mask: &[u8], w: u32, h: u32, r: f32) -> (Vec<u8>, u32) {
    let reach = r.ceil() as i32;
    let (gw, gh) = (w as i32 + 2 * reach, h as i32 + 2 * reach);
    let mut out = vec![0u8; (gw * gh) as usize];
    let near = |x: i32, y: i32| (r + 1.0 - ((x * x + y * y) as f32).sqrt()).clamp(0.0, 1.0);
    for (i, v) in mask.iter().enumerate().filter(|(_, v)| **v > 0) {
        let (x, y) = (i as i32 % w as i32 + reach, i as i32 / w as i32 + reach);
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                let to = &mut out[((y + dy) * gw + x + dx) as usize];
                *to = (*to).max((*v as f32 * near(dx, dy)) as u8);
            }
        }
    }
    (out, reach as u32)
}

/// Blurs a coverage bitmap. Returns the larger bitmap and how far it grew on each side.
///
/// A title's glow takes millions of steps, so both passes add whole rows, which the compiler
/// turns into vector code. Adding up pixel by pixel took a frame.
fn soften(mask: &[u8], w: u32, h: u32, sigma: f32) -> (Vec<u8>, u32) {
    let pad = (sigma * 2.5).ceil() as usize;
    let (w, h) = (w as usize, h as usize);
    let (gw, gh) = (w + 2 * pad, h + 2 * pad);
    let kernel = gaussian(sigma, pad);
    let mut across = vec![0.0f32; gw * h];
    let mut row = vec![0.0f32; w];
    for (from, to) in mask.chunks_exact(w).zip(across.chunks_exact_mut(gw)) {
        for (r, v) in row.iter_mut().zip(from) {
            *r = f32::from(*v);
        }
        for (i, k) in kernel.iter().enumerate() {
            add(&mut to[2 * pad - i..][..w], &row, *k);
        }
    }
    let mut down = vec![0.0f32; gw * gh];
    for (y, from) in across.chunks_exact(gw).enumerate() {
        for (i, k) in kernel.iter().enumerate() {
            add(&mut down[(y + 2 * pad - i) * gw..][..gw], from, *k);
        }
    }
    (down.iter().map(|v| (v + 0.5) as u8).collect(), pad as u32)
}

fn add(to: &mut [f32], from: &[f32], k: f32) {
    for (t, f) in to.iter_mut().zip(from) {
        *t += f * k;
    }
}

fn gaussian(sigma: f32, reach: usize) -> Vec<f32> {
    let k: Vec<f32> = (0..=2 * reach)
        .map(|i| {
            let d = (i as f32 - reach as f32) / sigma.max(0.01);
            (-0.5 * d * d).exp()
        })
        .collect();
    let sum: f32 = k.iter().sum();
    k.iter().map(|v| v / sum).collect()
}

#[cfg(test)]
mod tests {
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

    /// Against the sum as the formula has it.
    #[test]
    fn a_blur_is_the_plain_sum() {
        let (w, h, sigma) = (23, 31, 3.7);
        let mask: Vec<u8> = (0..w * h).map(|i| (i * 7919 % 256) as u8).collect();
        let (out, pad) = super::soften(&mask, w as u32, h as u32, sigma);
        let pad = pad as i32;
        let kernel = super::gaussian(sigma, pad as usize);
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
