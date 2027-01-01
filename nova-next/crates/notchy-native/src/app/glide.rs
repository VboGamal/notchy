// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The way open, closed, bigger under the mouse and out of a browser's way, moved by Windows itself:
//! the pieces are drawn once, and the window manager moves the pictures at the display's own pace. At
//! 240 Hz the processor could not draw three windows for every frame, least of all on battery.
//! The island's own windows stay where they are for the mouse, all but unseen, until the move is over.
use super::*;
use crate::scene::{self, bar, Part};
use windows::Win32::Graphics::{DirectComposition::*, Dwm::{DwmSetWindowAttribute, DWMWA_CLOAK}, Dxgi::IDXGIDevice};

const CLASS: windows::core::PCWSTR = w!("NotchyGlide");
/// The window it is seen in, for the thread that takes the glass: left out of the picture like the island's own.
pub static HOST: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
/// It moves now: what is behind it is not looked at again until it is there.
pub static MOVES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Long after every move is over.
const AFTER: Duration = Duration::from_secs(10);
const STEP: f32 = 1.0 / 120.0;
/// Its pictures while something lights up on the way.
const AGAIN: Duration = Duration::from_millis(16);

/// The pictures, the lowest first.
const LEFT: usize = 0;
const SHADOW: usize = 2;
const GLASS: usize = 3;
const COVER: usize = 4;
const WORDS: usize = 5;
const SHUT: usize = 6;
const PLATES: usize = 7;
/// What moves of each: x, y, how big (across and down), how opaque; then the cut and all of it together.
const EACH: usize = 5;
const CUT: usize = PLATES * EACH;
const ALL: usize = CUT + 5;
const N: usize = ALL + EACH;
type Look = [f32; N];

