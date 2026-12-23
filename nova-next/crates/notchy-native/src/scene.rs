//! What Notchy looks like: the closed notch, the thin line, and the open island with its Media tab.
//! Every number is the page's own (style.css, style-2.css, theme "liquid"); ref/ref.mjs pictures the
//! page and `--shots` compares. Coordinates are CSS px inside the 640 x 360 window.
use windows::{core::Result, Win32::Graphics::Direct2D::ID2D1Bitmap};
use windows_numerics::{Matrix3x2, Vector2};

use crate::{blur, paint::*};

pub const WIN_W: f32 = 640.0;
pub const WIN_H: f32 = 360.0;
pub const OPEN: (f32, f32, f32) = (500.0, 260.0, 34.0); // width, height, corner radius
pub const IDLE: (f32, f32, f32) = (150.0, 30.0, 12.0);
pub const COMPACT: (f32, f32, f32) = (170.0, 30.0, 12.0);
pub const LINE: (f32, f32, f32) = (120.0, 4.0, 2.0);

const MINT: Rgba = Rgba(126.0, 240.0, 200.0, 1.0);
const WHITE: Rgba = Rgba(255.0, 255.0, 255.0, 1.0);
const SOFT: Rgba = Rgba(255.0, 255.0, 255.0, 0.72); // --text-2 of the theme
const DIM: Rgba = Rgba(235.0, 235.0, 245.0, 0.45); // --text-3
const FILL_1: Rgba = Rgba(255.0, 255.0, 255.0, 0.10);
const INK: Rgba = Rgba(29.0, 29.0, 31.0, 1.0); // the active tab
const PLAY_INK: Rgba = Rgba(16.0, 32.0, 27.0, 1.0);
pub const TINT_CLOSED: Rgba = Rgba(0.0, 0.0, 0.0, 1.0);
pub const TINT_OPEN: Rgba = Rgba(16.0, 18.0, 30.0, 0.52);
const fn white(a: f32) -> Rgba {
    Rgba(255.0, 255.0, 255.0, a)
}
const fn black(a: f32) -> Rgba {
    Rgba(0.0, 0.0, 0.0, a)
}

// the icons (index.html, views/notes.js, views/system-cc.js); circles and rects as paths
const NOTE: &[&str] = &["M9 18V5l12-2v13", "M9 18a3 3 0 1 1-6 0a3 3 0 1 1 6 0Z", "M21 16a3 3 0 1 1-6 0a3 3 0 1 1 6 0Z"];
const MOON: &[&str] = &["M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"];
const CLOCK: &[&str] = &["M20 13a8 8 0 1 1-16 0a8 8 0 1 1 16 0Z", "M12 9v4l2 2M10 2h4"];
const SPEAKER: &[&str] = &["M11 5 6 9H2v6h4l5 4z", "M15.5 8.5a5 5 0 0 1 0 7", "M19 5a10 10 0 0 1 0 14"];
const SPEAKER_LOW: &[&str] = &["M11 5 6 9H2v6h4l5 4z", "M15.5 8.5a5 5 0 0 1 0 7"];
const SPEAKER_MUTE: &[&str] = &["M11 5 6 9H2v6h4l5 4z", "m22 9-6 6M16 9l6 6"];
const PULSE: &[&str] = &["M22 12h-4l-3 9L9 3l-3 9H2"];
const PAGE: &[&str] = &["M15.5 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V8.5z", "M15 3v6h6", "M8 13h8M8 17h5"];
const CLIP: &[&str] = &["M9 2h6a1 1 0 0 1 1 1v2a1 1 0 0 1-1 1H9a1 1 0 0 1-1-1V3a1 1 0 0 1 1-1Z", "M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2"];
const GEAR: &[&str] = &["M15 12a3 3 0 1 1-6 0a3 3 0 1 1 6 0Z", "M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06A1.65 1.65 0 0 0 4.68 15a1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06A1.65 1.65 0 0 0 9 4.68a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06A1.65 1.65 0 0 0 19.4 9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z"];
const POPOUT: &[&str] = &["M21 10V6a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h4", "M14 13h6a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2h-6a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2Z"];
const PREV: &[&str] = &["M6.5 5.5h2v13h-2zM20 6.2v11.6a.8.8 0 0 1-1.2.7l-8.6-5.8a.85.85 0 0 1 0-1.4l8.6-5.8a.8.8 0 0 1 1.2.7Z"];
const NEXT: &[&str] = &["M15.5 5.5h2v13h-2zM4 6.2v11.6a.8.8 0 0 0 1.2.7l8.6-5.8a.85.85 0 0 0 0-1.4L5.2 5.5A.8.8 0 0 0 4 6.2Z"];
const PLAY: &[&str] = &["M8 5.6v12.8a1 1 0 0 0 1.5.86l10.2-6.4a1 1 0 0 0 0-1.72L9.5 4.74A1 1 0 0 0 8 5.6Z"];
const PAUSE: &[&str] = &["M7.2 5h1.6a1.2 1.2 0 0 1 1.2 1.2v11.6a1.2 1.2 0 0 1-1.2 1.2H7.2a1.2 1.2 0 0 1-1.2-1.2V6.2a1.2 1.2 0 0 1 1.2-1.2Z", "M15.2 5h1.6a1.2 1.2 0 0 1 1.2 1.2v11.6a1.2 1.2 0 0 1-1.2 1.2h-1.6a1.2 1.2 0 0 1-1.2-1.2V6.2a1.2 1.2 0 0 1 1.2-1.2Z"];
const COVER_NOTE: &[&str] = &["M12 3v10.55A4 4 0 1 0 14 17V7h4V3h-6Z"];
const S: Option<f32> = Some(1.9);

