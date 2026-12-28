//! The moving themes: what lies under the open island's words. All of it is made on the CPU, straight
//! into a picture: soft light in coarse cells stretched over the pixels, and only what is sharp (bolts,
//! windows, stars, sparks) pixel by pixel. Always the whole open island's: a smaller one shows a part
//! of it, so nothing is drawn while it grows. Nothing here knows Windows: `cargo test` draws it anywhere.
use std::f32::consts::{PI, TAU};

type C = [f32; 3];

/// The open island's box and corners, CSS px, and the play button the effects come from.
const W: f32 = 500.0;
const H: f32 = 260.0;
const ROUND: f32 = 34.0;
const HEART: (f32, f32) = (324.0, 185.4);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Electric,
    Chrome,
    Hole,
    City,
    Flares,
    Balls,
}
impl Kind {
    pub fn parse(s: &str) -> Option<Kind> {
        Some(match s {
            "electric" => Kind::Electric,
            "chrome" => Kind::Chrome,
            "blackhole" => Kind::Hole,
            "neon" => Kind::City,
            "flares" => Kind::Flares,
            "balls" => Kind::Balls,
            _ => return None,
        })
    }
}

/// The moment to draw: the effects' own clock, how hard the song hits and how loud it is (0..1), and
/// how long ago the island opened.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Now {
    pub t: f32,
    pub hit: f32,
    pub loud: f32,
    pub age: f32,
    /// the Media tab: only its words need calm; under the others all of it is dimmer
    pub media: bool,
    /// the island is open, not the card or the peek: its edge is lit
    pub open: bool,
}

/// From the speakers' peak to a beat: what is louder than the moment before it is a hit.
#[derive(Default)]
pub struct Beat {
    slow: f32,
    top: f32,
    pub hit: f32,
    pub loud: f32,
}
impl Beat {
    pub fn hear(&mut self, peak: f32, dt: f32) {
        // against the loudest of the last seconds, so a quiet speaker dances as well
        self.top = (self.top * (-dt / 6.0).exp()).max(peak).max(0.02);
        let v = peak / self.top;
        let rise = ((v - self.slow) * 2.6 - 0.12).clamp(0.0, 1.0);
        self.slow += (v - self.slow) * (1.0 - (-dt / 0.16).exp());
        self.hit = (self.hit * (-dt / 0.17).exp()).max(rise);
        self.loud += (v - self.loud) * (1.0 - (-dt / 0.09).exp());
    }
}

/// One cell of the black hole's disc that never changes: only the noise in it turns.
#[derive(Clone, Copy)]
struct Swirl {
    at: u32,
    r: f32,
    a: f32,
    speed: f32,
    c: C,
}

pub struct Fx {
    kind: Kind,
    k: f32,
    pub w: usize,
    pub h: usize,
    /// BGRA, opaque
    pub px: Vec<u8>,
    noise: Vec<f32>,
    cells: Vec<C>,
    /// near the edge: which pixel, how far inside, and where along the edge
    rim: Vec<(u32, f32, f32)>,
    calm: Vec<u8>,
    dist: Vec<f32>,
    swirl: Vec<Swirl>,
    crowd: Vec<u8>,
    drawn: Option<Now>,
}

const TILE: usize = 256;

