// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! What the Store's package shows in place of a team's crest: its short name on its own colours, in
//! one of six looks the user chooses among (Settings, Matches). Drawn here pixel by pixel, once a
//! team, from the outlines of the letters (assets/fonts/team-letters.txt, made by team-letters.py).
use std::sync::atomic::{AtomicUsize, Ordering};

/// The looks as features.json says them.
pub const LOOKS: [&str; 6] = ["slash", "neon", "block", "liquid", "coin", "scarf"];
/// How much wider than its place a drawing is, for its glow and its loose ends.
pub const WIDE: f32 = 1.4;

static LOOK: AtomicUsize = AtomicUsize::new(0);
/// Another look: true when it isn't the one in use.
pub fn choose(name: &str) -> bool {
    let i = LOOKS.iter().position(|l| *l == name).unwrap_or(0);
    LOOK.swap(i, Ordering::Relaxed) != i
}
pub fn chosen() -> &'static str {
    LOOKS[LOOK.load(Ordering::Relaxed)]
}

/// The other builds never draw one and don't carry the letters.
const LETTERS: &str = if cfg!(any(test, feature = "store")) { include_str!("../../../assets/fonts/team-letters.txt") } else { "" };

type Rgb = [f32; 3];
type P = (f32, f32);
type Mask = Vec<f32>;
const WHITE: Rgb = [255.0; 3];
const BLACK: Rgb = [0.0; 3];
const INK: Rgb = [20.0, 22.0, 28.0];

fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}
fn light(c: Rgb) -> f32 {
    0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
}
/// How far a colour is from grey, 0 to 1.
fn depth(c: Rgb) -> f32 {
    let hi = c[0].max(c[1]).max(c[2]);
    (hi - c[0].min(c[1]).min(c[2])) / hi.max(1.0)
}
/// As a lit tube shows it.
fn lit(c: Rgb) -> Rgb {
    if depth(c) < 0.15 {
        return WHITE;
    }
    let hi = c[0].max(c[1]).max(c[2]);
    let pale = (depth(c) - 0.72).max(0.0);
    mix(c.map(|v| v * 255.0 / hi), WHITE, pale)
}
/// The colour at `t` between stops.
fn ramp(stops: &[(f32, Rgb, f32)], t: f32) -> (Rgb, f32) {
    let i = stops.iter().position(|s| s.0 > t).unwrap_or(stops.len());
    if i == 0 {
        return (stops[0].1, stops[0].2);
    }
    if i == stops.len() {
        return (stops[i - 1].1, stops[i - 1].2);
    }
    let (a, b) = (stops[i - 1], stops[i]);
    let k = (t - a.0) / (b.0 - a.0);
    (mix(a.1, b.1, k), a.2 + (b.2 - a.2) * k)
}