/// One picture: a window nobody sees, whose content is shown in the host's.
struct Plate {
    hwnd: HWND,
    v: IDCompositionVisual,
    scale: IDCompositionScaleTransform,
    group: IDCompositionEffectGroup,
}
impl Drop for Plate {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}
/// What it opens as: the open island, or an alert, the next song's banner or the card at their own size.
#[derive(Clone, Copy, PartialEq)]
pub struct Big {
    pub mode: Mode,
    size: (f32, f32, f32),
    look: scene::Look,
    /// glass and a full shadow; the other alerts are black
    clear: bool,
}
pub struct Glide {
    what: Option<Big>,
    pub host: HWND,
    // (Windows lets go of them in this order, before the windows)
    root: Plate,
    clip: IDCompositionRectangleClip,
    plates: Vec<Plate>,
    _target: IDCompositionTarget,
    dev: IDCompositionDevice,
    /// what it was made for
    made: Made,
    /// the host's corner on the screen, and its size
    at: (i32, i32),
    /// the open island's box in its picture, device pixels
    open: Rect,
    /// the glass, the words and the shadow are as they will be seen; and the two pieces
    pub fresh: [bool; 3],
    pub wings: [bool; 2],
    wing_k: [f32; 2],
    /// seen now, instead of the island's own windows
    pub on: bool,
    /// the next picture of these is the first again
    pub over: bool,
    /// how much later than its values it is seen
    lag: Duration,
    until: Instant,
    drawn: Instant,
    end: Look,
}
type Made = (Place, (i32, i32), f32, Option<(f32, i32)>, bool);
impl Drop for Glide {
    fn drop(&mut self) {
        HOST.store(0, Relaxed);
        MOVES.store(false, Relaxed);
        let _ = unsafe { DestroyWindow(self.host) };
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
}

/// A layered window's whole picture.
fn show(hwnd: HWND, s: &Surface, at: Option<POINT>, alpha: u8) {
    let (size, zero) = (SIZE { cx: s.w, cy: s.h }, POINT::default());
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
    let _ = unsafe { UpdateLayeredWindow(hwnd, None, at.as_ref().map(|p| p as *const POINT), Some(&size), Some(s.dc), Some(&zero), COLORREF(0), Some(&blend), ULW_ALPHA) };
}

/// A trial's is beside the screen, where its picture can still be taken.
fn left(at: (i32, i32), hidden: bool) -> i32 {
    if hidden { at.0 - 9000 } else { at.0 }
}

/// A cubic through `v`, one value every STEP: its four numbers for the piece after `i`.
fn cubic(v: &[f32], i: usize) -> [f32; 4] {
    let slope = |i: usize| {
        let (a, b) = (i.saturating_sub(1), (i + 1).min(v.len() - 1));
        (v[b] - v[a]) / ((b - a) as f32 * STEP)
    };
    let (d, a, b) = ((v[i + 1] - v[i]) / STEP, slope(i), slope(i + 1));
    [v[i], a, (3.0 * d - 2.0 * a - b) / STEP, (a + b - 2.0 * d) / (STEP * STEP)]
}

/// A property's way to its value. One that stays is a way too: a plain number equal to the last plain one is
/// passed over, and the property keeps what the animation between them left (the whole island, 16% opaque).
fn way(dev: &IDCompositionDevice, v: &[f32]) -> Result<IDCompositionAnimation> {
    let end = v[v.len() - 1];
    let steps = v.iter().rposition(|x| (x - end).abs() > 1e-4).map_or(0, |last| last + 1);
    unsafe {
        let a = dev.CreateAnimation()?;
        if steps == 0 {
            a.AddCubic(0.0, end, 0.0, 0.0, 0.0)?;
        }
        for i in 0..steps {
            let [c, l, q, t] = cubic(v, i);
            a.AddCubic((i as f32 * STEP) as f64, c, l, q, t)?;
        }
        a.End((steps.max(1) as f32 * STEP) as f64, end)?;
        Ok(a)
    }
}

impl Glide {
    /// Seven windows take 35 ms to make: they are made before the mouse comes, and kept.
    fn new(made: Made, size: (i32, i32), at: (i32, i32), hidden: bool) -> Result<Glide> {
        unsafe {
            let inst = HINSTANCE(GetModuleHandleW(None)?.0);
            static ONCE: std::sync::Once = std::sync::Once::new();
            ONCE.call_once(|| {
                RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: CLASS, ..Default::default() });
            });
            let dev: IDCompositionDevice = DCompositionCreateDevice(None::<&IDXGIDevice>)?;
            let x = left(at, hidden);
            let host = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST, CLASS, w!(""), WS_POPUP, x, at.1, size.0, size.1, None, None, Some(inst), None)?;
            HOST.store(host.0 as isize, Relaxed);
            grab::join(host);
            let target = dev.CreateTargetForHwnd(host, true)?;
            let plate = |filled: bool| -> Result<Plate> {
                let hwnd = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, CLASS, w!(""), WS_POPUP, 0, 0, 1, 1, None, None, Some(inst), None)?;
                let (v, scale, group) = (dev.CreateVisual()?, dev.CreateScaleTransform()?, dev.CreateEffectGroup()?);
                let p = Plate { hwnd, v, scale, group };
                p.v.SetTransform(&p.scale)?;
                p.v.SetEffect(&p.group)?;
                if filled {
                    let cloak = windows::core::BOOL(1);
                    DwmSetWindowAttribute(hwnd, DWMWA_CLOAK, &cloak as *const _ as *const _, 4)?;
                    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                    p.v.SetContent(&dev.CreateSurfaceFromHwnd(hwnd)?)?;
                }
                Ok(p)
            };
            let (root, cut, clip) = (plate(false)?, dev.CreateVisual()?, dev.CreateRectangleClip()?);
            let plates = (0..PLATES).map(|_| plate(true)).collect::<Result<Vec<_>>>()?;
            root.v.SetBitmapInterpolationMode(DCOMPOSITION_BITMAP_INTERPOLATION_MODE_LINEAR)?;
            cut.SetClip(&clip)?;
            // each new one goes on top
            for (i, p) in plates.iter().enumerate() {
                if i == GLASS {
                    root.v.AddVisual(&cut, false, None)?;
                }
                (if (GLASS..=WORDS).contains(&i) { &cut } else { &root.v }).AddVisual(&p.v, false, None)?;
            }
            target.SetRoot(&root.v)?;
            let now = Instant::now();
            Ok(Glide { what: None, host, root, clip, plates, _target: target, dev, made, at, open: Rect::default(), fresh: [false; 3], wings: [false; 2], wing_k: [1.0; 2], on: false, over: false, lag: Duration::ZERO, until: now, drawn: now, end: [0.0; N] })
        }
    }

    /// For another place, or other pieces.
    fn settle(&mut self, made: Made, size: (i32, i32), at: (i32, i32), hidden: bool) {
        let _ = unsafe { SetWindowPos(self.host, None, left(at, hidden), at.1, size.0, size.1, SWP_NOZORDER | SWP_NOACTIVATE) };
        (self.made, self.at, self.what, self.wings) = (made, at, None, [false; 2]);
    }

    /// Sends it on its way: `v`, one picture's values every STEP.
    fn go(&self, v: &[Look], pose: Pose) -> Result<()> {
        let of = |i: usize| -> Vec<f32> { v.iter().map(|l| l[i]).collect() };
        unsafe {
            for (n, p) in self.plates.iter().chain([&self.root]).enumerate() {
                let i = if n == PLATES { ALL } else { n * EACH };
                let [x, y, w, h, a] = std::array::from_fn(|j| of(i + j));
                p.v.SetOffsetX(&way(&self.dev, &x)?)?;
                p.v.SetOffsetY(&way(&self.dev, &y)?)?;
                p.scale.SetScaleX(&way(&self.dev, &w)?)?;
                p.scale.SetScaleY(&way(&self.dev, &h)?)?;
                p.group.SetOpacity(&way(&self.dev, &a)?)?;
            }
            let [l, t, r, b, round] = std::array::from_fn(|j| of(CUT + j));
            self.clip.SetLeft(&way(&self.dev, &l)?)?;
            self.clip.SetTop(&way(&self.dev, &t)?)?;
            self.clip.SetRight(&way(&self.dev, &r)?)?;
            self.clip.SetBottom(&way(&self.dev, &b)?)?;
            self.clip.SetBottomLeftRadiusX(&way(&self.dev, &round)?)?;
            self.clip.SetBottomLeftRadiusY(&way(&self.dev, &round)?)?;
            self.clip.SetBottomRightRadiusX(&way(&self.dev, &round)?)?;
            self.clip.SetBottomRightRadiusY(&way(&self.dev, &round)?)?;
            let top = if pose == Pose::Top { vec![0.0] } else { round };
            self.clip.SetTopLeftRadiusX(&way(&self.dev, &top)?)?;
            self.clip.SetTopLeftRadiusY(&way(&self.dev, &top)?)?;
            self.clip.SetTopRightRadiusX(&way(&self.dev, &top)?)?;
            self.clip.SetTopRightRadiusY(&way(&self.dev, &top)?)?;
            self.dev.Commit()
        }
    }
}