fn h1(n: f32) -> f32 {
    let v = (n * 12.9898 + 4.1414).sin() * 43758.547;
    v - v.floor()
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn mix3(a: C, b: C, t: f32) -> C {
    [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)]
}
fn add3(a: &mut C, b: C, k: f32) {
    for i in 0..3 {
        a[i] += b[i] * k;
    }
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let x = ((x - a) / (b - a)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
fn fract(x: f32) -> f32 {
    x - x.floor()
}
/// Light to what a screen shows (a film's curve), 0..255.
fn film(x: f32) -> f32 {
    let x = x.max(0.0);
    255.0 * (x * (2.51 * x + 0.03) / (x * (2.43 * x + 0.59) + 0.14)).min(1.0)
}
/// e^-x, near enough for light.
fn fade(x: f32) -> f32 {
    let x = 1.0 + x.max(0.0) * 0.125;
    let x = x * x;
    let x = x * x;
    1.0 / (x * x)
}

/// Clouds that repeat every 16 units, in both directions: made once, then only looked up.
fn clouds() -> Vec<f32> {
    let mut out = vec![0.0; TILE * TILE];
    let mut share = 0.5;
    for o in 0..4 {
        let n = 16usize << o;
        let step = TILE / n;
        let at = |x: usize, y: usize| h1(((x % n) * 57 + (y % n) * 131 + o * 977) as f32 * 0.7);
        let grid: Vec<f32> = (0..n * n).map(|i| at(i % n, i / n)).collect();
        for y in 0..TILE {
            let (gy, fy) = (y / step, smooth(0.0, 1.0, (y % step) as f32 / step as f32));
            for x in 0..TILE {
                let (gx, fx) = (x / step, smooth(0.0, 1.0, (x % step) as f32 / step as f32));
                let g = |x: usize, y: usize| grid[(y % n) * n + x % n];
                out[y * TILE + x] += share * mix(mix(g(gx, gy), g(gx + 1, gy), fx), mix(g(gx, gy + 1), g(gx + 1, gy + 1), fx), fy);
            }
        }
        share *= 0.5;
    }
    out
}

impl Fx {
    /// `body` is the island's rounded box (x, y, w, h) in its own 500 x 260: it goes on past the
    /// screen's edge that it hangs from, where no edge is lit.
    pub fn new(kind: Kind, k: f32, body: [f32; 4]) -> Fx {
        let (w, h) = ((W * k).ceil() as usize, (H * k).ceil() as usize);
        // what is near the edge
        let (mut rim, far) = (vec![], if kind == Kind::Electric { 15.0 } else { 6.0 });
        let (mx, my) = (body[0] + body[2] / 2.0, body[1] + body[3] / 2.0);
        for y in 0..h {
            for x in 0..w {
                let (cx, cy) = ((x as f32 + 0.5) / k, (y as f32 + 0.5) / k);
                let (qx, qy) = ((cx - mx).abs() - body[2] / 2.0 + ROUND, (cy - my).abs() - body[3] / 2.0 + ROUND);
                let d = ROUND - (qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0));
                if d > -1.0 && d < far {
                    // down the left side, along the bottom, up the right side
                    rim.push(((y * w + x) as u32, d, if cx < W / 2.0 { cy + cx } else { 2.0 * H + cx - cy }));
                }
            }
        }
        Fx { kind, k, w, h, px: vec![255; w * h * 4], noise: clouds(), cells: vec![], rim, calm: vec![], dist: vec![], swirl: vec![], crowd: vec![], drawn: None }
    }
    pub fn is(&self, kind: Kind, k: f32) -> bool {
        self.kind == kind && self.k == k
    }

    /// Draws the moment; false when it is drawn already.
    pub fn draw(&mut self, n: Now) -> bool {
        if self.drawn == Some(n) {
            return false;
        }
        if self.drawn.is_none_or(|d| d.media != n.media) {
            self.quiet(n.media);
        }
        self.drawn = Some(n);
        match self.kind {
            Kind::Electric => self.electric(n),
            Kind::Chrome => self.chrome(n),
            Kind::Hole => self.hole(n),
            Kind::City => self.city(n),
            Kind::Flares => self.flares(n),
            Kind::Balls => self.balls(n),
        }
        if n.open {
            self.edge(n);
        }
        if !n.media {
            self.calm.clear();
            self.calm.resize(self.w * self.h, 105);
            self.calmed();
            self.calm.clear();
        }
        true
    }

    // ---- what the effects share ----

    /// Darker where the words are.
    fn quiet(&mut self, media: bool) {
        self.calm.clear();
        if !media {
            return;
        }
        let most = match self.kind {
            Kind::City => 0.80,
            Kind::Chrome => 0.80,
            Kind::Hole => 0.74,
            Kind::Electric => 0.78,
            Kind::Flares => 0.70,
            Kind::Balls => 0.62,
        };
        self.calm.reserve(self.w * self.h);
        for y in 0..self.h {
            let dy = (y as f32 / self.k - 116.0) / 62.0;
            for x in 0..self.w {
                let dx = (x as f32 / self.k - 290.0) / 230.0;
                let d = dx * dx + dy * dy;
                self.calm.push(if d >= 1.33 { 255 } else { (255.0 * (1.0 - most * smooth(1.15, 0.1, d.sqrt()))) as u8 });
            }
        }
    }
    fn calmed(&mut self) {
        for (p, c) in self.px.chunks_exact_mut(4).zip(&self.calm) {
            if *c < 255 {
                let c = *c as u16;
                p[0] = (p[0] as u16 * c / 255) as u8;
                p[1] = (p[1] as u16 * c / 255) as u8;
                p[2] = (p[2] as u16 * c / 255) as u8;
            }
        }
    }

    fn cloud(&self, x: f32, y: f32) -> f32 {
        cloud(&self.noise, x, y)
    }

    /// Fills the cells: `step` device pixels wide each, `f` gives their light at a CSS point.
    fn light(&mut self, step: usize, f: impl Fn(&[f32], f32, f32) -> C) {
        let (gw, gh) = (self.w / step + 2, self.h / step + 2);
        let mut cells = std::mem::take(&mut self.cells);
        cells.clear();
        let s = step as f32 / self.k;
        for y in 0..gh {
            for x in 0..gw {
                cells.push(f(&self.noise, x as f32 * s, y as f32 * s).map(film));
            }
        }
        self.cells = cells;
        self.stretch(step);
    }

    /// The cells over the pixels.
    fn stretch(&mut self, step: usize) {
        let gw = self.w / step + 2;
        let mut row = vec![[0f32; 4]; gw];
        // half a level of unevenness hides the steps of dark slopes
        const D: [[f32; 4]; 4] = [[0.03, 0.53, 0.16, 0.66], [0.78, 0.28, 0.91, 0.41], [0.22, 0.72, 0.09, 0.59], [0.97, 0.47, 0.84, 0.34]];
        for (y, line) in self.px.chunks_exact_mut(self.w * 4).enumerate() {
            let (cy, fy) = (y / step, (y % step) as f32 / step as f32);
            let (a, b) = (&self.cells[cy * gw..][..gw], &self.cells[(cy + 1) * gw..][..gw]);
            for ((r, a), b) in row.iter_mut().zip(a).zip(b) {
                *r = [mix(a[2], b[2], fy), mix(a[1], b[1], fy), mix(a[0], b[0], fy), 255.0];
            }
            let d = &D[y % 4];
            for (c, px) in line.chunks_mut(step * 4).enumerate() {
                let (a, b) = (row[c], row[c + 1]);
                let by = 1.0 / step as f32;
                let g: [f32; 4] = std::array::from_fn(|i| (b[i] - a[i]) * by);
                for (i, p) in px.chunks_exact_mut(4).enumerate() {
                    let v: [f32; 4] = std::array::from_fn(|j| a[j] + g[j] * i as f32 + d[i % 4]);
                    p.copy_from_slice(&v.map(|v| v as u8));
                }
            }
        }
    }

    fn put(&mut self, x: i32, y: i32, c: C) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            shine(&mut self.px[(y as usize * self.w + x as usize) * 4..][..4], c);
        }
    }
    /// A round light, brightest in its middle.
    fn spark(&mut self, x: f32, y: f32, r: f32, c: C) {
        let (px, py, r) = (x * self.k - 0.5, y * self.k - 0.5, (r * self.k).max(0.7));
        for iy in (py - r).ceil() as i32..=(py + r).floor() as i32 {
            for ix in (px - r).ceil() as i32..=(px + r).floor() as i32 {
                let d = ((ix as f32 - px).powi(2) + (iy as f32 - py).powi(2)) / (r * r);
                if d < 1.0 {
                    let v = (1.0 - d) * (1.0 - d);
                    self.put(ix, iy, c.map(|c| c * v));
                }
            }
        }
    }
    /// A box in CSS px, mixed in (`a` 1: covers) with soft ends on part pixels.
    fn block(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: C, a: f32) {
        let (x0, x1, y0, y1) = (x0 * self.k, x1 * self.k, y0 * self.k, y1 * self.k);
        let c = c.map(film);
        for y in y0.floor().max(0.0) as usize..(y1.ceil().max(0.0) as usize).min(self.h) {
            let ay = (y1.min(y as f32 + 1.0) - y0.max(y as f32)).clamp(0.0, 1.0);
            for x in x0.floor().max(0.0) as usize..(x1.ceil().max(0.0) as usize).min(self.w) {
                let ax = (x1.min(x as f32 + 1.0) - x0.max(x as f32)).clamp(0.0, 1.0);
                lay(&mut self.px[(y * self.w + x) * 4..][..4], c, a * ax * ay);
            }
        }
    }

    /// The light along the island's edge.
    fn edge(&mut self, n: Now) {
        let rim = std::mem::take(&mut self.rim);
        let (t, hit, all) = (n.t, n.hit, W + 2.0 * H);
        let mid = H + W / 2.0;
        // it lights up as the island lands
        let up = smooth(0.15, 0.7, n.age);
        for &(at, d, u) in &rim {
            let p = &mut self.px[at as usize * 4..][..4];
            let k = fade((d - 1.2).abs() * 1.1);
            let c = match self.kind {
                // charge that creeps along it
                Kind::Electric => {
                    let off = (d - 2.5 - 6.0 * cloud(&self.noise, u * 0.05, t * 3.0) * (0.35 + hit)).abs();
                    let v = (0.9 + hit) * (0.2 + 0.8 * smooth(0.36, 0.66, cloud(&self.noise, u * 0.012 - t * 0.9, 3.0)));
                    let k = v * (0.85 / (off + 0.55) - 0.09).max(0.0);
                    [0.35 * k, 0.62 * k, 1.35 * k]
                }
                Kind::Chrome => oil(t * 0.4 + u * 0.004).map(|c| c * k),
                Kind::Hole => {
                    let v = k * (0.25 + 0.6 * hit) * (0.35 + 0.65 * smooth(-0.2, 1.0, (u / all * TAU - t * 1.3).cos()));
                    [1.4 * v, 0.56 * v, 0.18 * v]
                }
                Kind::City => mix3([1.4, 0.1, 0.8], [0.1, 0.9, 1.4], 0.5 + 0.5 * (u * 0.012 - t * 2.0).sin()).map(|c| c * k * (0.55 + 0.6 * hit)),
                Kind::Flares => mix3(RED, BLUE, smooth(mid - 60.0, mid + 60.0, u)).map(|c| c * k * (0.5 + 0.7 * hit)),
                Kind::Balls => [0.0, 0.33, 0.67].map(|o: f32| (0.5 + 0.5 * (TAU * (u * 0.0018 - t * 0.25 + o)).cos()) * k * (0.65 + 0.5 * hit)),
            };
            shine(p, c.map(|c| c * up));
        }
        self.rim = rim;
    }

    // ---- 1: lightning out of the play button ----
    fn electric(&mut self, n: Now) {
        let (t, hit) = (n.t, n.hit);
        let (px, py) = HEART;
        let near = 0.35 + hit;
        self.light(4, |nz, x, y| {
            let (qx, qy) = (x * 0.012, y * 0.012);
            let warp = cloud(nz, qx * 1.7 - t * 0.1, qy * 1.7 - t * 0.1);
            let a = cloud(nz, qx + t * 0.12 + warp, qy - t * 0.08 + warp);
            let b = cloud(nz, qx * 1.6 - t * 0.25, qy * 1.6 + t * 0.1);
            let b = b * b * b * b * 3.0 * (0.6 + 2.2 * hit);
            let r = fade((x - px).hypot(y - py) * 0.045) * near;
            let a = a * a * 1.8;
            [0.012 + 0.10 * a + 0.05 * b + 0.2 * r, 0.010 + 0.02 * a + 0.12 * b + 0.4 * r, 0.035 + 0.24 * a + 0.42 * b + r]
        });
        self.calmed();
        let ice = [0.38, 0.75, 1.5];
        let pink = [0.95, 0.3, 1.5];
        let on = 0.35 + 0.95 * hit;
        let tick = (t * 15.0).floor();
        let slow = (t * 2.0).floor();
        self.bolt((px, py), (W - 4.0, H - 25.0), 1.0, tick, 1.9 * on, ice);
        self.bolt((px, py), (215.0 + 70.0 * (slow * 2.4).sin(), H - 2.0), 2.0, tick, 1.4 * on, ice);
        self.bolt((px, py), (W - 2.0, 70.0 + 40.0 * h1(slow)), 3.0, tick, 0.6 * hit, ice);
        self.bolt((px, py), (380.0 + 60.0 * h1((t * 4.0).floor()), H - 1.0), 5.0, tick, 0.6 * n.loud, ice);
        let fork = (392.0 + 26.0 * h1(tick), H - 46.0);
        self.bolt(fork, (470.0 + 20.0 * h1(tick + 2.0), H - 2.0), 7.0, tick, 0.6 * on, pink);
        self.bolt(fork, (W, 168.0 + 30.0 * h1(tick + 5.0)), 8.0, tick, 0.5 * on, pink);
        self.bolt((262.0, H - 34.0), (160.0, H - 1.0), 9.0, tick, 0.6 * on, pink);
        self.ring(n.age * 520.0, 7.0, (-n.age * 5.0).exp() * 1.4, ice);
    }
    fn bolt(&mut self, a: (f32, f32), b: (f32, f32), id: f32, tick: f32, power: f32, c: C) {
        if power < 0.04 {
            return;
        }
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = dx.hypot(dy);
        let (dx, dy) = (dx / len, dy / len);
        let (st, k) = (tick + id * 17.0, self.k);
        // its way, a corner every 4 CSS px, in device pixels
        let n = (len / 4.0).ceil();
        let way: Vec<(f32, f32)> = (0..=n as usize)
            .map(|i| {
                let s = len * i as f32 / n;
                let e = (PI * i as f32 / n).sin().max(0.0).sqrt();
                let j = ((self.cloud(s * 0.05, st * 7.3) - 0.47) * 68.0 + (self.cloud(s * 0.17, st * 3.1) - 0.47) * 24.0 + (self.cloud(s * 0.5, st * 5.7) - 0.47) * 10.0) * e;
                ((a.0 + dx * s - dy * j) * k, (a.1 + dy * s + dx * j) * k)
            })
            .collect();
        // how far each pixel near it is from it
        const FAR: f32 = 9.0;
        let far = FAR * k;
        let span = |of: fn(&(f32, f32)) -> f32, most: usize| {
            let (lo, hi) = way.iter().map(of).fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)));
            ((lo - far).max(0.0) as usize).min(most)..((hi + far).max(0.0) as usize + 1).min(most)
        };
        let (xs, ys) = (span(|p| p.0, self.w), span(|p| p.1, self.h));
        let wide = xs.len();
        self.dist.clear();
        self.dist.resize(wide * ys.len(), f32::MAX);
        for e in way.windows(2) {
            let ((x0, y0), (x1, y1)) = (e[0], e[1]);
            let (ex, ey) = (x1 - x0, y1 - y0);
            let by = 1.0 / (ex * ex + ey * ey).max(1e-4);
            let part = |a: f32, b: f32, all: &std::ops::Range<usize>| ((a.min(b) - far).max(0.0) as usize).clamp(all.start, all.end)..((a.max(b) + far).max(0.0) as usize + 1).clamp(all.start, all.end);
            let (px, py) = (part(x0, x1, &xs), part(y0, y1, &ys));
            for y in py {
                let qy = y as f32 - y0;
                let row = &mut self.dist[(y - ys.start) * wide..][px.start - xs.start..px.end - xs.start];
                for (d, x) in row.iter_mut().zip(px.start..) {
                    let qx = x as f32 - x0;
                    let t = ((qx * ex + qy * ey) * by).clamp(0.0, 1.0);
                    let (ox, oy) = (qx - ex * t, qy - ey * t);
                    *d = d.min(ox * ox + oy * oy);
                }
            }
        }
        let power = power * (0.55 + 0.45 * h1(st));
        for (y, row) in ys.zip(self.dist.chunks_exact(wide.max(1))) {
            for (d, p) in row.iter().zip(self.px[(y * self.w + xs.start) * 4..].chunks_exact_mut(4)) {
                if *d < far * far {
                    let g = power * (1.0 / (d.sqrt() / k + 0.4) - 1.0 / (FAR + 0.4));
                    let white = g * g * 0.28;
                    shine(p, [c[0] * g + white, c[1] * g + white, c[2] * g + white]);
                }
            }
        }
    }
    /// The wave that runs from the button as the island opens.
    fn ring(&mut self, r: f32, wide: f32, power: f32, c: C) {
        if power < 0.02 || r > 480.0 {
            return;
        }
        let (px, py) = HEART;
        for y in 0..self.h {
            let dy = y as f32 / self.k - py;
            for x in 0..self.w {
                let d = (x as f32 / self.k - px).hypot(dy) - r;
                if d.abs() < wide * 2.0 {
                    let v = 1.0 - (d / (wide * 2.0)).powi(2);
                    shine(&mut self.px[(y * self.w + x) * 4..][..4], c.map(|c| c * v * v * power));
                }
            }
        }
    }

    // ---- 2: melted metal with a film of oil ----
    fn chrome(&mut self, n: Now) {
        let t = n.t;
        let (px, py) = HEART;
        // its height, in wide cells: it has no sharp edge
        const S: usize = 4;
        let s = S as f32 / self.k;
        let (gw, gh) = (self.w / S + 5, self.h / S + 5);
        // the rings of the beats, and the one of the opening
        let beat = [fract(t * 2.0) * 0.5, fract(t * 2.0) * 0.5 + 0.5];
        let strong = 0.10 + 0.22 * n.loud;
        let wave = |r: f32, age: f32, speed: f32, much: f32, die: f32| {
            let d = r - age * speed;
            if d.abs() > 80.0 { 0.0 } else { much * fade(age * die) * (d * 0.13).sin() * fade(d * d / 1156.0) }
        };
        let high: Vec<f32> = (0..gw * gh)
            .map(|i| {
                let (x, y) = ((i % gw) as f32 * s - 2.0 * s, (i / gw) as f32 * s - 2.0 * s);
                let a = t * 0.22;
                let (mut qx, mut qy) = (x * 0.0066, y * 0.0066);
                (qx, qy) = (qx + 0.55 * (qy * 2.1 + a * 2.0).sin(), qy + 0.55 * (qx * 1.7 - a * 1.6).cos());
                (qx, qy) = (qx + 0.32 * (qy * 3.9 - a * 2.3).sin(), qy + 0.32 * (qx * 3.3 + a * 2.0).cos());
                let r = (x - px).hypot(y - py);
                0.5 + 0.5 * (qx * 2.3 + qy * 1.6 + a).sin() + 0.4 * lump(qx * 1.6 + a, qy * 1.6 + a) + wave(r, beat[0], 210.0, strong, 3.2) + wave(r, beat[1], 210.0, strong, 3.2) + wave(r, n.age, 430.0, 0.5, 1.4)
            })
            .collect();
        // smooth between the cells, so that no facet shows: each value from the three around it
        const F: usize = 3;
        let (cw, ch) = (self.w / F + 2, self.h / F + 2);
        let mut cells = std::mem::take(&mut self.cells);
        cells.clear();
        let spline = |v: f32| ([(0.5 - v) * (0.5 - v) * 0.5, 0.75 - v * v, (0.5 + v) * (0.5 + v) * 0.5], [v - 0.5, -2.0 * v, v + 0.5]);
        let sheen = [-0.31f32, -0.487, 0.80];
        for y in 0..ch {
            let gy = (y * F) as f32 / S as f32 + 2.0;
            let iy = gy.round();
            let (wy, sy) = spline(gy - iy);
            let iy = iy as usize;
            let cy = (y * F) as f32 / self.k;
            for x in 0..cw {
                let gx = (x * F) as f32 / S as f32 + 2.0;
                let ix = gx.round();
                let (wx, sx) = spline(gx - ix);
                let ix = ix as usize;
                let (mut h, mut dx, mut dy) = (0.0, 0.0, 0.0);
                for j in 0..3 {
                    let v = &high[((iy + j - 1).min(gh - 1)) * gw + ix - 1..][..3];
                    let (a, b) = (v[0] * wx[0] + v[1] * wx[1] + v[2] * wx[2], v[0] * sx[0] + v[1] * sx[1] + v[2] * sx[2]);
                    h += a * wy[j];
                    dx += b * wy[j];
                    dy += a * sy[j];
                }
                let (nx, ny) = (-dx / s * 50.0, -dy / s * 50.0);
                let nz = 1.0 / (nx * nx + ny * ny + 1.0).sqrt();
                let (nx, ny) = (nx * nz, ny * nz);
                // what it mirrors: a bright horizon, a lamp above, a window at the side
                let (rx, ry) = (nz * nx + 0.5, nz * ny + 0.5);
                let env = (smooth(0.30, 0.46, ry) * smooth(0.62, 0.52, ry) + smooth(0.74, 0.9, ry) * 0.9 + 0.55 * smooth(0.62, 0.70, rx) * smooth(0.86, 0.74, rx) + 0.08) * 0.72;
                let side = 1.0 - nz;
                let cx = (x * F) as f32 / self.k;
                let f = oil(h * 1.05 + side * 1.7 + cx * 0.0011 + t * 0.05);
                let sp = (nx * sheen[0] + ny * sheen[1] + nz * sheen[2]).max(0.0);
                let sp = sp * sp;
                let sp = sp * sp;
                let sp = sp * sp;
                let sp = (sp * sp * sp * sp) * (sp * sp * sp * sp) * 1.1;
                let lit = 0.74 + 0.4 * n.hit * fade((cx - px).hypot(cy - py) * 0.012);
                const INK: [(f32, f32, f32); 3] = [(0.015, 1.0, 0.043), (0.012, 1.0, 0.017), (0.05, 1.08, 0.077)];
                cells.push(std::array::from_fn(|i| {
                    let (dark, lamp, more) = INK[i];
                    film(((dark + (lamp - dark) * env) * (0.28 + 1.08 * f[i]) + f[i] * (side * 0.55 + 0.05) + more + sp) * lit)
                }));
            }
        }
        self.cells = cells;
        self.stretch(F);
        self.calmed();
        // glitter
        for i in 0..26 {
            let f = i as f32;
            let life = fract(t * (0.5 + 0.5 * h1(f)) + h1(f + 9.0));
            let turn = (t * (0.5 + 0.5 * h1(f)) + h1(f + 9.0)).floor();
            let at = (W * h1(f * 3.1 + turn * 7.7), H * h1(f * 5.3 + turn * 3.3));
            self.spark(at.0, at.1, 2.2, [(life * PI).sin() * (0.35 + 0.8 * n.loud); 3]);
        }
    }

    // ---- 3: a black hole, and the play button is its middle ----
    fn hole(&mut self, n: Now) {
        let (t, hit) = (n.t, n.hit);
        let (px, py) = HEART;
        const S: usize = 2;
        let s = S as f32 / self.k;
        let (gw, gh) = (self.w / S + 2, self.h / S + 2);
        const R: f32 = 27.0;
        let (sin, cos) = 0.17f32.sin_cos();
        let turned = |x: f32, y: f32| {
            let (x, y) = (x - px, y - py);
            (x * cos - y * sin, x * sin + y * cos)
        };
        if self.swirl.is_empty() {
            for i in 0..gw * gh {
                let (qx, qy) = turned((i % gw) as f32 * s, (i / gw) as f32 * s);
                let away = qx.hypot(qy);
                // the disc lies nearly flat: its far side is behind the hole
                let (dx, dy) = (qx, qy / 0.24);
                let r = dx.hypot(dy);
                let seen = if qy < 0.0 { smooth(R - 2.0, R + 3.0, away) } else { smooth(R - 6.0, R + 2.0, away) };
                let m = smooth(38.0, 50.0, r) * (-(r - 54.0).max(0.0) * 0.0125).exp() * seen;
                if m < 0.004 {
                    continue;
                }
                let a = dy.atan2(dx);
                let hot = mix3([1.7, 0.32, 0.05], [1.7, 1.25, 0.75], smooth(130.0, 46.0, r));
                let hot = mix3(hot, [0.75, 0.16, 0.75], smooth(110.0, 240.0, r));
                let k = m * (1.0 + 0.75 * (a - 2.7).cos());
                self.swirl.push(Swirl { at: i as u32, r, a: a * 16.0 / TAU, speed: 2.6 * (48.0 / r.max(20.0)).powf(1.3) * 16.0 / TAU, c: hot.map(|c| c * k) });
            }
        }
        let beat = 0.8 + 0.95 * hit;
        let mut cells = std::mem::take(&mut self.cells);
        cells.clear();
        for i in 0..gw * gh {
            let (x, y) = ((i % gw) as f32 * s, (i / gw) as f32 * s);
            let v = self.cloud(x * 0.011 + t * 0.03, y * 0.011);
            let v = v * v * 1.8;
            let (qx, qy) = turned(x, y);
            let r = qx.hypot(qy);
            let mut c = [0.008 + 0.05 * v, 0.008 + 0.02 * v, 0.02 + 0.10 * v];
            if r < 110.0 {
                // the light bent over its top, and the ring of light at its edge
                let d = (r - R - 9.0) / 5.5;
                let halo = fade(d * d) * (0.55 + 0.45 * self.cloud(qx.abs() * 0.08 + t * 1.5, r * 0.12)) * if qy < 0.0 { 1.25 } else { 0.55 } * beat;
                add3(&mut c, [1.7, 0.85, 0.32], halo);
                let dark = smooth(R - 2.5, R + 0.5, r);
                c = c.map(|c| c * dark);
                let d = (r - R - 1.0) / 1.5;
                add3(&mut c, [1.9, 1.5, 1.1], fade(d * d) * beat);
            }
            add3(&mut c, [0.9, 0.35, 0.12], fade(r * 0.022) * 0.28 * beat);
            cells.push(c);
        }
        // the disc turns faster inside than outside. Two turns, each fading as it is wound up, so
        // that it never winds into thin lines
        const WIND: f32 = 5.0;
        let p = [fract(t / WIND), fract(t / WIND + 0.5)];
        let share = [1.0 - (2.0 * p[0] - 1.0).abs(), 1.0 - (2.0 * p[1] - 1.0).abs()];
        let from = [(t / WIND).floor() * 5.3, (t / WIND + 0.5).floor() * 5.3 + 2.7];
        for w in &self.swirl {
            let mut v = 0.0;
            for i in 0..2 {
                let a = w.a + w.speed * (p[i] - 0.5) * WIND * 0.55 - t * 1.9;
                v += share[i] * (self.cloud(w.r * 0.10 - t * 0.35 + from[i], a) * 0.45 + 0.75 * self.cloud(w.r * 0.28 + from[i], a * 0.5));
            }
            let v = v * 1.42;
            add3(&mut cells[w.at as usize], w.c, v * v * v.sqrt() * beat);
        }
        for c in &mut cells {
            *c = c.map(|c| film(c * 1.1));
        }
        self.cells = cells;
        self.stretch(S);
        // stars drawn in, and bent round the hole
        for i in 0..150 {
            let f = i as f32;
            let z = fract(h1(f) - t * (0.05 + 0.05 * h1(f + 0.5)) - n.age.min(1.0) * 0.18);
            let a = h1(f + 31.0) * TAU + 0.7 * (1.0 - z);
            let far = 30.0 + 330.0 * z;
            let (x, y) = (px + a.cos() * far * 1.15, py + a.sin() * far);
            let c = if h1(f + 7.0) < 0.5 { [0.55, 0.7, 1.2] } else { [1.2, 0.95, 0.7] };
            let k = (z * PI).sin() * (0.4 + 0.9 * h1(f + 11.0));
            self.spark(x, y, 1.1 + 0.9 * h1(f + 13.0), c.map(|c| c * k));
        }
        self.calmed();
        self.ring(n.age * 380.0, 10.0, (-n.age * 2.4).exp() * 0.9, [1.3, 0.75, 0.45]);
    }

    // ---- 4: a city at night, the song in its windows ----
    fn city(&mut self, n: Now) {
        let (t, hit) = (n.t, n.hit);
        let base = H - 44.0;
        let sun = (408.0, base - 92.0);
        self.light(4, |_, x, y| {
            let v = (y / base).clamp(0.0, 1.0);
            let v = v * v * v.sqrt();
            let mut c = mix3([0.02, 0.012, 0.07], [0.34, 0.04, 0.30], v);
            add3(&mut c, [0.9, 0.08, 0.55], fade((x - sun.0).hypot(y - sun.1) * 0.02) * 0.32 * (1.0 + hit));
            c.map(|c| c * (1.0 + 0.8 * (-n.age * 4.0).exp()))
        });
        // the sun, cut by dark lines near its foot
        let k = self.k;
        let r = 47.5;
        for y in ((sun.1 - r) * k).max(0.0) as usize..(((sun.1 + r) * k) as usize).min(self.h) {
            let dy = (y as f32 + 0.5) / k - sun.1;
            let cut = smooth(-0.1, 0.12, (dy * 0.75 + t * 2.0).sin() + 1.35 - dy * 0.045);
            let c = mix3([1.0, 0.46, 0.20], [1.0, 0.05, 0.42], (dy / 45.0 * 0.5 + 0.62).clamp(0.0, 1.0)).map(film);
            let half = (r * r - dy * dy).max(0.0).sqrt();
            let (a, b) = ((sun.0 - half) * k, (sun.0 + half) * k);
            for x in a.max(0.0) as usize..(b.ceil().max(0.0) as usize).min(self.w) {
                let e = (x as f32 + 1.0 - a).min(b - x as f32).clamp(0.0, 1.0);
                lay(&mut self.px[(y * self.w + x) * 4..][..4], c, cut * e);
            }
        }
        // cars in the sky
        for i in 0..4 {
            let f = i as f32;
            let dir = if i % 2 == 0 { -1.0 } else { 1.0 };
            let x = (t * (120.0 + 50.0 * f) * dir + f * 170.0).rem_euclid(680.0) - 90.0;
            let y = 58.0 + f * 12.0;
            let c = if i % 2 == 0 { [1.5, 0.22, 0.45] } else { [0.3, 1.0, 1.6] };
            for d in 0..70 {
                let v = 0.85 * fade(d as f32 * 2.0 * 0.022);
                self.spark(x - dir * d as f32 * 2.0, y, 1.5, c.map(|c| c * v * 0.55));
            }
        }
        // the towers: far ones, then near ones
        let loud = |i: f32| {
            let i = i.rem_euclid(20.0);
            (0.16 + 0.55 * hit * (-i * 0.12).exp() + 0.62 * n.loud * (-(i - 8.0) * (i - 8.0) * 0.02).exp() + 0.16 * (t * 3.0 + i * 1.7).sin() + 0.1 * (t * 5.3 - i * 0.9).sin()).clamp(0.06, 1.0)
        };
        for far in [true, false] {
            let l = if far { 0.0 } else { 1.0 };
            let bw = mix(27.0, 38.0, l);
            let drift = t * if far { 1.4 } else { 2.8 };
            let first = ((l * 9.0 + drift) / bw).floor() as i32;
            for i in first..=first + (W / bw) as i32 + 1 {
                let f = i as f32;
                let x = f * bw - l * 9.0 - drift;
                let rn = h1(f + l * 31.0);
                let low = 1.0 - 0.5 * smooth(85.0, 40.0, (x + bw / 2.0 - 408.0).abs());
                let high = mix(150.0, 84.0, l) * (0.45 + 0.75 * rn) * low;
                let neon = |v: f32| {
                    // one in five is violet
                    mix3([0.03, 0.50, 1.15], if h1(f * 2.3 + l * 7.0 + 5.0) > 0.8 { [0.55, 0.12, 1.3] } else { [1.35, 0.03, 0.62] }, v)
                };
                let dim = if far { 0.6 } else { 1.0 };
                let (a, b) = (x + bw * 0.05, x + bw * 0.95);
                self.block(a, base - high, b, base, if far { [0.011, 0.007, 0.03] } else { [0.028, 0.016, 0.075] }, 1.0);
                self.block(a, base - high, a + 0.8, base, neon(0.5).map(|c| c * 0.16), 1.0);
                self.block(a, base - high - 0.6, b, base - high + 1.2, neon(1.0).map(|c| c * (0.55 + 0.8 * hit) * dim), 1.0);
                let across = if far { 4 } else { 5 };
                let (ww, wh) = (bw / across as f32, 8.4);
                let full = loud(f * if far { 3.0 } else { 5.0 }) * high * 1.1;
                for row in 0..(high / wh) as i32 {
                    let y = row as f32 * wh;
                    let on = ((full - y) / wh).clamp(0.0, 1.0);
                    let lit = neon((y / (high * 0.9)).min(1.0)).map(|c| c * (0.8 + 0.6 * hit) * dim);
                    for col in 0..across {
                        let home = h1(col as f32 * 3.7 + row as f32 * 9.1 + f * 7.0) > 0.62;
                        if on <= 0.0 && !home {
                            continue;
                        }
                        let c = mix3(if home { [0.10 * dim, 0.07 * dim, 0.2 * dim] } else { [0.03, 0.02, 0.07] }, lit, on);
                        let wx = x + col as f32 * ww;
                        if wx + ww * 0.22 < a || wx + ww * 0.8 > b {
                            continue;
                        }
                        self.block(wx + ww * 0.22, base - y - wh * 0.78, wx + ww * 0.8, base - y - wh * 0.28, c, 1.0);
                    }
                }
            }
        }
        // the wet road gives it all back, broken by its ripples
        let from = (base * k) as usize;
        for y in from..self.h {
            let d = (y - from) as f32 / k;
            let up = from.saturating_sub(1 + (d * 1.9 * k) as usize);
            let (above, below) = self.px.split_at_mut(from * self.w * 4);
            let line = &mut below[(y - from) * self.w * 4..][..self.w * 4];
            let dark = fade(d * 0.018);
            for x in 0..self.w {
                let cx = x as f32 / k;
                let bend = (cloud(&self.noise, cx * 0.05, d * 0.55 - t * 3.0) - 0.47) * d * 1.1 + (d * 1.1 - t * 7.0).sin() * 0.8;
                let sx = (x as f32 + bend * k).clamp(0.0, self.w as f32 - 1.0) as usize;
                let v = dark * (0.42 + 0.75 * cloud(&self.noise, cx * 0.03, d * 0.3 - t * 2.0));
                let a = &above[(up * self.w + sx) * 4..][..4];
                let p = &mut line[x * 4..][..4];
                for i in 0..3 {
                    p[i] = (a[i] as f32 * v + [26.0, 4.0, 22.0][i]) as u8;
                }
            }
        }
        // the lane, rushing by
        for i in 0..7 {
            let z = fract(i as f32 / 7.0 + t * 0.35);
            let (d, e) = (z * z * 46.0, (z + 0.055).powi(2) * 46.0);
            self.block(324.0 - 0.6 - d * 0.10, base + d, 324.0 + 0.6 + d * 0.10, (base + e).min(H), [0.14, 0.75, 1.0], 0.75 * z.sqrt());
        }
        self.block(0.0, base - 0.8, W, base + 0.8, [1.0, 0.2, 0.8].map(|c| c * (0.5 + hit)), 0.85);
        self.calmed();
        for i in 0..46 {
            let f = i as f32;
            let v = fract(t * (1.5 + 0.8 * h1(f)) + h1(f + 3.0));
            let x = W * h1(f * 7.7 + (t * (1.5 + 0.8 * h1(f)) + h1(f + 3.0)).floor());
            let y = v * (H + 20.0) - 10.0;
            for d in 0..8 {
                self.put(((x - d as f32 * 0.12) * k) as i32, (y * k) as i32 - d, [0.10, 0.12, 0.20]);
            }
        }
    }

    // ---- 5: flares, smoke and a crowd ----
    fn flares(&mut self, n: Now) {
        let (t, hit) = (n.t, n.hit);
        const AT: [f32; 4] = [-205.0, -60.0, 92.0, 212.0];
        let flare = |i: usize| (AT[i], -34.0 - 6.0 * (t * 2.0 + i as f32 * 2.0).sin() - 7.0 * hit);
        let shake: [f32; 4] = std::array::from_fn(|i| 0.75 + 0.5 * self.cloud(t * 22.0, i as f32 * 3.3));
        self.light(4, |nz, x, y| {
            let (qx, qy) = (x - 250.0, y - H);
            let up = -qy;
            let mut c = [0.0; 3];
            let mut cover = 0.0;
            let lift = 0.18 * hit * fade(up * 0.01);
            let lit = fade(up * 0.0062) * (1.05 + 1.1 * hit) + 0.16;
            for l in 0..2 {
                let f = l as f32;
                let (zx, zy) = (qx * 0.0115 + f * 7.0 + 0.12 * t * (f * 2.0 - 1.0), qy * 0.0115 + t * (0.42 + 0.15 * f));
                let w = cloud(nz, zx * 1.2, zy * 1.2 + t * 0.2);
                let d = cloud(nz, zx * 1.35 + w * 1.7 + f * 4.0, zy * 1.35 + w * 1.7);
                let below = cloud(nz, zx * 1.35 + w * 1.7 + f * 4.0 + 0.05, zy * 1.35 + w * 1.7 + 0.09);
                let much = smooth(0.38, 0.80, d + lift);
                let edge = 150.0 * (w - 0.47);
                let hue = mix3(RED, BLUE, smooth(edge - 45.0, edge + 65.0, qx));
                add3(&mut c, hue, (1.0 - cover) * much * lit * (0.55 + 1.25 * ((below - 0.33) * 2.0).clamp(0.0, 1.0)));
                cover += (1.0 - cover) * much * 0.75;
            }
            let v = up / 260.0;
            add3(&mut c, [0.02 + 0.03 * v, 0.02 + 0.01 * v, 0.06 + 0.04 * v], 1.0 - cover);
            for i in 0..4 {
                let (fx, fy) = flare(i);
                let hue = if i < 2 { RED } else { BLUE };
                let g = fade((qx - fx).hypot(qy - fy) * 0.055) * shake[i] * (0.5 + 0.8 * hit);
                add3(&mut c, [hue[0] * 2.2 + 0.5, hue[1] * 2.2 + 0.5, hue[2] * 2.2 + 0.5], g);
            }
            c.map(|c| c * (1.05 + 0.7 * (-n.age * 4.0).exp()))
        });
        for i in 0..4 {
            let (fx, fy) = flare(i);
            let hue = if i < 2 { RED } else { BLUE };
            self.spark(250.0 + fx, H + fy, 7.0, [1.6 * shake[i]; 3]);
            for j in 0..10 {
                let f = (j + i * 10) as f32;
                let life = t * (1.1 + 0.5 * h1(f)) + h1(f + 3.0);
                let (a, turn) = (fract(life), life.floor());
                let an = -PI / 2.0 + (h1(f + turn * 3.0) - 0.5) * 2.4;
                let v = 60.0 + 60.0 * h1(f + 5.0);
                let (x, y) = (fx + an.cos() * v * a, fy + an.sin() * v * a + 90.0 * a * a);
                self.spark(250.0 + x, H + y, 2.6, [hue[0] + 1.0, hue[1] + 0.7, hue[2] + 0.3].map(|c| c * (1.0 - a)));
            }
        }
        self.calmed();
        // paper falling, turning over
        let k = self.k;
        for i in 0..64 {
            let f = i as f32;
            let life = t * (0.10 + 0.07 * h1(f)) + h1(f + 1.0) + n.age.min(1.0) * 0.12;
            let (v, turn) = (fract(life), life.floor());
            let x = W * h1(f * 3.3 + turn) + 9.0 * (t * 1.2 + f).sin();
            let y = v * (H + 24.0) - 12.0;
            let over = (t * (2.0 + 4.0 * h1(f + 2.0)) + f).cos();
            let (sin, cos) = (h1(f + 4.0) * TAU + t * (1.0 + 2.0 * h1(f + 6.0))).sin_cos();
            let c = match i % 3 { 0 => [1.5, 1.05, 0.22], 1 => [RED[0] + 0.1, RED[1] + 0.1, RED[2] + 0.1], _ => [BLUE[0] + 0.15, BLUE[1] + 0.2, BLUE[2] + 0.15] }.map(|c: f32| film(c * (0.4 + 0.75 * over.abs())));
            let (hw, hh) = (2.4 * k, (0.4 + 3.6 * over.abs()) * k);
            let (cx, cy) = (x * k, y * k);
            // it passes behind the words
            let d = ((x - 290.0) / 230.0).hypot((y - 116.0) / 62.0);
            let a = if n.media { 1.0 - 0.8 * smooth(1.1, 0.5, d) } else { 1.0 };
            let reach = hw + hh;
            for iy in (cy - reach).max(0.0) as usize..((cy + reach).max(0.0) as usize + 1).min(self.h) {
                for ix in (cx - reach).max(0.0) as usize..((cx + reach).max(0.0) as usize + 1).min(self.w) {
                    let (qx, qy) = (ix as f32 + 0.5 - cx, iy as f32 + 0.5 - cy);
                    let (u, v) = ((qx * cos + qy * sin).abs(), (qy * cos - qx * sin).abs());
                    let m = (hw - u + 0.5).clamp(0.0, 1.0) * (hh - v + 0.5).clamp(0.0, 1.0);
                    if m > 0.0 {
                        lay(&mut self.px[(iy * self.w + ix) * 4..][..4], c, m * a);
                    }
                }
            }
        }
        self.people(n);
    }
    /// The crowd's shapes, drawn once: eight people, each with its arms in five places.
    fn people(&mut self, n: Now) {
        let (bw, bh) = ((46.0 * self.k).ceil() as usize, (62.0 * self.k).ceil() as usize);
        let one = 1.0 / self.k;
        if self.crowd.len() != bw * bh * 40 {
            self.crowd = (0..bw * bh * 40)
                .map(|i| {
                    let (who, sway) = (i / (bw * bh) / 5, i / (bw * bh) % 5);
                    let i = i % (bw * bh);
                    // from the middle of the head, up
                    let (x, y) = ((i % bw) as f32 * one - 23.0, 36.0 - (i / bw) as f32 * one);
                    let h = [0.2, 0.42, 0.5, 0.62, 0.7, 0.78, 0.9, 0.96][who];
                    let mut m = x.hypot(y * 0.86) - 4.6;
                    m = m.min(x.hypot((y + 17.0) * 0.92) - 10.5);
                    let sw = (sway as f32 - 2.0) * 1.25;
                    let line = |a: (f32, f32), b: (f32, f32), thick: f32, thin: f32| {
                        let (px, py, bx, by) = (x - a.0, y - a.1, b.0 - a.0, b.1 - a.1);
                        let t = ((px * bx + py * by) / (bx * bx + by * by)).clamp(0.0, 1.0);
                        (px - bx * t).hypot(py - by * t) - mix(thick, thin, t)
                    };
                    for side in [-1.0, 1.0] {
                        if h > 0.35 && (side < 0.0 || h > 0.55) {
                            let hand = (side * (11.0 + 4.0 * fract(h * 7.0)) + sw, 9.0 + 5.0 * fract(h * 5.0));
                            m = m.min(line((side * 8.5, -9.0), hand, 2.6, 1.7)).min((x - hand.0).hypot(y - hand.1) - 2.3);
                        }
                    }
                    if h > 0.92 {
                        let (fx, fy) = (x - sw, y - 25.0);
                        m = m.min((fx.abs() - 10.0).max((fy + 1.6 * (fx * 0.3 - sw * 1.6).sin()).abs() - 5.5));
                    }
                    ((0.5 - m / one).clamp(0.0, 1.0) * 255.0) as u8
                })
                .collect();
        }
        for l in 0..3 {
            let f = l as f32 * 0.5;
            let cw = mix(23.0, 33.0, f);
            for i in 0..(W / cw) as usize + 2 {
                let id = i as f32 + l as f32 * 50.0;
                let (h, g) = (h1(id), h1(id * 3.0 + 1.0));
                let up = mix(38.0, 14.0, f) + 7.0 * g + if g > 0.25 { (5.0 + 7.0 * h) * (n.t * TAU + g * 0.9).sin().abs() * (0.35 + 0.65 * n.loud) } else { 0.0 };
                let x = (i as f32 - 0.5 + 0.3 * (h - 0.5)) * cw + l as f32 * 5.0;
                let sway = ((n.t * TAU + h * 8.0).sin() * 2.0 + 2.5) as usize;
                let who = (h * 7.99) as usize;
                let right = smooth(200.0, 300.0, x);
                let c = mix3(RED, BLUE, right).map(|c| film(c * (0.10 + 0.16 * n.hit) * (1.0 - f)) + 2.0);
                let (ox, oy) = (((x - 23.0) * self.k).round() as i32, ((H - up - 36.0) * self.k).round() as i32);
                let sprite = &self.crowd[(who * 5 + sway.min(4)) * bw * bh..][..bw * bh];
                for (y, row) in sprite.chunks_exact(bw).enumerate() {
                    let y = y as i32 + oy;
                    if y < 0 || y >= self.h as i32 {
                        continue;
                    }
                    for (x, a) in row.iter().enumerate() {
                        let x = x as i32 + ox;
                        if *a > 0 && x >= 0 && x < self.w as i32 {
                            lay(&mut self.px[(y as usize * self.w + x as usize) * 4..][..4], c, *a as f32 / 255.0);
                        }
                    }
                }
            }
        }
        // what is under the last row
        self.block(0.0, H - 3.0, W, H, [0.012, 0.008, 0.028], 1.0);
    }

    // ---- 6: glossy balls that melt into each other ----
    fn balls(&mut self, n: Now) {
        const S: usize = 2;
        let (t, hit) = (n.t, n.hit);
        let step = S as f32 / self.k;
        let (gw, gh) = (self.w / S + 2, self.h / S + 2);
        let (x0, y0) = (-W / 2.0, -H / 2.0);
        // how much ball there is, its slope and its colour: each ball only where it reaches
        let mut f = vec![[0f32; 6]; gw * gh];
        const HUE: [C; 4] = [[1.5, 0.16, 0.55], [1.6, 0.62, 0.10], [0.36, 0.12, 1.6], [1.55, 0.30, 0.26]];
        for i in 0..11 {
            let k = i as f32;
            let a = t * (0.35 + 0.25 * h1(k)) + k * 2.4;
            let mut c = if i < 3 {
                (74.0 + (k - 1.0) * 62.0 + 24.0 * (t * 0.7 + k).sin(), 66.0 + 12.0 * (t * 0.8 + k * 2.0).cos())
            } else if i > 8 {
                (130.0 + 50.0 * (k - 9.0) + 40.0 * a.sin(), -34.0 + 22.0 * a.cos())
            } else {
                ((k - 5.0) * 47.0 + 34.0 * a.sin(), 78.0 + 34.0 * (a * 1.23 + k).cos() * h1(k + 6.0))
            };
            c.1 -= (24.0 * h1(k + 8.0) + 8.0) * hit * if i % 2 == 0 { 1.0 } else { 0.35 };
            let r = (15.0 + 19.0 * h1(k + 4.0) + if i < 3 { 5.0 } else { 0.0 }) * (1.0 + 0.2 * hit + 0.12 * n.loud * (k * 3.0).sin());
            let far = r * r * 4.84;
            let reach = r * 2.2;
            let span = |c: f32, o: f32, n: usize| (((c - reach - o) / step).max(0.0) as usize).min(n)..(((c + reach - o) / step).max(0.0) as usize + 1).min(n);
            for y in span(c.1, y0, gh) {
                let dy = y0 + y as f32 * step - c.1;
                for x in span(c.0, x0, gw) {
                    let dx = x0 + x as f32 * step - c.0;
                    let v = 1.0 - (dx * dx + dy * dy) / far;
                    if v > 0.0 {
                        // 1 at its own edge
                        let w = v * v * 1.589;
                        let g = -4.0 * v * 1.589 / far;
                        let h = HUE[i % 4];
                        let q = &mut f[y * gw + x];
                        let w2 = w * w;
                        q[0] += w;
                        q[1] += g * dx;
                        q[2] += g * dy;
                        q[3] += h[0] * w2;
                        q[4] += h[1] * w2;
                        q[5] += h[2] * w2;
                    }
                }
            }
        }
        let mut cells = std::mem::take(&mut self.cells);
        cells.clear();
        let light = [-0.419f32, -0.698, 0.581];
        for (i, q) in f.iter().enumerate() {
            let (x, y) = (x0 + (i % gw) as f32 * step, (i / gw) as f32 / gh as f32);
            let glow = fade((((x - 74.0) * 0.7).powi(2) + (y0 + (i / gw) as f32 * step - 60.0).powi(2)).sqrt() * 0.012) * (0.35 + 0.45 * hit);
            let mut c = [0.03 + 0.08 * y + 0.35 * glow, 0.012 + 0.018 * y + 0.08 * glow, 0.07 + 0.10 * y + 0.5 * glow];
            if q[0] > 0.02 {
                let sum = (q[3] + q[4] + q[5]) / 3.0;
                let hue = [q[3], q[4], q[5]].map(|v| v / sum.max(1e-5) * 0.62);
                let near = q[0].min(1.0);
                c = c.map(|c| c * (1.0 - 0.35 * smooth(0.45, 1.0, near)));
                add3(&mut c, hue, 0.16 * near * near * near);
                // how sharp its edge is, by the slope there: about a cell and a half
                let slope = q[1].hypot(q[2]);
                let m = ((q[0] - 1.0) / (slope * step * 1.5).max(1e-4) + 0.5).clamp(0.0, 1.0);
                if m > 0.0 {
                    // round like a drop: steep at its edge, level in its middle
                    let z = ((1.0 - 1.0 / q[0].max(1.0)) * 2.7).clamp(0.0, 1.0).sqrt();
                    let side = (1.0 - z * z).max(0.0).sqrt() / slope.max(1e-5);
                    let (nx, ny) = (-q[1] * side, -q[2] * side);
                    let nz = z + 0.05;
                    let l = 1.0 / (nx * nx + ny * ny + nz * nz).sqrt();
                    let (nx, ny, nz) = (nx * l, ny * l, nz * l);
                    let df = (nx * light[0] + ny * light[1] + nz * light[2]).max(0.0);
                    let rim = (1.0 - nz).max(0.0);
                    let (under, fr) = (0.99 * rim * rim * ny.max(0.0), rim * rim * rim * 0.85);
                    let sky = mix3([0.5, 0.7, 1.5], [1.5, 0.5, 1.0], nx * 0.5 + 0.5);
                    let (rx, ry, rz) = (2.0 * nz * nx, -2.0 * nz * ny, 2.0 * nz * nz - 1.0);
                    let window = smooth(0.30, 0.36, ry) * smooth(0.80, 0.72, ry) * smooth(0.42, 0.34, (rx + 0.28).abs()) * 0.72;
                    let sp = (rx * light[0] - ry * light[1] + rz * light[2]).max(0.0).powi(90) * 1.8;
                    let b: C = std::array::from_fn(|i| hue[i] * (0.16 + 0.95 * df) + hue[i] * hue[i] * under + sky[i] * fr + window + sp);
                    c = mix3(c, b, m);
                }
            }
            cells.push(c.map(|c| film(c * 1.05)));
        }
        self.cells = cells;
        self.stretch(S);
        self.calmed();
        self.ring(n.age * 430.0, 8.0, (-n.age * 2.4).exp() * 0.6, [0.9, 0.35, 1.0]);
    }
}