/// Closed outlines from path data: absolute M, L, H, V, Q, C and Z.
fn outline(d: &str) -> Vec<Vec<P>> {
    let mut out: Vec<Vec<P>> = Vec::new();
    let mut at = (0.0, 0.0);
    let mut rest = d;
    while let Some(op) = rest.chars().next() {
        let end = rest[1..].find(|c: char| c.is_ascii_alphabetic()).map_or(rest.len(), |i| i + 1);
        let n: Vec<f32> = rest[1..end].split([',', ' ']).filter_map(|v| v.parse().ok()).collect();
        rest = &rest[end..];
        let mut bend = |f: &dyn Fn(f32) -> P| (1..=8).for_each(|i| if let Some(l) = out.last_mut() { l.push(f(i as f32 / 8.0)) });
        match (op, &n[..]) {
            ('M', &[x, y]) => (out.push(vec![(x, y)]), at = (x, y)).1,
            ('L', &[x, y]) => (bend(&|t| (at.0 + (x - at.0) * t.floor(), at.1 + (y - at.1) * t.floor())), at = (x, y)).1,
            ('H', &[x]) => (bend(&|t| (at.0 + (x - at.0) * t, at.1)), at.0 = x).1,
            ('V', &[y]) => (bend(&|t| (at.0, at.1 + (y - at.1) * t)), at.1 = y).1,
            ('Q', &[a, b, x, y]) => {
                bend(&|t| { let u = 1.0 - t; (u * u * at.0 + 2.0 * u * t * a + t * t * x, u * u * at.1 + 2.0 * u * t * b + t * t * y) });
                at = (x, y);
            }
            ('C', &[a, b, c, e, x, y]) => {
                bend(&|t| {
                    let u = 1.0 - t;
                    let v = |p: f32, q: f32, r: f32, s: f32| u * u * u * p + 3.0 * u * u * t * q + 3.0 * u * t * t * r + t * t * t * s;
                    (v(at.0, a, c, x), v(at.1, b, e, y))
                });
                at = (x, y);
            }
            _ => {}
        }
        out.iter_mut().for_each(|l| l.dedup());
    }
    out
}
fn moved(o: &[Vec<P>], f: impl Fn(P) -> P) -> Vec<Vec<P>> {
    o.iter().map(|l| l.iter().map(|p| f(*p)).collect()).collect()
}
fn around(x: f32, y: f32, w: f32, h: f32, r: f32) -> Vec<Vec<P>> {
    // eight points a quarter
    let arc = |cx: f32, cy: f32, from: f32| (0..=8).map(move |i| { let a = (from + i as f32 * 11.25).to_radians(); (cx + r * a.cos(), cy + r * a.sin()) });
    vec![arc(x + w - r, y + r, 270.0).chain(arc(x + w - r, y + h - r, 0.0)).chain(arc(x + r, y + h - r, 90.0)).chain(arc(x + r, y + r, 180.0)).collect()]
}

/// A name's letters, its middle at `x` and standing on `y`, no wider than `room`.
fn letters(face: &str, name: &str, size: f32, x: f32, y: f32, room: f32) -> Vec<Vec<P>> {
    let face = LETTERS.split('#').find(|f| f.lines().next() == Some(face)).unwrap_or("");
    let of = |c: char| face.lines().skip(1).find(|l| l.starts_with(c)).and_then(|l| {
        let (w, d) = l[1..].trim_start().split_once(' ')?;
        Some((w.parse::<f32>().ok()?, d))
    });
    let set: Vec<(f32, &str)> = name.chars().filter_map(of).collect();
    let wide = set.iter().map(|l| l.0).sum::<f32>() * size / 1000.0;
    // a longer name keeps its middle line
    let fit = (room / wide.max(1.0)).min(1.0);
    let (k, y) = (size * fit / 1000.0, y - size * 0.36 * (1.0 - fit));
    let mut pen = x - wide * fit / 2.0;
    let mut out = Vec::new();
    for (w, d) in set {
        out.extend(moved(&outline(d), |(a, b)| (pen + a * k, y + b * k)));
        pen += w * k;
    }
    out
}