impl App {
    /// The mouse is about to open it, or it is open: its pictures are made and kept as they will be seen.
    pub fn glide_ready(&mut self, now: Instant, mode: Mode) {
        self.glide_make();
        if self.glide.as_ref().is_some_and(|g| !g.on) && !self.only_line() {
            let big = if mode > Mode::Compact { self.big_of(mode) } else { self.big(now) };
            if self.glide_pictures(now, big).is_err() {
                self.glide = None;
            }
        }
    }
    /// Only what they are shown with.
    pub fn glide_make(&mut self) {
        if self.glide.as_ref().is_some_and(|g| g.on) {
            return;
        }
        if self.recording || self.no_glide.is_some_and(|t| t.elapsed() < Duration::from_secs(60)) {
            self.glide = None;
            return;
        }
        if self.only_line() {
            return;
        }
        let made = self.glide_for();
        if self.glide.as_ref().is_none_or(|g| g.made != made) {
            let (p, (w, h)) = (self.spot(), self.s_size());
            // room for all three windows
            let (mut l, mut t, mut r, mut b) = (p.x(), p.y(), p.x() + w, p.y() + h);
            for (_, a) in self.wing_areas() {
                (l, t, r, b) = (l.min(a.left), t.min(a.top), r.max(a.right), b.max(a.bottom));
            }
            if let Some(g) = &mut self.glide {
                return g.settle(made, (r - l, b - t), (l, t), self.trial.hidden);
            }
            match Glide::new(made, (r - l, b - t), (l, t), self.trial.hidden) {
                Ok(g) => self.glide = Some(g),
                // the island draws its moves itself for a minute
                Err(_) => {
                    self.no_glide = Some(Instant::now());
                    let _ = unsafe { DestroyWindow(HWND(HOST.swap(0, Relaxed) as *mut _)) };
                }
            }
        }
    }
    /// The thin line at the top or the bottom draws itself.
    fn only_line(&self) -> bool {
        self.is_line() && !self.spot().pose.side()
    }
    fn s_size(&self) -> (i32, i32) {
        (self.s.w, self.s.h)
    }
    fn glide_for(&self) -> Made {
        let bar = self.bar_on().then(|| bar::size(&self.facts).0 * self.open_zoom());
        (self.spot(), self.s_size(), bar.unwrap_or(self.open_zoom()), self.wings.as_ref().map(|v| v.size()), bar.is_some())
    }
    pub fn big_of(&self, mode: Mode) -> Big {
        let size = match mode {
            Mode::Peek => PEEK,
            Mode::Card | Mode::Toast => self.own_size(mode),
            _ => self.open_size(),
        };
        Big { mode, size, look: self.look_of(mode), clear: mode != Mode::Toast || self.facts.toast.clear() }
    }
    /// What is seen of it now, or was last while that goes.
    fn big(&self, now: Instant) -> Big {
        let fades = |f: &Fade| f.0[0].get(now) > 0.0 || f.0[0].moving(now);
        match self.alert {
            _ if self.mode > Mode::Compact => self.big_of(self.mode),
            // (until the box is closed too)
            Some(b) if [&self.m.toast, &self.m.peek, &self.m.card].into_iter().any(fades) || self.glide.as_ref().is_some_and(|g| g.on && g.what == Some(b)) => b,
            _ => self.big_of(Mode::Open),
        }
    }
    /// The scale its pictures are made at: the open island's biggest.
    fn glide_k(&self, big: Big) -> f32 {
        self.place.k * if big.mode != Mode::Open { 1.0 } else if self.bar_on() || self.spot().pose.side() { self.open_zoom() } else { grown(self.open_zoom()) }
    }