const RED: C = [1.35, 0.03, 0.17];
const BLUE: C = [0.03, 0.22, 1.25];

fn cloud(n: &[f32], x: f32, y: f32) -> f32 {
    let (x, y) = (x * 16.0, y * 16.0);
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let (ix, iy) = (ix as i32 as usize, iy as i32 as usize);
    let at = |x: usize, y: usize| n[(y & (TILE - 1)) * TILE + (x & (TILE - 1))];
    mix(mix(at(ix, iy), at(ix.wrapping_add(1), iy), fx), mix(at(ix, iy.wrapping_add(1)), at(ix.wrapping_add(1), iy.wrapping_add(1)), fx), fy)
}
/// Smooth lumps, about one a unit.
fn lump(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let ease = |v: f32| v * v * v * (v * (v * 6.0 - 15.0) + 10.0);
    let (fx, fy) = (ease(x - ix), ease(y - iy));
    let at = |x: f32, y: f32| h1(x + y * 57.0);
    mix(mix(at(ix, iy), at(ix + 1.0, iy), fx), mix(at(ix, iy + 1.0), at(ix + 1.0, iy + 1.0), fx), fy)
}
/// The colours of a film of oil, round and round.
fn oil(x: f32) -> C {
    const S: [C; 6] = [[0.16, 0.22, 0.95], [0.62, 0.20, 0.98], [1.0, 0.32, 0.62], [1.0, 0.70, 0.42], [0.42, 0.86, 1.0], [0.16, 0.22, 0.95]];
    let v = fract(x * 0.55) * 5.0;
    let i = (v as usize).min(4);
    let f = v - i as f32;
    mix3(S[i], S[i + 1], f * f * (3.0 - 2.0 * f))
}
/// Adds light to a pixel (1: full).
fn shine(p: &mut [u8], c: C) {
    for (p, c) in p.iter_mut().zip([c[2], c[1], c[0]]) {
        *p = p.saturating_add((c * 255.0) as u8);
    }
}
/// Covers a pixel (0..255 each).
fn lay(p: &mut [u8], c: C, a: f32) {
    for (p, c) in p.iter_mut().zip([c[2], c[1], c[0]]) {
        *p = (*p as f32 + (c - *p as f32) * a) as u8;
    }
}