/// The cover, ready to draw: at its size in the tab, in the notch, and its blurred glow.
#[derive(Default, Clone)]
pub struct Art {
    pub big: Pixels,
    pub small: Pixels,
    glow: Pixels,
}

const GLOW_M: usize = 54; // room for blur(18px) around the 132 px cover, CSS px

impl Art {
    pub fn from_bytes(kit: &Kit, bytes: &[u8], k: f32) -> Result<Art> {
        let side = |v: f32| (v * k).round() as u32;
        Ok(Self::finish(kit.decode_square(bytes, side(132.0))?, kit.decode_square(bytes, side(20.0))?, &kit.decode_square(bytes, 132)?))
    }

    /// renderer.js placeholderArt: a gradient with a note, its hue from the song's name.
    pub fn placeholder(kit: &Kit, seed: &str, k: f32) -> Result<Art> {
        let hue = seed.chars().fold(210u32, |h, c| (h * 31 + c.encode_utf16(&mut [0; 2])[0] as u32) % 360);
        let draw = |side: f32| -> Result<Pixels> {
            let s = Surface::new(kit, side as i32, side as i32, side / 160.0)?;
            s.begin();
            s.linear(Rect::new(0.0, 0.0, 160.0, 160.0), 0.0, Rect::new(0.0, 0.0, 160.0, 160.0), 135.0, &[(0.0, hsl(hue, 0.70, 0.58)), (1.0, hsl((hue + 45) % 360, 0.65, 0.28))])?;
            s.icon(kit, COVER_NOTE, Rect::new(32.0, 32.0, 96.0, 96.0), None, white(0.88))?;
            s.end()?;
            Ok(Pixels { w: side as usize, h: side as usize, px: s.pixels().to_vec() })
        };
        Ok(Self::finish(draw((132.0 * k).round())?, draw((20.0 * k).round())?, &draw(132.0)?))
    }

    /// .m-art-glow: the cover, its corners rounded, blur(18px) saturate(1.6)
    fn finish(big: Pixels, small: Pixels, one: &Pixels) -> Art {
        let side = one.w + 2 * GLOW_M;
        let mut f = vec![0f32; side * side * 4];
        for y in 0..one.h {
            for x in 0..one.w {
                let (dx, dy) = ((18.0 - x as f32 - 0.5).max(x as f32 + 0.5 - (one.w as f32 - 18.0)).max(0.0), (18.0 - y as f32 - 0.5).max(y as f32 + 0.5 - (one.h as f32 - 18.0)).max(0.0));
                let a = (18.5 - dx.hypot(dy)).clamp(0.0, 1.0);
                for c in 0..4 {
                    f[((y + GLOW_M) * side + x + GLOW_M) * 4 + c] = one.px[(y * one.w + x) * 4 + c] as f32 * a;
                }
            }
        }
        blur::blur::<4>(&mut f, side, side, 18.0);
        f.chunks_exact_mut(4).for_each(|p| blur::saturate(p, 1.6));
        Art { big, small, glow: Pixels { w: side, h: side, px: f.iter().map(|v| v.round() as u8).collect() } }
    }
}

fn hsl(h: u32, s: f32, l: f32) -> Rgba {
    let f = |n: f32| {
        let k = (n + h as f32 / 30.0) % 12.0;
        255.0 * (l - s * l.min(1.0 - l) * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0))
    };
    Rgba(f(0.0), f(8.0), f(4.0), 1.0)
}

/// The song and the small facts the open island shows.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Facts {
    pub time: String,
    pub temp: Option<String>,
    pub has: bool,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub pos: f32,
    pub dur: f32,
    pub browser: bool,
    pub lyric: Option<String>,
    /// 0..1; 0 when muted (the sound tab's icon follows it)
    pub vol: f32,
}