    /// What isn't as it will be seen is drawn again.
    fn glide_pictures(&mut self, now: Instant, big: Big) -> Result<()> {
        if let Some(g) = self.glide.as_mut().filter(|g| g.what != Some(big)) {
            (g.what, g.fresh) = (Some(big), [false; 3]);
        }
        if theme::moving() && matches!(big.mode, Mode::Open | Mode::Peek) && self.glide.as_ref().is_some_and(|g| !g.fresh[0]) {
            self.stage(now);
        }
        for (i, part) in [(0, Part::Glass), (1, Part::Words), (2, Part::Shadow)] {
            if self.glide.as_ref().is_some_and(|g| !g.fresh[i]) {
                self.glide_draw(now, part, big)?;
                if let Some(g) = &mut self.glide {
                    g.fresh[i] = true;
                }
            }
        }
        if big.mode == Mode::Open { self.glide_wings(now) } else { Ok(()) }
    }
    fn glide_draw(&mut self, now: Instant, part: Part, big: Big) -> Result<()> {
        let ((w, h, r), on, opens) = (big.size, big.clear as u8 as f32, big.mode == Mode::Open);
        let layer = |m: Mode| if big.mode == m { Layer::IN } else { Layer::OUT };
        let glow = (big.mode == Mode::Card || matches!(big.look, scene::Look::Alert | scene::Look::Lost) || (big.mode >= Mode::Peek && self.song.has) || (big.mode == Mode::Peek && self.goal_shown())) as u8 as f32;
        let fr = Frame { w, h, r, inner: 1.0, outer: 1.0, whole: false, tint: on, shadow: on, look: big.look, carded: (big.mode == Mode::Card) as u8 as f32, glow, info: Layer::OUT, compact: Layer::OUT, toast: layer(Mode::Toast), card: layer(Mode::Card), peek: layer(Mode::Peek), open: layer(Mode::Open), is_line: false, mark: false, party: self.party.filter(|_| !opens).map(|t| (now - t).as_secs_f32()), dots: if big.mode == Mode::Toast { Dots::Toast } else { Dots::Open }, ..self.frame(now, Some(self.clock(now))) };
        let which = match part { Part::Glass => GLASS, Part::Words => WORDS, Part::Shadow => SHADOW };
        let open = self.glide_picture(now, &fr, self.glide_k(big), Some(part), which)?;
        if let Some(g) = &mut self.glide {
            g.open = open;
        }
        Ok(())
    }
    /// The closed island as it will be.
    fn glide_shut(&mut self, now: Instant) -> Result<()> {
        let fr = self.frame(now + AFTER, Some(self.clock(now)));
        self.glide_picture(now, &fr, self.place.k, None, SHUT).map(|_| ())
    }
    /// Draws one of them where the island's own picture is, which is put back after. Where its box is.
    fn glide_picture(&mut self, now: Instant, fr: &Frame, k: f32, part: Option<Part>, which: usize) -> Result<Rect> {
        let was = (self.s.pixels().to_vec(), self.s.k, self.s.at.get(), self.s.zoom.get());
        self.s.set_k(k);
        let (p, by) = (self.spot().anchor(), self.place.k / k);
        self.s.at.set(spot_in_window(&self.s, fr, p.0 * by, p.1 * by, by));
        self.s.zoom.set((1.0, (0.0, 0.0)));
        let t = Touch { hover: self.m.hover.map(|a| a.get(now)), press: self.m.press.map(|a| a.get(now)) };
        self.scene.part = part;
        let drawn = self.scene.draw_in(&self.kit, &self.s, fr, &self.facts, &t, None);
        self.scene.part = None;
        let (at, r) = (self.s.at.get(), self.s.snap_rect(fr.rect()));
        if let Some(g) = self.glide.as_ref().filter(|_| drawn.is_ok()) {
            show(g.plates[which].hwnd, &self.s, None, 255);
        }
        self.s.set_k(was.1);
        self.s.at.set(was.2);
        self.s.zoom.set(was.3);
        self.s.pixels_mut().copy_from_slice(&was.0);
        drawn.map(|_| Rect::new(at.0 as f32 + r.x * k, at.1 as f32 + r.y * k, r.w * k, r.h * k))
    }
    /// The two pieces. One on its way bigger is made for that.
    fn glide_wings(&mut self, now: Instant) -> Result<()> {
        let rest = self.open_zoom();
        for i in 0..2 {
            let Some((v, g)) = self.wings.as_ref().zip(self.glide.as_ref()) else { return Ok(()) };
            let k = self.place.k * if v.grows(i, now) { grown(rest) } else if g.on { g.wing_k[i] / self.place.k } else { rest };
            if g.wings[i] && (g.wing_k[i] == k || g.on) {
                continue;
            }
            let k = if g.on { g.wing_k[i] } else { k };
            self.draw_wing(i, k, now)?;
            let there = self.wing_spots(now, true);
            let (v, g) = (self.wings.as_ref().unwrap(), self.glide.as_mut().unwrap());
            show(g.plates[LEFT + i].hwnd, v.surface(i), None, 255);
            (g.wings[i], g.wing_k[i]) = (true, k);
            if let Some(at) = there.filter(|_| g.on) {
                show(v.window(i), v.surface(i), Some(at[i].0), 1);
            }
        }
        Ok(())
    }