// ---- the closed notch ----

/// The song over the whole closed notch: bands of light that swell with it, added to a black box of
/// `w` x `h` pixels (premultiplied BGRA, `row` bytes a line). `gap` is a round box they pass behind
/// (x, y, w, h in CSS px): the cover.
pub fn flow(px: &mut [u8], (w, h, row): (usize, usize, usize), k: f32, gap: [f32; 4], loud: f32, t: f32, colors: [C; 2]) {
    let (wide, mid) = (w as f32 / k, h as f32 / k / 2.0);
    let loud = loud.clamp(0.0, 1.0);
    let mixed = mix3(colors[0], colors[1], 0.5);
    // waves a notch, how fast, where they start, how tall
    const BANDS: [(f32, f32, f32, f32); 3] = [(1.6, 2.6, 0.0, 1.0), (2.5, -3.4, 2.1, 0.8), (3.7, 4.6, 4.2, 0.55)];
    let hue = [colors[0], colors[1], mixed];
    let (gx, gy) = (gap[0] + gap[2] / 2.0, gap[1] + gap[3] / 2.0);
    for x in 0..w {
        let cx = (x as f32 + 0.5) / k;
        let u = cx / wide;
        let ends = smooth(0.0, 0.10, u) * smooth(1.0, 0.90, u);
        // each band's height here, and how far it reaches from the middle line
        let at: [f32; 3] = std::array::from_fn(|i| {
            let (n, speed, from, tall) = BANDS[i];
            let swell = 0.7 + 0.3 * (u * 5.0 - t * (0.9 + i as f32 * 0.35) + from).sin();
            (u * n * TAU + t * speed + from).sin() * swell * tall * ends * (0.8 + 12.5 * loud)
        });
        for y in 0..h {
            let cy = (y as f32 + 0.5) / k - mid;
            let mut c = [0.0; 3];
            for i in 0..3 {
                let d = (cy - at[i]).abs();
                // a bright line, its glow, and a veil between it and the middle
                let line = (1.25 - d).clamp(0.0, 1.0) * 0.85 + 0.30 * fade(d * 0.55);
                let veil = if cy * at[i] > 0.0 && cy.abs() < at[i].abs() { 0.10 + 0.42 * cy.abs() / at[i].abs() } else { 0.0 };
                add3(&mut c, hue[i], line + veil);
            }
            let away = ((cx - gx).abs() - gap[2] / 2.0 + 6.0).max(0.0).hypot((cy + mid - gy).abs().max(gap[3] / 2.0 - 6.0) - gap[3] / 2.0 + 6.0) - 6.0;
            let v = ends * (0.45 + 0.55 * loud.sqrt()) * if gap[2] <= 0.0 { 1.0 } else if cx < gx { 0.0 } else { smooth(0.0, 5.0, away) };
            let p = &mut px[y * row + x * 4..][..4];
            // outside its round corners nothing shows
            let v = v * p[3] as f32 / 255.0;
            shine(p, c.map(|c| c * v));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Kind; 6] = [Kind::Electric, Kind::Chrome, Kind::Hole, Kind::City, Kind::Flares, Kind::Balls];

    const TOP: [f32; 4] = [0.0, -60.0, 500.0, 320.0];

    #[test]
    fn a_moment_is_drawn_once_and_time_moves_it() {
        for kind in ALL {
            let mut fx = Fx::new(kind, 1.25, TOP);
            let n = Now { t: 3.0, hit: 0.5, loud: 0.5, age: 5.0, media: true, open: true };
            fx.draw(n);
            assert_eq!((fx.w, fx.h, fx.px.len()), (625, 325, 625 * 325 * 4), "{kind:?}");
            assert!(fx.px.chunks_exact(4).all(|p| p[3] == 255), "{kind:?} is opaque");
            let first = fx.px.clone();
            fx.draw(n);
            assert!(fx.px == first);
            fx.draw(Now { t: 3.5, ..n });
            assert!(fx.px != first, "{kind:?} moves");
        }
    }

    #[test]
    fn any_screen_and_any_hour() {
        for kind in ALL {
            for (k, body) in [(1.0, TOP), (1.25, [0.0, 0.0, 500.0, 260.0]), (1.5, [-60.0, 0.0, 560.0, 260.0]), (2.0, [0.0, 0.0, 560.0, 260.0])] {
                let mut fx = Fx::new(kind, k, body);
                for t in [0.0, 1799.97, 86400.0] {
                    fx.draw(Now { t, hit: 1.0, loud: 1.0, age: 0.2, media: t > 0.0, open: true });
                }
            }
        }
    }

    #[test]
    fn the_words_stay_readable() {
        // white words need a ground no lighter than about a third
        for kind in ALL {
            let mut fx = Fx::new(kind, 1.25, TOP);
            for i in 0..12 {
                fx.draw(Now { t: i as f32 * 1.7, hit: (i % 3) as f32 / 2.0, loud: 0.7, age: 9.0, media: true, open: true });
                let (mut sum, mut n) = (0.0, 0.0);
                for y in (92.0 * 1.25) as usize..(128.0 * 1.25) as usize {
                    for x in (164.0 * 1.25) as usize..(300.0 * 1.25) as usize {
                        let p = &fx.px[(y * fx.w + x) * 4..];
                        sum += 0.0722 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.2126 * p[2] as f32;
                        n += 1.0;
                    }
                }
                assert!(sum / n < 85.0, "{kind:?} at {i}: {}", sum / n);
            }
        }
    }

    #[test]
    fn the_song_flows_over_the_whole_notch() {
        let (w, h) = (260, 38);
        let draw = |loud, t| {
            let mut px = [0u8, 0, 0, 255].repeat(w * h);
            flow(&mut px, (w, h, w * 4), 1.25, [10.0, 5.0, 20.0, 20.0], loud, t, [[0.5, 0.94, 0.78], [0.2, 0.4, 1.0]]);
            px
        };
        let lit = |px: &[u8], x: std::ops::Range<usize>| x.flat_map(|x| (0..h).map(move |y| (y * w + x) * 4)).filter(|i| px[*i..*i + 3].iter().any(|v| *v > 60)).count();
        let px = draw(1.0, 0.4);
        // from end to end, not over the cover, and calmer when it is quiet
        assert!((50..240).step_by(20).all(|x| lit(&px, x..x + 20) > 40));
        assert_eq!(lit(&px, 14..36), 0);
        assert!(lit(&px, 0..w) > 3 * lit(&draw(0.0, 0.4), 0..w) / 2);
        assert!(px.chunks_exact(4).all(|p| p[3] == 255));
        // nothing where the notch isn't
        let mut none = vec![0u8; w * h * 4];
        flow(&mut none, (w, h, w * 4), 1.25, [0.0; 4], 1.0, 0.4, [[1.0; 3]; 2]);
        assert!(none.iter().all(|v| *v == 0));
    }

    #[test]
    fn hears_a_beat_at_any_volume() {
        for loud in [1.0, 0.1] {
            let mut b = Beat::default();
            let mut hits = 0;
            let mut was = 0.0;
            for i in 0..300 {
                let t = i as f32 / 30.0;
                let p = loud * (0.25 + 0.75 * (-7.0 * fract(t * 2.0)).exp());
                b.hear(p, 1.0 / 30.0);
                if b.hit > 0.5 && was <= 0.5 {
                    hits += 1;
                }
                was = b.hit;
            }
            assert!((17..=22).contains(&hits), "{hits} hits in ten seconds of two a second");
        }
        let mut b = Beat::default();
        (0..90).for_each(|_| b.hear(0.0, 1.0 / 30.0));
        assert_eq!((b.hit, b.loud), (0.0, 0.0));
    }
}