/// A drawing on its way: `n` pixels a side, places given in hundredths of the crest's side.
struct Canvas {
    n: usize,
    k: f32,
    px: Vec<[f32; 4]>,
}
impl Canvas {
    fn at(&self, p: P) -> P {
        let edge = 50.0 * (WIDE - 1.0);
        ((p.0 + edge) * self.k, (p.1 + edge) * self.k)
    }
    /// How much of every pixel is inside, from the area each side of the outline sweeps.
    fn inside(&self, o: &[Vec<P>]) -> Mask {
        let n = self.n;
        let mut add = vec![0f32; n * (n + 2)];
        for l in o {
            for i in 0..l.len() {
                let (a, b) = (self.at(l[i]), self.at(l[(i + 1) % l.len()]));
                if a.1 == b.1 {
                    continue;
                }
                let (way, a, b) = if a.1 < b.1 { (1.0, a, b) } else { (-1.0, b, a) };
                let slope = (b.0 - a.0) / (b.1 - a.1);
                for y in a.1.max(0.0) as usize..(b.1.ceil().max(0.0) as usize).min(n) {
                    let (top, foot) = (a.1.max(y as f32), b.1.min(y as f32 + 1.0));
                    if foot <= top {
                        continue;
                    }
                    let x = |v: f32| (a.0 + (v - a.1) * slope).clamp(0.0, n as f32);
                    let (p, q) = (x(top), x(foot));
                    let (l, r, tall) = (p.min(q), p.max(q), way * (foot - top));
                    // what lies left of the side, pixel by pixel
                    let left = |v: f32| if r - l < 1e-4 { (v - l).max(0.0) } else if v <= l { 0.0 } else if v >= r { v - (l + r) / 2.0 } else { (v - l) * (v - l) / (2.0 * (r - l)) };
                    let mut was = 0.0;
                    for c in l as usize..=(r.ceil() as usize).min(n) {
                        let now = left(c as f32 + 1.0) - left(c as f32);
                        add[y * (n + 2) + c] += tall * (now - was);
                        was = now;
                    }
                    let c = (r.ceil() as usize).min(n) + 1;
                    add[y * (n + 2) + c] += tall * (1.0 - was);
                }
            }
        }
        let mut out = Vec::with_capacity(n * n);
        for row in add.chunks(n + 2) {
            let mut sum = 0.0;
            out.extend(row[..n].iter().map(|v| { sum += v; sum.abs().min(1.0) }));
        }
        out
    }
    /// A line with round ends along each outline, closed or not.
    fn line(&self, o: &[Vec<P>], wide: f32, closed: bool) -> Mask {
        let (n, r) = (self.n, wide * self.k / 2.0);
        // thinner than a pixel is fainter
        let (r, most) = (r.max(0.5), (r / 0.5).min(1.0));
        let mut out = vec![0f32; n * n];
        for l in o {
            for i in 0..if closed { l.len() } else { l.len() - 1 } {
                let (a, b) = (self.at(l[i]), self.at(l[(i + 1) % l.len()]));
                let span = |p: f32, q: f32| (p.min(q) - r - 1.0).max(0.0) as usize..((p.max(q) + r + 2.0).max(0.0) as usize).min(n);
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let long = (dx * dx + dy * dy).max(1e-6);
                for y in span(a.1, b.1) {
                    for x in span(a.0, b.0) {
                        let (px, py) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
                        let t = ((px * dx + py * dy) / long).clamp(0.0, 1.0);
                        let v = (r + 0.5 - (px - t * dx).hypot(py - t * dy)).clamp(0.0, 1.0) * most;
                        let o = &mut out[y * n + x];
                        *o = o.max(v);
                    }
                }
            }
        }
        out
    }
    fn blurred(&self, m: &Mask, by: f32) -> Mask {
        let (n, s) = (self.n, (by * self.k).max(0.3));
        let r = (s * 3.0).ceil() as usize;
        let w: Vec<f32> = (0..=2 * r).map(|i| (-(i as f32 - r as f32).powi(2) / (2.0 * s * s)).exp()).collect();
        let all: f32 = w.iter().sum();
        // along the rows and turned, twice
        let pass = |m: &[f32]| {
            let mut out = vec![0f32; n * n];
            for (y, row) in m.chunks(n).enumerate().filter(|(_, r)| r.iter().any(|v| *v > 0.0)) {
                for x in 0..n {
                    let (from, to) = (x.saturating_sub(r), (x + r + 1).min(n));
                    out[x * n + y] = row[from..to].iter().zip(&w[from + r - x..]).map(|(a, b)| a * b).sum::<f32>() / all;
                }
            }
            out
        };
        pass(&pass(m))
    }
    /// Colour, by place, over what is there.
    fn paint(&mut self, m: &Mask, c: impl Fn(f32, f32) -> (Rgb, f32)) {
        let (n, k, edge) = (self.n, self.k, 50.0 * (WIDE - 1.0));
        for (i, (p, m)) in self.px.iter_mut().zip(m).enumerate().filter(|(_, (_, m))| **m > 0.0) {
            let (c, a) = c(((i % n) as f32 + 0.5) / k - edge, ((i / n) as f32 + 0.5) / k - edge);
            let a = (a * m).clamp(0.0, 1.0);
            for (p, c) in p.iter_mut().zip([c[2], c[1], c[0], 255.0]) {
                *p = *p * (1.0 - a) + c * a;
            }
        }
    }
    fn fill(&mut self, m: &Mask, c: Rgb, a: f32) {
        self.paint(m, |_, _| (c, a));
    }
}
fn both(a: Mask, b: &Mask) -> Mask {
    a.into_iter().zip(b).map(|(a, b)| a * b).collect()
}