    /// Windows can do all that moves now.
    pub fn may_glide(&self, now: Instant) -> bool {
        let m = &self.m;
        let gone = |f: &Fade| f.0[0].to == 0.0 && !f.0[0].moving(now);
        let hops = self.hop.is_some() || self.near.moving(now);
        let big = self.big(now);
        let opens = self.mode > Mode::Compact || m.open.0[0].get(now) > 0.0 || m.tint.get(now) > 0.0 || big.mode != Mode::Open;
        self.glide.is_some()
            && (self.shown || hops)
            && !(self.covered || self.away || self.recording || self.only_line() || self.press.is_some())
            // one of them turns into another only as the island draws it
            && [(&m.open, Mode::Open), (&m.toast, Mode::Toast), (&m.card, Mode::Card), (&m.peek, Mode::Peek)].into_iter().all(|(f, mode)| mode == big.mode || gone(f))
            && !m.pull.moving(now)
            // (another tab may be higher: its picture and the one before it are of two heights)
            && !(self.mode == Mode::Open && m.h.moving(now) && !m.w.moving(now))
            && (self.party.is_none() || self.mode > Mode::Compact && self.mode != Mode::Open)
            // (the effect of a moving theme goes on under the open island: only the way there is Windows')
            && (!theme::moving() || hops || m.w.moving(now) || m.h.moving(now) || self.glide.as_ref().is_some_and(|g| g.on))
            && self.shaken.is_none()
            && !self.bar.with_tool()
            && if hops { !opens && !m.w.moving(now) } else {
                // (it is seen a little later than its values are there)
                self.glide.as_ref().is_some_and(|g| g.on && now < g.until) || opens && ([m.w, m.h, m.r, m.grow, m.tint, m.shadow].iter().chain(&m.open.0).chain(&m.info.0).chain(&m.compact.0).chain(&m.toast.0).chain(&m.card.0).chain(&m.peek.0).any(|a| a.moving(now)) || self.wings.as_ref().is_some_and(|v| v.travels(now)))
            }
    }

