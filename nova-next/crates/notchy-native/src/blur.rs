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

pub const GLASS_W: usize = 640;
pub const GLASS_H: usize = 360;

/// The glass behind the open island: the small screen picture (BGRA) stretched to the window, then
/// over it the same, 24 px larger each way, with blur(22px) saturate(180%) brightness(.92).
pub fn glass(small: &[u8], sw: usize, sh: usize) -> Vec<u8> {
    const M: usize = 24;
    let (w, h) = (GLASS_W + 2 * M, GLASS_H + 2 * M);
    // a third of the size is plenty under a 22 px blur, and nine times less work
    const D: usize = 2;
    let (lw, lh) = (w / D, h / D);
    let sample = |fx: f32, fy: f32| -> [f32; 3] {
        let (x, y) = (fx.clamp(0.0, sw as f32 - 1.0), fy.clamp(0.0, sh as f32 - 1.0));
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(sw - 1), (y0 + 1).min(sh - 1));
        let (ax, ay) = (x - x0 as f32, y - y0 as f32);
        std::array::from_fn(|c| {
            let p = |x: usize, y: usize| small[(y * sw + x) * 4 + c] as f32;
            (p(x0, y0) * (1.0 - ax) + p(x1, y0) * ax) * (1.0 - ay) + (p(x0, y1) * (1.0 - ax) + p(x1, y1) * ax) * ay
        })
    };
    let mut big = vec![0f32; lw * lh * 4];
    for y in 0..lh {
        for x in 0..lw {
            let c = sample((x as f32 + 0.5) / lw as f32 * sw as f32 - 0.5, (y as f32 + 0.5) / lh as f32 * sh as f32 - 0.5);
            big[(y * lw + x) * 4..][..4].copy_from_slice(&[c[0], c[1], c[2], 255.0]);
        }
    }
    blur::<4>(&mut big, lw, lh, 22.0 / D as f32);
    for p in big.chunks_exact_mut(4) {
        saturate(p, 1.8);
        p[..3].iter_mut().for_each(|v| *v *= 0.92);
    }
    let mut out = vec![255u8; GLASS_W * GLASS_H * 4];
    for y in 0..GLASS_H {
        let ly = ((y + M) as f32 + 0.5) / D as f32 - 0.5;
        let (y0, ay) = (ly as usize, ly.fract());
        for x in 0..GLASS_W {
            let lx = ((x + M) as f32 + 0.5) / D as f32 - 0.5;
            let (x0, ax) = (lx as usize, lx.fract());
            let p = |c: usize| {
                let q = |x: usize, y: usize| big[(y.min(lh - 1) * lw + x.min(lw - 1)) * 4 + c];
                (q(x0, y0) * (1.0 - ax) + q(x0 + 1, y0) * ax) * (1.0 - ay) + (q(x0, y0 + 1) * (1.0 - ax) + q(x0 + 1, y0 + 1) * ax) * ay
            };
            let a = p(3) / 255.0;
            let under = if a < 0.999 { sample((x as f32 + 0.5) / GLASS_W as f32 * sw as f32 - 0.5, (y as f32 + 0.5) / GLASS_H as f32 * sh as f32 - 0.5) } else { [0.0; 3] };
            for c in 0..3 {
                out[(y * GLASS_W + x) * 4 + c] = (p(c) + under[c] * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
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
        let g = glass(&vec![100u8; 213 * 120 * 4], 213, 120);
        let mid = (180 * GLASS_W + 320) * 4;
        assert_eq!(&g[mid..mid + 4], &[92, 92, 92, 255]);
    }
}