/// A team's short name, `side * WIDE` pixels wide and high (BGRA, premultiplied).
pub fn draw(look: &str, name: &str, [a, b]: [Rgb; 2], side: f32) -> (usize, Vec<u8>) {
    let n = (side * WIDE).round().max(1.0) as usize;
    let mut c = Canvas { n, k: n as f32 / (100.0 * WIDE), px: vec![[0.0; 4]; n * n] };
    // two colours too alike to tell apart
    let near = (0..3).map(|i| (a[i] - b[i]).abs()).sum::<f32>() < 60.0;
    let b = if !near { b } else if light(a) > 150.0 { mix(b, BLACK, 0.45) } else { mix(b, WHITE, 0.6) };
    let on = if light(a) > 150.0 { INK } else { WHITE };
    match look {
        "neon" => neon(&mut c, name, a, b),
        "block" => block(&mut c, name, a, b),
        "liquid" => liquid(&mut c, name, a, b, on),
        "coin" => coin(&mut c, name, a, b, on),
        "scarf" => scarf(&mut c, name, a, b, on),
        _ => slash(&mut c, name, a, b, on),
    }
    (n, c.px.iter().flatten().map(|v| v.round() as u8).collect())
}

/// The same pixels as a web page's canvas takes them: RGBA, the colours whole.
pub fn for_page(px: &[u8]) -> Vec<u8> {
    px.chunks(4).flat_map(|p| {
        let whole = |v: u8| if p[3] == 0 { 0 } else { (v as u32 * 255 / p[3] as u32).min(255) as u8 };
        [whole(p[2]), whole(p[1]), whole(p[0]), p[3]]
    }).collect()
}

/// As a sports channel shows it: a slanted plate with speed behind it.
fn slash(c: &mut Canvas, name: &str, a: Rgb, b: Rgb, on: Rgb) {
    let speed = c.line(&[vec![(12.0, 26.0), (4.0, 26.0)], vec![(9.0, 40.0), (-5.0, 40.0)], vec![(3.0, 54.0), (-9.0, 54.0)]], 4.0, false);
    c.fill(&speed, b, 0.85);
    let plate = c.inside(&outline("M20,18L100,18L80,82L0,82"));
    c.fill(&plate, a, 1.0);
    let foot = both(c.inside(&outline("M-6,100L2,70L100,70L100,100")), &plate);
    c.fill(&foot, b, 1.0);
    c.paint(&plate, |_, y| ramp(&[(0.0, WHITE, 0.38), (48.0, WHITE, 0.06), (50.0, BLACK, 0.06), (100.0, BLACK, 0.36)], y));
    let streak = both(c.inside(&outline("M66,0L78,0L48,100L36,100")), &plate);
    c.fill(&streak, WHITE, 0.2);
    if on == WHITE {
        let under = c.blurred(&c.inside(&letters("italic", name, 48.0, 49.5, 64.0, 73.0)), 1.5);
        c.fill(&under, BLACK, 0.6);
    }
    let said = c.inside(&letters("italic", name, 48.0, 49.5, 62.0, 73.0));
    c.fill(&said, on, 1.0);
}

fn neon(c: &mut Canvas, name: &str, a: Rgb, b: Rgb) {
    // a white team's light takes its second colour
    let (n, m) = if depth(a) < 0.15 && depth(b) >= 0.15 { (lit(b), WHITE) } else { (lit(a), lit(b)) };
    let word = letters("square", name, 56.0, 50.0, 62.0, 92.0);
    let bar = [vec![(8.0, 80.0), (92.0, 80.0)]];
    let said = c.inside(&word);
    let glow = c.blurred(&said, 7.0);
    c.fill(&glow, n, 0.95);
    let glow = c.blurred(&c.line(&bar, 12.0, false), 7.0);
    c.fill(&glow, m, 0.9);
    let glow = c.blurred(&c.line(&word, 5.0, true), 2.4);
    c.fill(&glow, n, 1.0);
    c.fill(&said, mix(n, WHITE, 0.72), 1.0);
    let tube = c.line(&bar, 6.0, false);
    c.fill(&tube, m, 1.0);
    let shine = c.line(&[vec![(10.0, 79.0), (90.0, 79.0)]], 1.8, false);
    c.fill(&shine, WHITE, 0.8);
}