/// Under the mouse, 0..1 each (they fade as in the page).
#[derive(Clone, Copy, Default, Debug)]
pub struct Touch {
    pub hover: [f32; TARGETS],
    pub press: [f32; TARGETS],
}
pub const TARGETS: usize = 13;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Tab(usize), // 0 Media .. 6 Clipboard
    Settings,
    PopOut,
    Prev,
    Toggle,
    Next,
    Seek,
}
impl Target {
    pub fn index(self) -> usize {
        match self {
            Target::Tab(i) => i,
            Target::Settings => 7,
            Target::PopOut => 8,
            Target::Prev => 9,
            Target::Toggle => 10,
            Target::Next => 11,
            Target::Seek => 12,
        }
    }
}

/// A layer on its way in or out: opacity, blur (CSS px), scale.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Layer {
    pub opacity: f32,
    pub blur: f32,
    pub scale: f32,
}
impl Layer {
    pub const IN: Layer = Layer { opacity: 1.0, blur: 0.0, scale: 1.0 };
    pub const OUT: Layer = Layer { opacity: 0.0, blur: 6.0, scale: 0.92 };
}

/// One picture of the island, every moving value already worked out.
#[derive(Clone, Debug)]
pub struct Frame {
    pub cx: f32,
    pub w: f32,
    pub h: f32,
    pub r: f32,
    pub is_line: bool,
    /// closed (0) to open (1) shadows; may pass 1 on the way
    pub shadow: f32,
    pub tint: f32,
    pub sheen_open: bool,
    pub edge: f32,
    pub glow: f32,
    pub info: Layer,
    pub compact: Layer,
    pub open: Layer,
    /// the cover: playing 1, paused 0
    pub art: f32,
    pub art_glow: f32,
    /// the wave's clock, seconds; None: left out (draw_wave() puts it on top)
    pub wave: Option<f32>,
    /// the gear's turn, 0..1 (it springs, so not the same as its hover)
    pub gear: f32,
    /// a screen recorder runs: the solid look
    pub solid: bool,
}

impl Frame {
    pub fn rect(&self) -> Rect {
        Rect::new(self.cx - self.w / 2.0, 0.0, self.w, self.h)
    }
}

pub struct Scene {
    glass: Option<Pixels>,
    glass_bmp: Option<ID2D1Bitmap>,
    art: Art,
    /// the cover's bitmaps on the main surface and on the one aside
    art_bmp: [Option<[ID2D1Bitmap; 3]>; 2],
    /// where a layer on its way in or out is drawn first
    aside: Option<Surface>,
}

/// Where the open island's parts are, for drawing and for the mouse.
pub struct Places {
    pub tabs: [Rect; 7],
    seg: Rect,
    thumb: Rect,
    gear: Rect,
    clock: f32,
    temp: f32,
    art: Rect,
    title: (f32, f32),
    text_w: f32,
    eq: (f32, f32),
    pip: Option<Rect>,
    lyric_y: f32,
    progress: f32,
    pub bar: Rect,
    ctl: [Rect; 3],
}

const TIME: Font = Font { size: 14.0, weight: 600, spacing: 0.0, tabular: true };
const TITLE: Font = Font { size: 16.0, weight: 600, spacing: -0.16, tabular: false };
const LYRIC: Font = font(13.0, 400);
// the wave: a bar's width, the gap, the height
const BIG: (f32, f32, f32) = (3.0, 3.0, 18.0);
const SMALL: (f32, f32, f32) = (2.5, 2.0, 13.0);
const DIGITS: Font = Font { size: 12.0, weight: 500, spacing: 0.0, tabular: true };

impl Places {
    pub fn new(kit: &Kit, r: Rect, f: &Facts) -> Places {
        let (left, right) = (r.x + 16.0, r.x + r.w - 16.0);
        // the tabs: icons, the open one with its name
        let mut x = left + 3.0;
        let name = kit.measure("Media", font(14.0, 600));
        let tabs = std::array::from_fn(|i| {
            let w = if i == 0 { 11.0 + 16.0 + 7.0 + name + 13.0 } else { 34.0 };
            let t = Rect::new(x, 13.0, w, 30.0);
            x += w + 2.0;
            t
        });
        let seg = Rect::new(left, 10.0, x - 2.0 + 3.0 - left, 36.0);
        let gear = Rect::new(right - 2.0 - 26.0, 15.0, 26.0, 26.0);
        let clock_x = gear.x - 12.0 - kit.measure(&f.time, TIME);
        let temp_x = clock_x - 12.0 - f.temp.as_deref().map_or(0.0, |t| kit.measure(t, font(13.0, 600)));
        // Media, centred in what the top row leaves
        let mid = 54.0 + (r.h - 54.0 - 16.0).max(0.0) / 2.0;
        let art = Rect::new(left, mid - 66.0, 132.0, 132.0);
        let bx = left + 132.0 + 16.0;
        let bw = right - bx;
        let lyric = if f.lyric.is_some() { 8.0 + kit.line(LYRIC) } else { 0.0 };
        let top = mid - (116.875 + lyric) / 2.0;
        let head_mid = top + 38.875 / 2.0;
        let pip = f.browser.then(|| Rect::new(right - 30.0, head_mid - 15.0, 30.0, 30.0));
        let eq_x = right - 27.0 - if pip.is_some() { 42.0 } else { 0.0 };
        let progress = top + 46.875 + lyric;
        let c = progress + 26.0;
        let cx = bx + bw / 2.0;
        Places {
            tabs,
            seg,
            thumb: Rect::new(left + 3.0, 13.0, tabs[0].w.round(), 30.0),
            gear,
            clock: clock_x,
            temp: temp_x,
            art,
            title: (bx, top),
            text_w: eq_x - 12.0 - bx,
            eq: (eq_x, head_mid - 9.0),
            pip,
            lyric_y: top + 46.875,
            progress,
            bar: Rect::new(bx + 44.0, progress, bw - 88.0, 18.0),
            ctl: [Rect::new(cx - 74.0, c + 4.0, 36.0, 36.0), Rect::new(cx - 22.0, c, 44.0, 44.0), Rect::new(cx + 38.0, c + 4.0, 36.0, 36.0)],
        }
    }

