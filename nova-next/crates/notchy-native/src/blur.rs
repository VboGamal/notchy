// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! Blurs on plain pixels: CSS blur(σ) as three box passes each way (what browsers do for large σ),
//! and the glass (renderer.js onBackdrop) made with it.

/// The three box widths that add up to a Gaussian of `sigma`.
fn boxes(sigma: f32) -> [usize; 3] {
    let ideal = (12.0 * sigma * sigma / 3.0 + 1.0).sqrt();
    let mut lo = ideal.floor() as i32;
    if lo % 2 == 0 {
        lo -= 1;
    }
    let l = lo as f32;
    let m = ((12.0 * sigma * sigma - 3.0 * l * l - 12.0 * l - 9.0) / (-4.0 * l - 4.0)).round() as i32;
    std::array::from_fn(|i| if (i as i32) < m { lo } else { lo + 2 }.max(1) as usize)
}

/// One box pass over a row of pixels of `C` channels; outside the line is transparent.
fn pass<const C: usize>(src: &[f32], dst: &mut [f32], width: usize) {
    let (src, dst) = (src.as_chunks::<C>().0, dst.as_chunks_mut::<C>().0);
    let (r, n, k) = (width / 2, src.len(), 1.0 / width as f32);
    let mut sum = [0f32; C];
    for p in &src[..r.min(n)] {
        (0..C).for_each(|c| sum[c] += p[c]);
    }
    for (i, d) in dst.iter_mut().enumerate() {
        if let Some(p) = src.get(i + r) {
            (0..C).for_each(|c| sum[c] += p[c]);
        }
        if i > r {
            let p = &src[i - r - 1];
            (0..C).for_each(|c| sum[c] -= p[c]);
        }
        (0..C).for_each(|c| d[c] = sum[c] * k);
    }
}
/// The same down the columns, a whole row at a time.
fn pass_down(src: &[f32], dst: &mut [f32], row: usize, h: usize, width: usize) {
    let r = width / 2;
    let k = 1.0 / width as f32;
    let mut sum = vec![0f32; row];
    let line = |y: usize| &src[y * row..(y + 1) * row];
    for y in 0..r.min(h) {
        sum.iter_mut().zip(line(y)).for_each(|(s, v)| *s += v);
    }
    for y in 0..h {
        if y + r < h {
            sum.iter_mut().zip(line(y + r)).for_each(|(s, v)| *s += v);
        }
        if y > r {
            sum.iter_mut().zip(line(y - r - 1)).for_each(|(s, v)| *s -= v);
        }
        dst[y * row..(y + 1) * row].iter_mut().zip(&sum).for_each(|(d, s)| *d = s * k);
    }
}

/// Gaussian blur of a w x h picture of `C` channels, in place.
pub fn blur<const C: usize>(px: &mut Vec<f32>, w: usize, h: usize, sigma: f32) {
    if sigma < 0.05 || w == 0 || h == 0 {
        return;
    }
    let mut tmp = vec![0f32; px.len()];
    let wide = boxes(sigma).into_iter().filter(|b| *b > 1);
    for b in wide.clone() {
        for (from, to) in px.chunks_exact(w * C).zip(tmp.chunks_exact_mut(w * C)) {
            pass::<C>(from, to, b);
        }
        std::mem::swap(px, &mut tmp);
    }
    for b in wide {
        pass_down(px, &mut tmp, w * C, h, b);
        std::mem::swap(px, &mut tmp);
    }
}

/// The top left `w` x `h` of a premultiplied BGRA picture `row` bytes wide, at half its size.
pub fn half(px: &[u8], row: usize, w: usize, h: usize) -> (Vec<f32>, usize, usize) {
    let (hw, hh) = (w.div_ceil(2), h.div_ceil(2));
    let mut out = vec![0f32; hw * hh * 4];
    for (y, to) in out.chunks_exact_mut(hw * 4).enumerate() {
        let (a, b) = (&px[2 * y * row..][..w * 4], &px[(2 * y + 1).min(h - 1) * row..][..w * 4]);
        for x in 0..hw {
            let (l, r) = (2 * x * 4, (2 * x + 1).min(w - 1) * 4);
            for c in 0..4 {
                to[x * 4 + c] = (a[l + c] as u32 + a[r + c] as u32 + b[l + c] as u32 + b[r + c] as u32) as f32 / 4.0;
            }
        }
    }
    (out, hw, hh)
}

/// CSS saturate(s) on premultiplied BGRA (0..255).
pub fn saturate(p: &mut [f32], s: f32) {
    let (b, g, r) = (p[0], p[1], p[2]);
    let l = 0.213 * r + 0.715 * g + 0.072 * b;
    for (c, v) in [b, g, r].into_iter().enumerate() {
        p[c] = (l + (v - l) * s).clamp(0.0, p[3].max(0.0)); // the running sums can end a hair under 0
    }
}