fn block(c: &mut Canvas, name: &str, a: Rgb, b: Rgb) {
    let word = letters("poster", name, 64.0, 48.0, 70.0, 94.0);
    for i in (1..=9).rev().map(|i| i as f32) {
        let deep = c.inside(&moved(&word, |p| (p.0 + i, p.1 + i)));
        c.fill(&deep, mix(b, BLACK, 0.2 + 0.35 * i / 9.0), 1.0);
    }
    let front = c.inside(&word);
    c.paint(&front, |_, y| ramp(&[(15.0, mix(a, WHITE, 0.42), 1.0), (42.0, a, 1.0), (70.0, mix(a, BLACK, 0.18), 1.0)], y));
    let rim = c.line(&word, 1.6, true);
    c.fill(&rim, WHITE, 0.75);
}

fn liquid(c: &mut Canvas, name: &str, a: Rgb, b: Rgb, on: Rgb) {
    let under = c.blurred(&c.inside(&around(6.0, 28.0, 88.0, 54.0, 27.0)), 9.0);
    c.fill(&under, b, 0.6);
    let pill = c.inside(&around(2.0, 20.0, 96.0, 60.0, 30.0));
    c.fill(&pill, mix(a, BLACK, 0.08), 1.0);
    for (x, y, r, v) in [(88.0, 72.0, 36.0, b), (14.0, 24.0, 20.0, mix(a, WHITE, 0.35))] {
        let drop = both(c.blurred(&c.inside(&around(x - r, y - r, 2.0 * r, 2.0 * r, r)), 9.0), &pill);
        c.fill(&drop, v, 1.0);
    }
    // the letters read over a drop of their own colour too
    let word = letters("square", name, 41.0, 50.0, 64.5, 80.0);
    let under = both(c.blurred(&c.line(&word, 5.0, true), 2.5), &pill);
    c.fill(&under, mix(a, if on == WHITE { BLACK } else { WHITE }, 0.45), 0.8);
    let shine = c.inside(&around(9.0, 23.0, 82.0, 25.0, 12.5));
    c.paint(&shine, |_, y| ramp(&[(23.0, WHITE, 0.62), (33.5, WHITE, 0.08), (48.0, WHITE, 0.0)], y));
    let rim = c.line(&around(3.0, 21.0, 94.0, 58.0, 29.0), 1.8, true);
    c.fill(&rim, WHITE, 0.75);
    let said = c.inside(&word);
    c.fill(&said, on, 1.0);
}

fn coin(c: &mut Canvas, name: &str, a: Rgb, b: Rgb, on: Rgb) {
    let (hi, lo) = (mix(b, WHITE, 0.62), mix(b, BLACK, 0.42));
    let disc = |c: &Canvas, r: f32| c.inside(&around(50.0 - r, 50.0 - r, 2.0 * r, 2.0 * r, r));
    let along = |x: f32, y: f32| ((x - 12.4) * 0.8 + (y - 3.0)) / 154.0;
    let rim = disc(c, 47.0);
    c.paint(&rim, |x, y| ramp(&[(0.0, hi, 1.0), (0.3, b, 1.0), (0.46, hi, 1.0), (0.62, lo, 1.0), (0.85, b, 1.0), (1.0, hi, 1.0)], along(x, y)));
    let edge = c.line(&around(3.8, 3.8, 92.4, 92.4, 46.2), 1.2, true);
    c.fill(&edge, WHITE, 0.45);
    let step = disc(c, 39.0);
    c.paint(&step, |x, y| ramp(&[(0.0, b, 1.0), (0.5, lo, 1.0), (1.0, hi, 1.0)], along(x, y)));
    let face = disc(c, 36.0);
    c.paint(&face, |x, y| ramp(&[(0.0, mix(a, WHITE, 0.45), 1.0), (0.55, a, 1.0), (1.0, mix(a, BLACK, 0.4), 1.0)], (x - 39.2).hypot(y - 28.4) / 68.4));
    let streak = both(c.inside(&outline("M58,0L72,0L34,100L20,100")), &face);
    c.fill(&streak, WHITE, 0.16);
    let word = letters("poster", name, 33.0, 50.0, 62.0, 58.0);
    let under = c.inside(&moved(&word, |p| (p.0 + 0.8, p.1 + 1.5)));
    c.fill(&under, if on == WHITE { BLACK } else { WHITE }, 0.55);
    let said = c.inside(&word);
    c.fill(&said, on, 1.0);
}