    /// All of it at `t`, in the host's own device pixels.
    fn glide_look(&self, g: &Glide, t: Instant) -> Look {
        let (m, p, what) = (&self.m, self.spot(), g.what.unwrap_or(self.big_of(Mode::Open)));
        let alert = what.mode != Mode::Open;
        let bar = self.bar_on() && !alert;
        let layer = match what.mode { Mode::Toast => &m.toast, Mode::Card => &m.card, Mode::Peek => &m.peek, _ => &m.open };
        let (k, by) = (p.k, self.swollen(t));
        let (w, h, r) = (m.w.get(t) * by * k, m.h.get(t) * by * k, m.r.get(t).max(0.0) * by * k);
        let (o, (ax, ay), (wide, tall)) = ((p.x() as f32 - g.at.0 as f32, p.y() as f32 - g.at.1 as f32), p.anchor(), (self.s.w as f32, self.s.h as f32));
        // as spot_in_window, between the pixels
        let side = p.pose.side();
        let x = o.0 + match p.pose {
            Pose::Left => 0.0,
            Pose::Right => wide - w,
            _ => (ax * k - w / 2.0).clamp(4.0 * k, (wide - w - 4.0 * k).max(4.0 * k)),
        };
        let y = o.1 + match p.pose {
            Pose::Top => 0.0,
            Pose::Low => (ay * k).clamp(0.0, (tall - h - 6.0 * k).max(0.0)),
            _ => (ay * k - h / 2.0).clamp(4.0 * k, (tall - h - 4.0 * k).max(4.0 * k)),
        };
        // (to another place it goes closed: the open one isn't drawn)
        let (f, mid) = (if g.open.w > 0.0 { g.open } else { Rect::new(0.0, 0.0, w, h) }, x + w / 2.0);
        let big = if alert { 1.0 } else { self.open_zoom() } * by * k / self.glide_k(what);
        let fold = if bar || side || alert || !self.three { 0.0 } else { m.fold.get(t) };
        let big = big + (w / f.w - big) * fold;
        let words = big * layer.0[2].get(t);
        // the bar's words stay in its middle, the open island's hang from its top; on a side they come in with its far end
        let down = |z: f32, off: f32| if bar || side || alert { y + h / 2.0 - (f.y + f.h / 2.0) * z } else { y + off - f.y * z };
        let across = |z: f32| match p.pose {
            Pose::Left => x + w - (f.x + f.w) * z,
            Pose::Right => x - f.x * z,
            _ => mid - (f.x + f.w / 2.0) * z,
        };
        let one = |v: f32| v.clamp(0.0, 1.0);
        let (tint, hops) = (one(m.tint.get(t)), g.what.is_none() || self.hop.is_some() || self.near.moving(t) || self.near.to < 1.0);
        // the thin handle comes when the rest is nearly as thin
        let thin = if self.line && side { scene::thin(w / k, h / k) } else { 0.0 };
        let shut = if hops { 1.0 } else if self.line && side { one(thin * 2.0) } else { one(m.info.0[0].get(t) + m.compact.0[0].get(t)) * (1.0 - tint) };
        let seen = if hops { 0.0 } else { one(2.0 - thin * 2.0) };
        let mut l = [0.0; N];
        let mut put = |i: usize, v: [f32; EACH]| l[i * EACH..][..EACH].copy_from_slice(&v);
        if let Some((v, at)) = self.wings.as_ref().zip(self.wing_at(t, false)) {
            for (i, (wx, wy, z)) in at.into_iter().enumerate() {
                let (s, low) = (v.surface(i), self.wing_low() as f32);
                let z = z * k / g.wing_k[i];
                put(LEFT + i, [wx - g.at.0 as f32 + s.w as f32 / 2.0 * (1.0 - z), wy - g.at.1 as f32 + low * (1.0 - z), z, z, seen * one(v.shows(t) * 1.4)]);
            }
        }
        let (sx, sy) = (w / f.w, h / f.h);
        put(SHADOW, [x - f.x * sx, y - f.y * sy, sx, sy, seen * if what.clear { one(m.shadow.get(t)) } else { 1.0 }]);
        // the old look and the alerts have a rim, which goes with the edge
        put(GLASS, if alert || !self.three { [x - f.x * sx, y - f.y * sy, sx, sy, seen] } else { [across(big), down(big, 0.0), big, big, seen] });
        // (a small black picture, far bigger: its soft edges are outside the cut)
        let z = f.w.max(f.h) / 4.0;
        let black = theme::now().is_none() || theme::black_closed();
        put(COVER, [mid - 8.0 * z, y + h / 2.0 - 8.0 * z, z, z, if !black { 0.0 } else if what.clear { seen * (1.0 - tint) } else if matches!(what.look, scene::Look::Alert | scene::Look::Lost) {
            // black until its light comes
            seen * (1.0 - one(m.glow.get(t)))
        } else { 0.0 }]);
        put(WORDS, [across(words), down(words, h / 2.0 * (1.0 - layer.0[2].get(t))), words, words, seen * one(layer.0[0].get(t))]);
        put(SHUT, [o.0, o.1, 1.0, 1.0, shut]);
        // (past the edge it is on, so that its corners there are square)
        let past = 60.0 * k;
        l[CUT..ALL].copy_from_slice(&[if p.pose == Pose::Left { x - past } else { x }, y, x + w + if p.pose == Pose::Right { past } else { 0.0 }, y + h, r.min(h / 2.0)]);
        let ((dx, dy), alpha, z) = hop_look(p.pose, self.near.get(t));
        let (cx, cy) = (mid, y + h / 2.0);
        l[ALL..].copy_from_slice(&[dx * k + cx * (1.0 - z), dy * k + cy * (1.0 - z), z, z, one(alpha) * self.bar.seen(t)]);
        l
    }