/// A row of `row` (4 channels a pixel) at `at`: which pixels, and how much of the second.
fn across(row: impl Fn(usize) -> f32, at: &[(usize, usize, f32)], to: &mut [f32]) {
    for (t, &(l, r, a)) in to.as_chunks_mut::<4>().0.iter_mut().zip(at) {
        *t = std::array::from_fn(|c| row(l * 4 + c) * (1.0 - a) + row(r * 4 + c) * a);
    }
}
/// A picture of `line(y, x)` stretched by bilinear steps; `put` gets each row. Two rows next to each other are kept.
fn stretch(line: impl Fn(usize, usize) -> f32, xs: &[(usize, usize, f32)], ys: impl Iterator<Item = (usize, usize, f32)>, mut put: impl FnMut(usize, &[f32], &[f32], f32)) {
    let mut kept = [(usize::MAX, vec![0f32; xs.len() * 4]), (usize::MAX, vec![0f32; xs.len() * 4])];
    for (i, (t, b, a)) in ys.enumerate() {
        if kept[1].0 == t {
            kept.swap(0, 1);
        }
        for (k, y) in kept.iter_mut().zip([t, b]) {
            if k.0 != y {
                across(|x| line(y, x), xs, &mut k.1);
                k.0 = y;
            }
        }
        put(i, &kept[0].1, &kept[1].1, a);
    }
}

/// The glass behind an open window: the small screen picture (BGRA) stretched to it, `gw` x `gh`, then
/// over it the same, 24 px larger each way, with blur(22px) saturate(180%) brightness(.92).
pub fn glass(small: &[u8], sw: usize, sh: usize, gw: usize, gh: usize) -> Vec<u8> {
    const M: usize = 24;
    let (w, h) = (gw + 2 * M, gh + 2 * M);
    // a third of the size is plenty under a 22 px blur, and nine times less work
    const D: usize = 2;
    let (lw, lh) = (w / D, h / D);
    // `n` steps over `of` pixels, the ends held
    let fit = |n: usize, of: usize| (0..n).map(move |i| {
        let f = ((i as f32 + 0.5) / n as f32 * of as f32 - 0.5).clamp(0.0, of as f32 - 1.0);
        (f as usize, (f as usize + 1).min(of - 1), f - f as usize as f32)
    });
    let from_small = |y: usize, x: usize| small[y * sw * 4 + x] as f32;
    let mut big = vec![255f32; lw * lh * 4];
    stretch(from_small, &fit(lw, sw).collect::<Vec<_>>(), fit(lh, sh), |y, t, b, a| {
        for (o, (t, b)) in big[y * lw * 4..][..lw * 4].as_chunks_mut::<4>().0.iter_mut().zip(t.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0)) {
            (0..3).for_each(|c| o[c] = t[c] * (1.0 - a) + b[c] * a);
        }
    });
    blur::<4>(&mut big, lw, lh, 22.0 / D as f32);
    for p in big.chunks_exact_mut(4) {
        saturate(p, 1.8);
        p[..3].iter_mut().for_each(|v| *v *= 0.92);
    }
    // the blurred one at the window's size, over the sharp one where its edge lets that through
    let inner = |n: usize, of: usize| (0..n).map(move |i| {
        let f = ((i + M) as f32 + 0.5) / D as f32 - 0.5;
        ((f as usize).min(of - 1), (f as usize + 1).min(of - 1), f.fract())
    });
    let (sharp_x, sharp_y): (Vec<_>, Vec<_>) = (fit(gw, sw).collect(), fit(gh, sh).collect());
    let mut out = vec![255u8; gw * gh * 4];
    stretch(|y, x| big[y * lw * 4 + x], &inner(gw, lw).collect::<Vec<_>>(), inner(gh, lh), |y, t, b, a| {
        for (x, (o, (t, b))) in out[y * gw * 4..][..gw * 4].as_chunks_mut::<4>().0.iter_mut().zip(t.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0)).enumerate() {
            let mut p: [f32; 4] = std::array::from_fn(|c| t[c] * (1.0 - a) + b[c] * a);
            let part = p[3] / 255.0;
            if part < 0.999 {
                let ((l, r, ax), (up, low, ay)) = (sharp_x[x], sharp_y[y]);
                for c in 0..3 {
                    let line = |y| from_small(y, l * 4 + c) * (1.0 - ax) + from_small(y, r * 4 + c) * ax;
                    p[c] += (line(up) * (1.0 - ay) + line(low) * ay) * (1.0 - part);
                }
            }
            *o = [(p[0] + 0.5) as u8, (p[1] + 0.5) as u8, (p[2] + 0.5) as u8, 255];
        }
    });
    out
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_keeps_the_light_and_spreads_by_sigma() {
        let (w, h) = (101, 101);
        let mut p = vec![0f32; w * h];
        p[50 * w + 50] = 1000.0;
        blur::<1>(&mut p, w, h, 8.0);
        let sum: f32 = p.iter().sum();
        let var: f32 = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| p[y * w + x] * (x as f32 - 50.0).powi(2)).sum::<f32>() / sum;
        assert!((sum - 1000.0).abs() < 1.0, "{sum}");
        assert!((var.sqrt() - 8.0).abs() < 0.3, "{}", var.sqrt());
    }

    #[test]
    fn grey_glass_is_grey_times_brightness() {
        let g = glass(&vec![100u8; 213 * 120 * 4], 213, 120, 640, 360);
        let mid = (180 * 640 + 320) * 4;
        assert_eq!(&g[mid..mid + 4], &[92, 92, 92, 255]);
    }
}