    pub fn hit(&self, f: &Facts, x: f32, y: f32) -> Option<Target> {
        if let Some(i) = self.tabs.iter().position(|t| t.has(x, y)) {
            return Some(Target::Tab(i));
        }
        if self.gear.has(x, y) {
            return Some(Target::Settings);
        }
        if !f.has {
            return None;
        }
        if self.pip.is_some_and(|p| p.has(x, y)) {
            return Some(Target::PopOut);
        }
        if f.dur > 0.0 && self.bar.has(x, y) {
            return Some(Target::Seek);
        }
        [Target::Prev, Target::Toggle, Target::Next].into_iter().zip(self.ctl).find(|(_, r)| r.has(x, y)).map(|(t, _)| t)
    }
}

/// m:ss, or h:mm:ss (renderer.js fmt)
pub fn fmt(sec: f32) -> String {
    let s = sec.max(0.0) as u32;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// cubic-bezier(x1, y1, x2, y2) at t
pub fn bezier(p: [f32; 4], t: f32) -> f32 {
    if t <= 0.0 || t >= 1.0 {
        return t.clamp(0.0, 1.0);
    }
    let f = |a: f32, b: f32, u: f32| 3.0 * a * u * (1.0 - u) * (1.0 - u) + 3.0 * b * u * u * (1.0 - u) + u * u * u;
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..22 {
        let m = (lo + hi) / 2.0;
        if f(p[0], p[2], m) < t { lo = m } else { hi = m }
    }
    f(p[1], p[3], (lo + hi) / 2.0)
}

/// How tall each of the wave's five bars is at `t` seconds (@keyframes eq); None: paused.
fn wave(t: Option<f32>) -> [f32; 5] {
    let Some(t) = t else { return [0.22; 5] };
    [(0.9, 0.0), (0.7, 0.3), (1.1, 0.6), (0.8, 0.15), (0.95, 0.45)].map(|(dur, ahead)| {
        let p = ((t + ahead) / dur).fract();
        let e = bezier([0.42, 0.0, 0.58, 1.0], if p < 0.5 { p * 2.0 } else { 2.0 - p * 2.0 });
        // the way back eases from the top again: the same curve, mirrored
        let e = if p < 0.5 { e } else { 1.0 - bezier([0.42, 0.0, 0.58, 1.0], p * 2.0 - 1.0) };
        0.28 + 0.72 * e
    })
}

/// The wave's bars at full height, and how much of it each has at `t`.
fn bars(s: &Surface, x: f32, y: f32, (w, gap, h): (f32, f32, f32), t: Option<f32>) -> [(Rect, f32); 5] {
    let tall = wave(t);
    // each bar as wide as the others, wherever it starts
    std::array::from_fn(|i| (Rect { x: s.snap(x + i as f32 * (w + gap)), w: s.snap(w), ..s.snap_rect(Rect::new(x, y, w, h)) }, tall[i]))
}

fn about(x: f32, y: f32, sx: f32, sy: f32) -> Matrix3x2 {
    Matrix3x2 { M11: sx, M12: 0.0, M21: 0.0, M22: sy, M31: x - x * sx, M32: y - y * sy }
}

impl Scene {
    pub fn new() -> Scene {
        Scene { glass: None, glass_bmp: None, art: Art::default(), art_bmp: [None, None], aside: None }
    }
    pub fn set_glass(&mut self, g: Option<Vec<u8>>) {
        self.glass = g.map(|px| Pixels { w: blur::GLASS_W, h: blur::GLASS_H, px });
        self.glass_bmp = None;
    }
    pub fn set_art(&mut self, a: Art) {
        self.art = a;
        self.art_bmp = [None, None];
    }
    /// Once nothing moves: what only a moving layer needs is given back.
    pub fn settle(&mut self, closed: bool) {
        self.aside = None;
        if closed {
            self.glass_bmp = None;
        }
        self.art_bmp[1] = None;
    }

    pub fn draw(&mut self, kit: &Kit, s: &Surface, fr: &Frame, f: &Facts, t: &Touch) -> Result<()> {
        // the island stands on a whole device pixel, and everything in it is placed from there
        let r = Rect { x: s.snap(fr.rect().x), ..fr.rect() };
        let sr = s.snap_rect(fr.rect());
        // docked: the top corners are square, so the shape starts above the screen's edge
        let shape = Rect::new(sr.x, -60.0, sr.w, sr.h + 60.0);
        s.begin();
        self.shadows(kit, s, sr, shape, fr)?;
        if fr.is_line {
            s.fill(shape, fr.r, MINT.alpha(0.95))?;
        } else {
            self.surface(kit, s, sr, shape, fr)?;
        }
        s.push_clip(kit, shape, fr.r)?;
        for (layer, which) in [(fr.info, 0), (fr.compact, 1), (fr.open, 2)] {
            if layer.opacity <= 0.0 {
                continue;
            }
            if layer == Layer::IN {
                self.layer(kit, s, which, r, fr, f, t)?;
                continue;
            }
            // on its way: drawn aside, blurred, then faded and scaled about the island's middle
            let (w, h) = (((r.x + r.w).min(WIN_W) * s.k).ceil() as i32, ((r.y + r.h) * s.k).ceil() as i32);
            if w <= 0 || h <= 0 {
                continue;
            }
            let aside = match self.aside.take() {
                Some(a) => a,
                None => Surface::new(kit, s.w, s.h, s.k)?,
            };
            aside.begin();
            self.layer(kit, &aside, which, r, fr, f, t)?;
            aside.end()?;
            let (w, h) = (w.min(s.w) as usize, h.min(s.h) as usize);
            let row = s.w as usize * 4;
            let rows = aside.pixels().chunks_exact(row).take(h).flat_map(|r| &r[..w * 4]);
            // blurred, half the pixels show the same picture at a quarter of the work
            let step = if layer.blur > 0.8 { 2 } else { 1 };
            let (mut w, mut h) = (w, h);
            let px = if step == 2 {
                let mut p;
                (p, w, h) = blur::half(aside.pixels(), row, w, h);
                blur::blur::<4>(&mut p, w, h, layer.blur * s.k / 2.0);
                p.iter().map(|v| (v + 0.5) as u8).collect()
            } else if layer.blur > 0.05 {
                let mut p: Vec<f32> = rows.map(|v| *v as f32).collect();
                blur::blur::<4>(&mut p, w, h, layer.blur * s.k);
                p.iter().map(|v| (v + 0.5) as u8).collect()
            } else {
                rows.copied().collect()
            };
            let b = s.bitmap(&Pixels { w, h, px })?;
            self.aside = Some(aside);
            let (cx, cy) = r.center();
            s.transform(&about(cx, cy, layer.scale, layer.scale));
            s.image(&b, Rect::new(0.0, 0.0, (w * step) as f32 / s.k, (h * step) as f32 / s.k), layer.opacity);
            s.transform(&Matrix3x2::identity());
        }
        s.pop();
        s.end()
    }

    fn shadows(&self, kit: &Kit, s: &Surface, r: Rect, shape: Rect, fr: &Frame) -> Result<()> {
        let t = fr.shadow;
        let m = |a: f32, b: f32| a + (b - a) * t;
        // last in the list is lowest
        if t > 0.0 {
            let spread = 0.5 * t;
            s.ring(kit, shape.inset(-spread), fr.r + spread, shape, fr.r, black(0.35 * t.min(1.0)))?;
            s.shadow(kit, r, fr.r, true, Shadow { y: 8.0 * t, blur: 14.0 * t, spread: -6.0 * t, color: black(0.45 * t.min(1.0)) })?;
        }
        s.shadow(kit, r, fr.r, true, Shadow { y: m(6.0, 1.0), blur: m(18.0, 3.0), spread: m(-6.0, 0.0), color: black(m(0.45, 0.18)) })
    }

    fn surface(&mut self, kit: &Kit, s: &Surface, r: Rect, shape: Rect, fr: &Frame) -> Result<()> {
        // every coat has its own soft edge, as in the page: together they make the corners fuller
        s.fill(shape, fr.r, Rgba(20.0, 20.0, 26.0, 0.6))?;
        let tint = TINT_CLOSED.mix(TINT_OPEN, fr.tint.clamp(0.0, 1.0));
        if fr.solid {
                s.linear(shape, fr.r, r, 180.0, &[(0.0, Rgba(44.0, 53.0, 55.0, 1.0)), (1.0, Rgba(27.0, 32.0, 34.0, 1.0))])?;
            } else if let Some(g) = &self.glass {
                if self.glass_bmp.is_none() {
                    self.glass_bmp = Some(s.bitmap(g)?);
                }
                s.image_in(self.glass_bmp.as_ref().unwrap(), Rect::new(0.0, 0.0, WIN_W, WIN_H), shape, fr.r)?;
            }
        s.fill(shape, fr.r, tint)?;
        if fr.glow > 0.0 {
            let (g1, g2) = (MINT.alpha(0.30), MINT.alpha(0.14));
            // the first in the list is on top
            s.radial(shape, fr.r, (r.x + r.w, r.y), (r.w * 0.8, r.h * 0.7), &[(0.0, g2), (0.6, MINT.alpha(0.0))], fr.glow)?;
            s.radial(shape, fr.r, (r.x, r.y + r.h), (r.w * 1.2, r.h * 0.9), &[(0.0, g1), (0.6, MINT.alpha(0.0))], fr.glow)?;
        }
        let (a, end) = if fr.sheen_open { (0.16, 0.38) } else { (0.06, 0.45) };
        s.linear(shape, fr.r, r, 180.0, &[(0.0, white(a)), (end, white(0.0))])?;
        if fr.edge > 0.0 {
            let e = fr.edge;
            let inner = Rect::new(r.x + e, r.y + e, r.w - 2.0 * e, r.h - 2.0 * e);
            // the top corners are square: the inner edge's top is drawn above the box and cut
            let open_in = Rect::new(inner.x, shape.y, inner.w, inner.y + inner.h - shape.y);
            s.ring(kit, shape, fr.r, open_in, (fr.r - e).max(0.0), white(0.22 * e))?;
            s.fill(Rect::new(inner.x, r.y, inner.w, e), 0.0, white(0.22 * e))?;
            s.fill(Rect::new(r.x, r.y, r.w, e), 0.0, white(0.55 * e))?;
        }
        Ok(())
    }

    fn arts(&mut self, s: &Surface, moving: bool) -> Result<[ID2D1Bitmap; 3]> {
        let at = &mut self.art_bmp[moving as usize];
        if at.is_none() {
            *at = Some([s.bitmap(&self.art.big)?, s.bitmap(&self.art.small)?, s.bitmap(&self.art.glow)?]);
        }
        Ok(at.clone().unwrap())
    }

    #[allow(clippy::too_many_arguments)]
    fn layer(&mut self, kit: &Kit, s: &Surface, which: usize, r: Rect, fr: &Frame, f: &Facts, t: &Touch) -> Result<()> {
        match which {
            0 => {
                let font = Font { size: 13.0, ..TIME };
                let w = kit.measure(&f.time, font);
                s.text(kit, &f.time, font, r.x + (r.w - w) / 2.0, r.y + (r.h - kit.line(font)) / 2.0, 0.0, 1000.0, false, WHITE)
            }
            1 => self.compact(kit, s, r, fr, f),
            _ => self.open(kit, s, r, fr, f, t),
        }
    }

    /// The wave of a still frame drawn without it: where it is, and its bars at `t` when asked to.
    /// They go straight into the pixels: Direct2D keeps its helper threads awake after each drawing,
    /// and for five bars 60 times a second that was most of a core.
    pub fn wave(&self, kit: &Kit, s: &Surface, fr: &Frame, f: &Facts, t: Option<f32>) -> Rect {
        let r = Rect { x: s.snap(fr.rect().x), ..fr.rect() };
        let ((x, y), size) = if fr.open == Layer::IN { (Places::new(kit, r, f).eq, BIG) } else { ((r.x + r.w - 14.0 - 20.5, r.y + r.h / 2.0 - 6.5), SMALL) };
        if t.is_some() {
            for (b, k) in bars(s, x, y, size, t) {
                s.pill(Rect { y: b.y + b.h / 2.0 * (1.0 - k), h: b.h * k, ..b }, (b.w / 2.0, 2.0 * k), MINT);
            }
        }
        Rect::new(x, y, 5.0 * size.0 + 4.0 * size.1, size.2)
    }

    fn eq(&self, s: &Surface, x: f32, y: f32, size: (f32, f32, f32), t: Option<f32>) -> Result<()> {
        for (b, k) in bars(s, x, y, size, t) {
            s.transform(&about(0.0, b.y + size.2 / 2.0, 1.0, k));
            s.fill(b, 2.0, MINT)?;
        }
        s.transform(&Matrix3x2::identity());
        Ok(())
    }

    /// Closed while a song plays: its cover and the wave.
    fn compact(&mut self, kit: &Kit, s: &Surface, r: Rect, fr: &Frame, f: &Facts) -> Result<()> {
        let a = s.snap_rect(Rect::new(r.x + 10.0, r.y + r.h / 2.0 - 10.0, 20.0, 20.0));
        if !self.art.small.px.is_empty() {
            let [_, small, _] = self.arts(s, fr.compact != Layer::IN)?;
            s.ring(kit, a.inset(-0.5), 6.5, a, 6.0, white(0.15))?;
            s.image_rounded(&small, a, 6.0)?;
        }
        match (fr.wave, f.playing) {
            (None, true) => Ok(()),
            (t, p) => self.eq(s, r.x + r.w - 14.0 - 20.5, r.y + r.h / 2.0 - 6.5, SMALL, t.filter(|_| p)),
        }
    }

    fn open(&mut self, kit: &Kit, s: &Surface, r: Rect, fr: &Frame, f: &Facts, t: &Touch) -> Result<()> {
        let p = Places::new(kit, r, f);
        // the top row
        let seg = s.snap_rect(p.seg);
        s.fill(seg, 14.0, black(0.22))?;
        s.ring(kit, seg, 14.0, seg.inset(0.5), 13.5, white(0.08))?;
        // it slides (a transform), so it is not on whole pixels itself
        let th = s.snap_rect(Rect { x: p.seg.x, ..p.thumb });
        let th = Rect { x: th.x + p.thumb.x - p.seg.x, ..th };
        s.shadow(kit, th, 11.0, false, Shadow { y: 2.0, blur: 8.0, spread: 0.0, color: black(0.25) })?;
        s.fill(th, 11.0, white(0.92))?;
        let speaker = if f.vol <= 0.0 { SPEAKER_MUTE } else if f.vol < 0.4 { SPEAKER_LOW } else { SPEAKER };
        for (i, icon) in [NOTE, MOON, CLOCK, speaker, PULSE, PAGE, CLIP].into_iter().enumerate() {
            let b = p.tabs[i];
            let c = if i == 0 { INK } else { SOFT.mix(WHITE, t.hover[i]) };
            s.icon(kit, icon, Rect::new(b.x + if i == 0 { 11.0 } else { 9.0 }, 20.0, 16.0, 16.0), S, c)?;
        }
        let (f14, f13) = (font(14.0, 600), font(13.0, 600));
        s.text(kit, "Media", f14, p.tabs[0].x + 34.0, 28.0 - kit.line(f14) / 2.0, 0.0, 1000.0, false, INK)?;
        if let Some(d) = &f.temp {
            s.text(kit, d, f13, p.temp, 28.0 - kit.line(f13) / 2.0, 0.0, 1000.0, false, WHITE)?;
        }
        s.text(kit, &f.time, TIME, p.clock, 20.3, 15.4, 1000.0, false, WHITE)?;
        let g = t.hover[Target::Settings.index()];
        s.fill(p.gear, 13.0, FILL_1.alpha(g))?;
        let (gx, gy) = p.gear.center();
        s.transform(&Matrix3x2::rotation_around(60f32.to_radians() * fr.gear, Vector2 { X: gx, Y: gy }));
        s.icon(kit, GEAR, Rect::new(p.gear.x + 5.5, p.gear.y + 5.5, 15.0, 15.0), S, DIM.mix(WHITE, g))?;
        s.transform(&Matrix3x2::identity());

        if !f.has {
            return self.empty(kit, s, r);
        }

        // the cover and its glow
        let [big, _, glow] = self.arts(s, fr.open != Layer::IN)?;
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let (ax, ay) = p.art.center();
        let gs = mix(0.8, 0.92, fr.art);
        let side = (132.0 + 2.0 * GLOW_M as f32) * gs;
        s.image(&glow, Rect::new(ax - side / 2.0, ay + mix(4.0, 8.0, fr.art) - side / 2.0, side, side), mix(0.35, 0.65, fr.art_glow));
        let k = mix(0.88, 1.0, fr.art);
        s.transform(&about(ax, ay, k, k));
        let a = s.snap_rect(p.art);
        s.ring(kit, a.inset(-0.5), 18.5, a, 18.0, white(0.16))?;
        s.image_rounded(&big, a, 18.0)?;
        s.transform(&Matrix3x2::identity());

        // the song
        let (bx, top) = p.title;
        s.text(kit, &f.title, TITLE, bx, top, 20.0, p.text_w, false, WHITE)?;
        s.text(kit, &f.artist, font(12.5, 400), bx, top + 22.0, 16.875, p.text_w, false, SOFT)?;
        if fr.wave.is_some() || !f.playing {
            self.eq(s, p.eq.0, p.eq.1, BIG, fr.wave.filter(|_| f.playing))?;
        }
        if let Some(b) = p.pip {
            let h = t.hover[Target::PopOut.index()];
            s.fill(s.snap_rect(b), 15.0, FILL_1)?;
            s.icon(kit, POPOUT, b.inset(6.5), S, SOFT.mix(WHITE, h))?;
        }
        if let Some(l) = &f.lyric {
            s.text(kit, l, LYRIC, bx, p.lyric_y, 0.0, p.bar.w + 88.0, false, MINT)?;
        }

        // the bar
        if f.dur > 0.0 {
            let (y, b) = (p.progress, p.bar);
            let ty = y + 9.0 - kit.line(DIGITS) / 2.0;
            s.text(kit, &fmt(f.pos), DIGITS, bx, ty, 0.0, 1000.0, false, DIM)?;
            let left = format!("-{}", fmt(f.dur - f.pos));
            s.text(kit, &left, DIGITS, b.x + b.w + 44.0 - kit.measure(&left, DIGITS), ty, 0.0, 1000.0, false, DIM)?;
            let h = t.hover[Target::Seek.index()];
            let th = 5.0 + 3.0 * h;
            let track = s.snap_rect(Rect::new(b.x, y + 9.0 - th / 2.0, b.w, th));
            s.fill(track, 3.0, white(0.18))?;
            let fw = b.w * (f.pos / f.dur).clamp(0.0, 1.0);
            s.fill(s.snap_rect(Rect::new(b.x, y + 9.0 - th / 2.0, fw, th)), 3.0, MINT)?;
            if h > 0.0 {
                let (kx, ky) = (b.x + fw, y + 9.0);
                let knob = Rect::new(kx - 6.0 * h, ky - 6.0 * h, 12.0 * h, 12.0 * h);
                s.shadow(kit, knob, 6.0 * h, false, Shadow { y: h, blur: 4.0 * h, spread: 0.0, color: black(0.4) })?;
                s.fill(knob, 6.0 * h, MINT)?;
            }
        }

        // the buttons
        for (i, target) in [Target::Prev, Target::Toggle, Target::Next].into_iter().enumerate() {
            let b = p.ctl[i];
            let (x, y) = b.center();
            let k = 1.0 - 0.14 * t.press[target.index()];
            let h = t.hover[target.index()];
            s.transform(&about(x, y, k, k));
            let box_ = s.snap_rect(b);
            if i == 1 {
                s.shadow(kit, box_, 22.0, false, Shadow { y: 4.0, blur: 14.0, spread: 0.0, color: black(0.25) })?;
                // :hover keeps style.css's own rule (a fainter white fill) over the mint
                s.fill(box_, 22.0, MINT.mix(white(0.20), h))?;
                s.push_clip(kit, box_, 22.0)?;
                s.ring(kit, box_.inset(-4.0), 26.0, Rect::new(box_.x, box_.y + 0.5, box_.w, box_.h), 22.0, white(0.3))?;
                s.pop();
                s.icon(kit, if f.playing { PAUSE } else { PLAY }, b.inset(11.0), None, PLAY_INK)?;
            } else {
                s.fill(box_, 18.0, FILL_1.alpha(h))?;
                s.icon(kit, if i == 0 { PREV } else { NEXT }, b.inset(8.0), None, WHITE)?;
            }
            s.transform(&Matrix3x2::identity());
        }
        Ok(())
    }

    fn empty(&self, kit: &Kit, s: &Surface, r: Rect) -> Result<()> {
        let mid = 54.0 + (r.h - 70.0).max(0.0) / 2.0;
        let x = r.x + 16.0;
        let b = s.snap_rect(Rect::new(x + 6.0, mid - 38.0, 76.0, 76.0));
        s.linear(b, 22.0, b, 145.0, &[(0.0, white(0.14)), (1.0, white(0.04))])?;
        s.ring(kit, b, 22.0, b.inset(0.5), 21.5, white(0.15))?;
        s.icon(kit, NOTE, Rect::new(x + 29.0, mid - 15.0, 30.0, 30.0), S, DIM)?;
        s.text(kit, "Nothing playing", Font { size: 15.0, weight: 600, spacing: -0.15, tabular: false }, x + 98.0, mid - 27.25, 18.75, 1000.0, false, WHITE)?;
        s.text(kit, "Play something in Spotify, YouTube or any player and it shows up here.", font(12.5, 400), x + 98.0, mid - 6.5, 16.875, r.w - 32.0 - 104.0, true, SOFT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wave_starts_like_the_page() {
        // the page's bars at currentTime 0 (ref/out/open-playing.json)
        let w = wave(Some(0.0));
        assert!((w[0] - 0.28).abs() < 0.001 && (w[1] - 0.9705).abs() < 0.03 && (w[4] - 0.9961).abs() < 0.02, "{w:?}");
    }

    #[test]
    fn times() {
        assert_eq!((fmt(83.9), fmt(3723.0), fmt(-1.0)), ("1:23".into(), "1:02:03".into(), "0:00".into()));
    }
}