    /// The corner of the island in its own window while Windows moves it.
    pub fn glide_at(&self, now: Instant) -> Option<(f32, f32)> {
        let g = self.glide.as_ref().filter(|g| g.on)?;
        let (l, p) = (self.glide_look(g, now), self.spot());
        let w = self.m.w.get(now) * self.swollen(now) * p.k;
        let left = if p.pose == Pose::Left { l[CUT + 2] - w } else { l[CUT] };
        Some((left + (g.at.0 - p.x()) as f32, l[CUT + 1] + (g.at.1 - p.y()) as f32))
    }

    /// Windows moves it, and draws only what is new in it; when there is something to do again.
    pub fn glide(&mut self, now: Instant) -> Result<Due> {
        let hops = self.hop.is_some() || self.near.moving(now);
        // to its other place: nothing of it is seen there yet
        let made = self.glide_for();
        if self.glide.as_ref().is_none_or(|g| g.made != made) {
            if let Some(g) = &mut self.glide {
                g.on = false;
            }
            self.glide_make();
        }
        let big = self.big(now);
        // the effect went on since; or it is another alert now
        if let Some(g) = self.glide.as_mut().filter(|g| !g.on && theme::moving()) {
            g.fresh[0] = false;
        }
        // (one that landed closed needs none)
        if !hops && self.glide.as_ref().is_some_and(|g| !g.on || g.what != Some(big) && (g.what.is_some() || self.mode > Mode::Compact)) {
            self.glide_pictures(now, big)?;
        }
        let Some(g) = &self.glide else {
            self.dirty = true;
            return Ok(Due::Now);
        };
        let (starts, end) = (!g.on, self.glide_look(g, now + AFTER));
        let turned = starts || end.iter().zip(&g.end).any(|(a, b)| (a - b).abs() > 1e-3);
        if starts {
            // before it opens the closed one is the picture on the screen
            if self.mode > Mode::Compact {
                if let Some(g) = self.glide.as_ref().filter(|_| self.s.k == self.place.k) {
                    show(g.plates[SHUT].hwnd, &self.s, None, 255);
                }
            }
            let small = Surface::new(&self.kit, 16, 16, 1.0)?;
            small.pixels_mut().chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[0, 0, 0, 255]));
            show(self.glide.as_ref().unwrap().plates[COVER].hwnd, &small, None, 255);
        }
        if turned && self.mode <= Mode::Compact {
            self.glide_shut(now)?;
        }
        if turned {
            let g = self.glide.as_ref().unwrap();
            let (g_end, mut v) = (self.glide_look(g, now + AFTER), Vec::new());
            for i in 0..=(1.6 / STEP) as u32 {
                v.push(self.glide_look(g, now + Duration::from_secs_f32(i as f32 * STEP)));
                if v[v.len() - 1].iter().zip(&g_end).all(|(a, b)| (a - b).abs() <= 1e-4) {
                    break;
                }
            }
            *v.last_mut().unwrap() = g_end;
            g.go(&v, self.spot().pose)?;
            let g = self.glide.as_mut().unwrap();
            if starts {
                g.lag = now.elapsed();
            }
            (g.end, g.until) = (g_end, now + g.lag + Duration::from_secs_f32(v.len() as f32 * STEP) + Duration::from_millis(10));
        }
        if starts {
            self.glide_starts(now)?;
        }
        // what lights up or is another word now
        let lights = self.m.lit(now).next().is_some() || self.m.view.moving(now) || self.m.tabs.iter().flatten().any(|a| a.moving(now)) || self.party.is_some() || (big.mode == Mode::Toast && self.m.level.moving(now));
        let made = self.fx_first.as_ref().is_some_and(|f| f.is_finished());
        let lit = self.wings.as_ref().is_some_and(|v| v.lights(now));
        let g = self.glide.as_mut().unwrap();
        if self.mode > Mode::Compact && !starts && now - g.drawn >= AGAIN && (self.dirty || lights || lit || made) {
            g.fresh[0] &= !made;
            g.fresh[1] &= !(self.dirty || lights);
            // (the rings of an alert that matters are around it)
            g.fresh[2] &= self.party.is_none() || big.look == scene::Look::Note;
            if self.dirty || lit {
                g.wings = [false; 2];
            }
            (g.drawn, self.dirty) = (now, false);
            self.glide_pictures(now, big)?;
        }
        let g = self.glide.as_ref().unwrap();
        // (its end may be past while something not seen still moves)
        self.look = self.look.min(if lights || lit { g.drawn + AGAIN } else { g.until }.max(now + Duration::from_millis(8)));
        Ok(Due::Later)
    }

    /// It is seen in place of the island's own windows, which only take the mouse until the end.
    fn glide_starts(&mut self, now: Instant) -> Result<()> {
        let (there, opens) = (self.wing_spots(now, true), self.mode > Mode::Compact);
        let g = self.glide.as_mut().unwrap();
        (g.on, g.over, g.drawn) = (true, false, now);
        MOVES.store(true, Relaxed);
        unsafe {
            let _ = SetLayeredWindowAttributes(g.host, COLORREF(0), 255, LWA_ALPHA);
            let _ = SetWindowPos(g.host, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            let _ = g.dev.WaitForCommitCompletion();
        }
        if opens {
            // the mouse finds it where it will be
            let (k, r) = (self.place.k, g.open);
            self.s.at.set((0, 0));
            self.s.set_k(k);
            self.s.zoom.set((1.0, (0.0, 0.0)));
            self.s.begin();
            self.s.fill(Rect::new(r.x / k, r.y / k, r.w / k, r.h / k), 12.0, Rgba(0.0, 0.0, 0.0, 1.0))?;
            self.s.end()?;
        }
        (self.under, self.dirty) = (None, false);
        self.put(None);
        if let Some((v, at)) = self.wings.as_mut().zip(there).filter(|_| opens) {
            for (i, (at, _)) in at.into_iter().enumerate() {
                show(v.window(i), v.surface(i), Some(at), 1);
                if !self.trial.hidden && !unsafe { IsWindowVisible(v.window(i)) }.as_bool() {
                    let _ = unsafe { SetWindowPos(v.window(i), Some(self.hwnd), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) };
                }
            }
        }
        Ok(())
    }

    /// The move is over, or became one that it can't do: the next picture is the island's own again.
    pub fn glide_stops(&mut self) {
        let all = RECT { left: 0, top: 0, right: self.s.w, bottom: self.s.h };
        if let Some(g) = &mut self.glide {
            (g.on, g.over) = (false, true);
            MOVES.store(false, Relaxed);
            (self.dirty, self.reach) = (true, all);
            if let Some(v) = &mut self.wings {
                v.again();
                // they may be over another part of the screen now
                self.glass_at = None;
            }
        }
    }
    /// Closed, with no mouse near it and nowhere to go, it keeps none of its pictures.
    pub fn glide_rests(&mut self) {
        if self.mode <= Mode::Compact && self.inside.is_none() && self.hop.is_none() {
            let Some(g) = self.glide.as_mut().filter(|g| !g.on && !g.over && g.what.is_some()) else { return };
            if let Ok(none) = Surface::new(&self.kit, 1, 1, 1.0) {
                g.plates.iter().for_each(|p| show(p.hwnd, &none, None, 255));
            }
            (g.what, g.wings) = (None, [false; 2]);
        }
    }
    /// That picture is there: the moved ones go.
    pub fn glide_ends(&mut self) {
        let Some(g) = self.glide.as_mut().filter(|g| g.over && !g.on) else { return };
        g.over = false;
        unsafe {
            let _ = DwmFlush();
            let _ = ShowWindow(g.host, SW_HIDE);
        }
        self.glide_rests();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_way_is_the_curve() {
        let v: Vec<f32> = (0..=60).map(|i| 200.0 + 300.0 * bezier(QUART, i as f32 / 60.0)).collect();
        for i in 0..60 {
            let [c, l, q, t] = cubic(&v, i);
            let at = |s: f32| c + s * (l + s * (q + s * t));
            assert!((at(0.0) - v[i]).abs() < 0.01 && (at(STEP) - v[i + 1]).abs() < 0.01);
            // between two of its points it is where the curve is, to a pixel
            let half = 200.0 + 300.0 * bezier(QUART, (i as f32 + 0.5) / 60.0);
            assert!((at(STEP / 2.0) - half).abs() < 1.0, "{i}: {} {half}", at(STEP / 2.0));
        }
    }
}