fn scarf(c: &mut Canvas, name: &str, a: Rgb, b: Rgb, on: Rgb) {
    let ends: Vec<Vec<P>> = (0..5).map(|i| i as f32 * 8.0).flat_map(|y| [vec![(0.0, 36.0 + y), (-7.0, 36.0 + y)], vec![(100.0, 34.0 + y), (107.0, 34.0 + y)]]).collect();
    let ends = c.line(&ends, 3.6, false);
    c.fill(&ends, b, 1.0);
    let cloth = c.inside(&outline("M0,30C22,14,40,44,62,32C78,23,88,22,100,28L100,72C88,66,78,67,62,76C40,88,22,58,0,74"));
    c.fill(&cloth, a, 1.0);
    let bands = c.inside(&[around(0.0, 0.0, 9.0, 100.0, 0.0), around(91.0, 0.0, 9.0, 100.0, 0.0)].concat());
    let bands = both(bands, &cloth);
    c.fill(&bands, b, 1.0);
    let hems = both(c.line(&outline("M0,35C22,19,40,49,62,37C78,28,88,27,100,33M0,69C22,53,40,83,62,71C78,62,88,61,100,67"), 5.0, false), &cloth);
    c.fill(&hems, b, 1.0);
    let (sin, cos) = 5f32.to_radians().sin_cos();
    let word = moved(&letters("poster", name, 30.0, 50.0, 63.0, 76.0), |(x, y)| (50.0 + (x - 50.0) * cos - (y - 52.0) * sin, 52.0 + (x - 50.0) * sin + (y - 52.0) * cos));
    let said = c.inside(&word);
    c.fill(&said, on, 1.0);
    c.paint(&cloth, |x, y| ramp(&[(0.0, BLACK, 0.25), (0.2, WHITE, 0.3), (0.5, BLACK, 0.28), (0.8, WHITE, 0.26), (1.0, BLACK, 0.2)], (x + (y - 23.0) * 0.05) / 100.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_look_draws_every_name_inside_its_room() {
        let (blue, red) = ([43.0, 79.0, 163.0], [178.0, 34.0, 68.0]);
        for look in LOOKS {
            for name in ["BAR", "WWWW", "I", "1899", ""] {
                for side in [19.0, 72.0] {
                    let (n, px) = draw(look, name, [blue, red], side);
                    assert_eq!(px.len(), n * n * 4);
                    // premultiplied: no colour above its own cover
                    assert!(px.chunks(4).all(|p| p[..3].iter().all(|v| *v <= p[3])), "{look} {name}");
                }
            }
            assert_ne!(draw(look, "BAR", [blue, red], 72.0).1, draw(look, "RMA", [blue, red], 72.0).1, "{look} says the name");
        }
        for face in ["italic", "poster", "square"] {
            for c in ('A'..='Z').chain('0'..='9') {
                assert!(!letters(face, &c.to_string(), 50.0, 50.0, 60.0, 90.0).is_empty(), "{face} {c}");
            }
            let xs: Vec<f32> = letters(face, "WWWW", 60.0, 50.0, 60.0, 80.0).concat().iter().map(|p| p.0).collect();
            assert!(xs.iter().all(|x| (8.0..=92.0).contains(x)));
        }
    }
}
