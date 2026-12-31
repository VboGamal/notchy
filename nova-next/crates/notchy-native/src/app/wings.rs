// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The windows of the two pieces beside the open island: made as the mouse arrives, gone once it closed.
use super::*;
use crate::scene::wings::{self, Lit, BEHIND, GAP, H, LEAST, LOW, PARTS, W, WIN};

const CLASS: windows::core::PCWSTR = w!("NotchyWings");
/// How far a wheel turns for 1%: a mouse's notch (120) is 3%.
const NOTCH: i32 = 40;

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_MOUSEACTIVATE { LRESULT(MA_NOACTIVATE as isize) } else { unsafe { DefWindowProcW(h, msg, wp, lp) } }
}

struct Wing {
    hwnd: HWND,
    s: Surface,
    /// only its glass
    scene: Scene,
    grow: Anim,
    /// what `s` has, for `Wings::out`
    still: Option<windows::Win32::Graphics::Direct2D::ID2D1Bitmap>,
}
impl Drop for Wing {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}
impl Wing {
    fn draw(&mut self, left: bool, k: f32, low: i32, w: f32, fr: &Frame, lit: &Lit, (main, kit, f): (&Scene, &Kit, &Facts)) -> Result<()> {
        self.s.set_k(k);
        self.s.at.set((self.s.w / 2 - (WIN.0 / 2.0 * k).round() as i32, low));
        self.still = None;
        self.scene.wing(main, kit, &self.s, left, w, fr, f, lit)
    }
}
pub struct Wings {
    both: [Wing; 2],
    /// how wide a piece is
    w: f32,
    /// the most they grow to: their windows were made for it
    big: f32,
    /// on the move a piece is its picture, stretched on this
    out: Option<Surface>,
    /// coming (1) or going (0)
    show: Anim,
    hover: [Anim; PARTS],
    press: [Anim; PARTS],
    over: Option<(bool, Option<Target>)>,
    /// the piece the mouse was on last: its buttons alone light up
    side: usize,
    down: Option<Target>,
    /// drawn once, and shown on the screen
    drawn: bool,
    shown: bool,
    moving: bool,
}

impl Wings {
    /// Out of the video too.
    pub fn hide(&self) {
        self.both.iter().for_each(|o| grab::join(o.hwnd));
    }
    // ---- for the moves Windows does (glide.rs) ----
    pub fn size(&self) -> (f32, i32) {
        (self.w, self.both[0].s.w)
    }
    pub fn surface(&self, i: usize) -> &Surface {
        &self.both[i].s
    }
    pub fn window(&self, i: usize) -> HWND {
        self.both[i].hwnd
    }
    pub fn grows(&self, i: usize, now: Instant) -> bool {
        self.both[i].grow.to > 0.0 || self.both[i].grow.moving(now)
    }
    pub fn shows(&self, t: Instant) -> f32 {
        self.show.get(t)
    }
    pub fn lights(&self, now: Instant) -> bool {
        self.hover.iter().chain(&self.press).any(|a| a.moving(now))
    }
    pub fn travels(&self, now: Instant) -> bool {
        self.show.moving(now) || self.both.iter().any(|o| o.grow.moving(now))
    }
    pub fn no_glass(&self) -> bool {
        self.both.iter().any(|o| o.scene.no_glass())
    }
    /// Their windows are drawn anew.
    pub fn again(&mut self) {
        (self.drawn, self.shown) = (false, true);
    }
}

/// How far a piece's middle is from the island's, for how wide that is now. `out`: 0 behind it, 1 in its place.
fn beside(island: f32, w: f32, zoom: f32, rest: f32, out: f32) -> f32 {
    (island + w * zoom) / 2.0 + gap(rest) - BEHIND * rest / OPEN_REST * (1.0 - out)
}
/// The gap goes with the open island's size.
fn gap(rest: f32) -> f32 {
    GAP * rest / OPEN_REST
}
/// How wide a piece can be with `half` of the display beside the island's middle, whichever of the three grows.
fn room(half: f32, rest: f32) -> Option<f32> {
    let big = grown(rest);
    let half = half - gap(rest);
    let w = ((half - OPEN.0 * rest / 2.0) / big).min((half - OPEN.0 * big / 2.0) / rest).min(W);
    (w >= LEAST).then_some(w)
}

/// Two fingers' move, not a mouse's whole notch; a 120 among theirs is theirs too.
// shortcut: a mouse with a finer wheel is taken for a touchpad, until raw input is read
fn fingers(delta: i32, last: &mut Option<Instant>, now: Instant) -> bool {
    let on = delta % 120 != 0 || last.is_some_and(|t| now - t < Duration::from_millis(300));
    if on {
        *last = Some(now);
    }
    on
}
/// Two fingers up are more: Windows says it the other way round unless its Settings do not.
fn upwards(delta: i32) -> i32 {
    let mut v = 0u32;
    let mut n = 4u32;
    let read = unsafe { windows::Win32::System::Registry::RegGetValueW(windows::Win32::System::Registry::HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\PrecisionTouchPad"), w!("ScrollDirection"), windows::Win32::System::Registry::RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as *mut _), Some(&mut n)) };
    if read.is_err() || v == 0 { -delta } else { delta }
}
/// Whole steps of 1% out of small moves; what is left waits for the next.
pub fn steps(left: &mut i32, delta: i32) -> f32 {
    *left += delta;
    let n = *left / NOTCH;
    *left -= n * NOTCH;
    (n as f32 / 100.0).clamp(-0.05, 0.05)
}

impl App {
    /// How wide each piece is here; None: the island is one card.
    fn wing_room(&self) -> Option<f32> {
        if !self.three || self.spot().pose.side() || self.bar_on() {
            return None;
        }
        let p = self.spot();
        // the smaller half beside the island
        let mid = p.corner().0 + self.middle(OPEN.0 * grown(self.open_zoom()));
        let wide = p.width as f32 / p.k;
        room(mid.min(wide - mid), self.open_zoom())
    }
    /// Where in its window the island's middle is when it is that wide, as spot_in_window has it.
    fn middle(&self, wide: f32) -> f32 {
        let p = self.spot();
        (p.anchor().0 - wide / 2.0).clamp(4.0, (p.win.0 - wide - 4.0).max(4.0)) + wide / 2.0
    }    pub fn is_wide(&self) -> bool {
        self.wing_room().is_some()
    }

    /// Their windows, not shown yet.
    pub fn hatch(&mut self) {
        // other sizes in Settings: other windows
        let (big, wide) = (grown(self.open_zoom()), |k: f32| (WIN.0 * k).round() as i32);
        let Some(w) = self.wing_room().filter(|w| self.wings.as_ref().is_none_or(|v| (v.big, v.w, v.both[0].s.w) != (big, *w, wide(big * self.place.k)))) else { return };
        self.wings = None;
        let made = || -> Result<[Wing; 2]> {
            unsafe {
                let inst = HINSTANCE(GetModuleHandleW(None)?.0);
                static ONCE: std::sync::Once = std::sync::Once::new();
                ONCE.call_once(|| {
                    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() });
                });
                let k = self.place.k;
                let one = || -> Result<Wing> {
                    let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_LAYERED, CLASS, w!(""), WS_POPUP, 0, 0, 1, 1, None, None, Some(inst), None)?;
                    grab::join(hwnd);
                    let s = Surface::new(&self.kit, wide(big * k), (WIN.1 * big * k).round() as i32, k)?;
                    Ok(Wing { hwnd, s, scene: Scene::new(), grow: Anim::new(0.0), still: None })
                };
                Ok([one()?, one()?])
            }
        };
        if let Ok(both) = made() {
            let z = Anim::new(0.0);
            self.wings = Some(Wings { both, w, big, out: None, show: z, hover: [z; PARTS], press: [z; PARTS], over: None, side: 0, down: None, drawn: false, shown: false, moving: false });
            self.glass_at = None;
        }
    }

    /// Where each piece's window belongs, in device pixels, and the piece's scale. `there`: once nothing moves.
    pub fn wing_spots(&self, now: Instant, there: bool) -> Option<[(POINT, f32); 2]> {
        self.wing_at(now, there).map(|a| a.map(|(x, y, z)| (POINT { x: x.round() as i32, y: y.round() as i32 }, z)))
    }
    /// The same between the pixels.
    pub fn wing_at(&self, now: Instant, there: bool) -> Option<[(f32, f32, f32); 2]> {
        let v = self.wings.as_ref()?;
        let (p, rest) = (self.spot(), self.open_zoom());
        let zoom = |a: &Anim| rest + (v.big - rest) * if there { a.to } else { a.get(now) };
        // (closed, the mouse opens it on its middle piece, which is bigger under it)
        let grow = if self.mode <= Mode::Compact && !theme::moving() { v.big } else { zoom(&self.m.grow) };
        let (out, wide) = if there { (1.0, OPEN.0 * grow) } else { (v.show.get(now), self.m.w.get(now) * self.swollen(now)) };
        let (mid, down) = (self.middle(wide), p.anchor().1);
        Some(std::array::from_fn(|i| {
            let one = &v.both[i];
            let z = zoom(&one.grow);
            let off = beside(wide, v.w, z, rest, out) * if i == 0 { -1.0 } else { 1.0 };
            let z = z * (0.9 + 0.1 * out);
            let top = if p.pose == Pose::Top { 0.0 } else { down.clamp(0.0, (p.win.1 - H * z - 6.0).max(0.0)) };
            (p.x() as f32 + (mid + off) * p.k - (one.s.w / 2) as f32, p.y() as f32 + top * p.k - self.wing_low() as f32, z)
        }))
    }
    /// How far down its window a piece starts, in device pixels: it grows and shrinks from there.
    pub fn wing_low(&self) -> i32 {
        if self.spot().pose == Pose::Top { 0 } else { (LOW * grown(self.open_zoom()) * self.place.k).round() as i32 }
    }
    /// What is behind each piece's window.
    pub fn wing_areas(&self) -> Vec<(HWND, RECT)> {
        let Some((v, at)) = self.wings.as_ref().zip(self.wing_spots(Instant::now(), true)) else { return vec![] };
        v.both.iter().zip(at).map(|(one, (p, _))| (one.hwnd, RECT { left: p.x, top: p.y, right: p.x + one.s.w, bottom: p.y + one.s.h })).collect()
    }
    pub fn wing_glass(&mut self, all: Vec<Vec<u8>>) {
        if let Some(v) = self.wings.as_mut().filter(|_| all.len() == 2) {
            // shortcut: a new picture is there at once, where the island's own fades in; fade it too if that is ever seen
            for (one, px) in v.both.iter_mut().zip(all) {
                one.scene.set_glass_of(Some(px), WIN.0 as usize, WIN.1 as usize);
            }
            v.drawn = false;
        }
    }

    /// The island with its pieces, when the mouse is anywhere on them.
    pub fn with_wings(&self, r: Rect) -> Rect {
        match &self.wings {
            Some(v) if self.active && self.mode == Mode::Open => {
                let (now, rest) = (Instant::now(), self.open_zoom());
                let by = self.place.k / self.unit(now);
                let [a, b] = [0, 1].map(|i| (rest + (v.big - rest) * v.both[i].grow.get(now)) * by);
                // one that is taller goes down from the screen's edge, and up from its bottom
                let more = (H * a.max(b) - r.h).max(0.0);
                let gap = gap(rest) * by;
                Rect { x: r.x - gap - v.w * a, y: r.y - more, w: r.w + 2.0 * gap + v.w * (a + b), h: r.h + 2.0 * more }
            }
            _ => r,
        }
    }

    /// Draws them when something changed; true while they move.
    pub fn fly(&mut self, now: Instant) -> Result<bool> {
        let open = self.mode == Mode::Open && !self.covered && !self.away;
        self.facts.wide = self.is_wide();
        if open && self.facts.wide {
            self.hatch();
        }
        let on = open && self.facts.wide;
        let fr = Frame { solid: self.recording, ..self.frame(now, None) };
        if let Some(v) = &mut self.wings {
            v.show.go(now, on as u8 as f32, if on { 0.55 } else { WINGS_BACK }, if on { 0.06 } else { 0.0 }, if on { QUART } else { BACK });
        }
        let (spots, low, rest) = (self.wing_spots(now, false), self.wing_low(), self.open_zoom());
        let gliding = self.glide.as_ref().is_some_and(|g| g.on);
        // Windows moves them, or will from this picture on
        let glides = self.may_glide(now);
        if gliding && !glides {
            self.glide_stops();
        }
        self.glides = glides;
        if glides {
            return Ok(false);
        }
        let Some((v, spots)) = self.wings.as_mut().zip(spots) else { return Ok(false) };
        let show = v.show.get(now);
        if !on && !v.show.moving(now) && show <= 0.0 {
            // kept while the mouse is there: it is about to open
            if self.inside.is_none() || !self.facts.wide || self.covered || self.away {
                self.wings = None;
            } else if std::mem::take(&mut v.shown) {
                for one in &v.both {
                    let _ = unsafe { ShowWindow(one.hwnd, SW_HIDE) };
                }
            }
            return Ok(false);
        }
        let lights = v.hover.iter().chain(&v.press).any(|a| a.moving(now));
        // (one stays in its place beside the island, which may be the one that moves)
        let moving = lights || v.show.moving(now) || v.both.iter().any(|o| o.grow.moving(now)) || self.m.w.moving(now) || self.m.grow.moving(now);
        // the landing is a frame of its own
        let landed = std::mem::replace(&mut v.moving, moving) && !moving;
        v.shown = true;
        if !(moving || landed || self.dirty || !v.drawn) {
            return Ok(false);
        }
        let again = landed || self.dirty || !v.drawn;
        for (i, (one, (at, zoom))) in v.both.iter_mut().zip(spots).enumerate() {
            // one that grows is drawn once at the end's size, and stretched until it is there
            let k = self.place.k * if one.grow.to > 0.0 || one.grow.moving(now) { v.big } else { rest };
            if again || (lights && i == v.side) || k != one.s.k {
                let lit = if i == v.side { Lit { hover: v.hover.map(|a| a.get(now)), press: v.press.map(|a| a.get(now)) } } else { Lit::default() };
                one.draw(i == 0, k, low, v.w, &fr, &lit, (&self.scene, &self.kit, &self.facts))?;
            }
            let by = near(self.place.k * zoom / k, 1.0);
            let from = if by == 1.0 { &one.s } else {
                if v.out.is_none() {
                    v.out = Some(Surface::new(&self.kit, one.s.w, one.s.h, 1.0)?);
                }
                let out = v.out.as_ref().unwrap();
                if one.still.is_none() {
                    one.still = Some(out.bitmap_of(one.s.pixels(), one.s.w as usize, one.s.h as usize)?);
                }
                let (w, h, low) = (one.s.w as f32, one.s.h as f32, low as f32);
                out.begin();
                out.image(one.still.as_ref().unwrap(), Rect::new((w - w * by) / 2.0, low - low * by, w * by, h * by), 1.0);
                out.end()?;
                out
            };
            let (size, zero) = (SIZE { cx: one.s.w, cy: one.s.h }, POINT::default());
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: ((show * 1.4).clamp(0.0, 1.0) * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
            let info = UPDATELAYEREDWINDOWINFO { cbSize: std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32, pptDst: &at, psize: &size, hdcSrc: from.dc, pptSrc: &zero, pblend: &blend, dwFlags: ULW_ALPHA, ..Default::default() };
            unsafe {
                let _ = UpdateLayeredWindowIndirect(one.hwnd, &info);
                if !self.trial.hidden && !IsWindowVisible(one.hwnd).as_bool() {
                    // it comes out from behind the island
                    let _ = SetWindowPos(one.hwnd, Some(self.hwnd), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
                }
            }
            if let Some(dir) = self.trial.film.as_ref().filter(|_| std::env::var_os("NT_PICTURES").is_some()) {
                let p = Pixels { w: one.s.w as usize, h: one.s.h as usize, px: from.pixels().to_vec() };
                self.kit.write_png(&format!("{dir}/wing{i}_{:07.0}_{}_{}_{}.png", (now - self.start).as_secs_f32() * 1000.0, at.x, at.y, blend.SourceConstantAlpha), &p)?;
            }
        }
        v.drawn = true;
        if !moving {
            v.out = None;
            v.both.iter_mut().for_each(|o| o.still = None);
        }
        Ok(moving)
    }

    /// One of them, for Windows to move.
    pub fn draw_wing(&mut self, i: usize, k: f32, now: Instant) -> Result<()> {
        let (fr, low) = (Frame { solid: self.recording, ..self.frame(now, None) }, self.wing_low());
        let Some(v) = &mut self.wings else { return Ok(()) };
        let lit = if i == v.side { Lit { hover: v.hover.map(|a| a.get(now)), press: v.press.map(|a| a.get(now)) } } else { Lit::default() };
        v.both[i].draw(i == 0, k, low, v.w, &fr, &lit, (&self.scene, &self.kit, &self.facts))
    }

    /// Which piece the mouse is on, for the light and for its growing.
    fn wing_over(&mut self, now: Instant, over: Option<(bool, Option<Target>)>) {
        let Some(v) = self.wings.as_mut() else { return };
        v.over = over;
        if let Some(side) = over.map(|o| !o.0 as usize).filter(|s| *s != v.side) {
            (v.side, v.drawn) = (side, false);
        }
        for (i, one) in v.both.iter_mut().enumerate() {
            let on = over.is_some_and(|o| o.0 == (i == 0));
            one.grow.go(now, on as u8 as f32, 0.32, 0.0, QUART);
        }
        let lit = v.down.or(over.and_then(|o| o.1)).and_then(wings::part);
        for (i, a) in v.hover.iter_mut().enumerate() {
            let on = lit == Some(i);
            a.go(now, on as u8 as f32, if on { 0.25 } else { 0.18 }, 0.0, if on { SPRING } else { OUT });
        }
    }
    /// The mouse went on without a word: the pieces are looked at with the island.
    pub fn wing_poll(&mut self, now: Instant) {
        if self.mouse.is_some() {
            return;
        }
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        let under = unsafe { WindowFromPoint(p) };
        if self.wings.as_ref().is_some_and(|v| v.over.is_some() && v.down.is_none() && v.both.iter().all(|o| o.hwnd != under)) {
            self.wing_over(now, None);
        }
    }

    pub fn is_wing(&self, h: HWND) -> bool {
        self.wings.as_ref().is_some_and(|v| v.both.iter().any(|o| o.hwnd == h))
    }
    pub fn wing_input(&mut self, m: &MSG) {
        let now = Instant::now();
        let Some(v) = &self.wings else { return };
        let left = v.both[0].hwnd == m.hwnd;
        let (w, wide, low) = (v.w, v.both[0].s.w as f32, self.wing_low());
        let k = self.place.k * self.wing_spots(now, false).map_or(1.0, |s| s[!left as usize].1);
        let wheel = matches!(m.message, WM_MOUSEWHEEL | WM_MOUSEHWHEEL);
        let mut p = POINT { x: (m.lParam.0 & 0xffff) as i16 as i32, y: (m.lParam.0 >> 16 & 0xffff) as i16 as i32 };
        if wheel {
            let _ = unsafe { windows::Win32::Graphics::Gdi::ScreenToClient(m.hwnd, &mut p) };
        }
        let (x, y) = ((p.x as f32 - wide / 2.0) / k + w / 2.0, (p.y - low) as f32 / k);
        let on = Rect::new(0.0, 0.0, w, H).has(x, y);
        let hit = wings::hit(left, w, &self.facts, x, y);
        match m.message {
            WM_MOUSEMOVE => {
                self.wing_over(now, on.then_some((left, hit)));
                if let Some(t @ (Target::Bright | Target::Volume)) = self.wings.as_ref().and_then(|v| v.down) {
                    self.set_level(now, t, wings::along(t, w, &self.facts, x));
                }
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let Some(t) = hit else { return };
                let v = self.wings.as_mut().unwrap();
                v.down = Some(t);
                // let go of beside it, it is let go of too
                unsafe { SetCapture(m.hwnd) };
                if let Some(i) = wings::part(t).filter(|i| *i < TABS) {
                    v.press[i].go(now, 1.0, 0.2, 0.0, OUT);
                    return;
                }
                self.set_level(now, t, wings::along(t, w, &self.facts, x));
            }
            WM_LBUTTONUP => {
                let v = self.wings.as_mut().unwrap();
                v.press.iter_mut().for_each(|a| a.go(now, 0.0, 0.35, 0.0, SPRING));
                let down = v.down.take();
                let _ = unsafe { ReleaseCapture() };
                // (nothing is held now: another part may be lit)
                self.wing_over(now, on.then_some((left, hit)));
                if let Some(t) = down.filter(|t| Some(*t) == hit && !matches!(t, Target::Bright | Target::Volume)) {
                    self.click(now, t);
                }
            }
            // up and down with two fingers: the light on the left piece, the sound on the right, or the bar under the mouse
            WM_MOUSEWHEEL => {
                let t = match hit {
                    Some(t @ (Target::Bright | Target::Volume)) => t,
                    _ if left && self.facts.sys.bright.is_some() => Target::Bright,
                    _ => Target::Volume,
                };
                self.turn(now, t, (m.wParam.0 >> 16) as i16 as i32);
            }
            WM_RBUTTONUP => self.menu(),
            _ => {}
        }
    }

    /// A wheel's or two fingers' move over the brightness or the volume. False: too small to change it yet.
    pub fn turn(&mut self, now: Instant, t: Target, delta: i32) -> bool {
        let delta = if fingers(delta, &mut self.turned.1, now) { upwards(delta) } else { delta };
        let step = steps(&mut self.turned.0, delta);
        if step == 0.0 {
            return false;
        }
        let was = if t == Target::Bright { self.facts.sys.bright.unwrap_or(0) as f32 / 100.0 } else { self.facts.vol };
        self.set_level(now, t, was + step);
        true
    }
    pub fn set_level(&mut self, now: Instant, t: Target, v: f32) {
        if t != Target::Bright {
            return self.set_volume(now, v);
        }
        let b = (v.clamp(0.0, 1.0) * 100.0).round() as i64;
        (self.facts.sys.bright, self.bright_due, self.dirty) = (Some(b), Some(b), true);
        self.bright_until = now + Duration::from_millis(2500);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gap_stays_and_all_of_it_fits() {
        // a small laptop's half, this one's and a big display's
        for (half, rest) in [(533.0, 0.88), (512.0, 0.88), (492.0, 0.47), (640.0, 1.144), (914.0, 1.634)] {
            let (big, w) = (grown(rest), room(half, rest).unwrap());
            for (island, piece) in [(rest, rest), (big, rest), (rest, big)] {
                let mid = beside(OPEN.0 * island, w, piece, rest, 1.0);
                assert!((mid - w * piece / 2.0 - OPEN.0 * island / 2.0 - gap(rest)).abs() < 0.01);
                assert!(mid + w * piece / 2.0 <= half + 0.01, "{rest} {half}: {mid}");
            }
            assert!(beside(OPEN.0 * rest, w, rest, rest, 0.0) < OPEN.0 * rest / 2.0 + w * rest / 2.0, "it starts behind the island");
        }
        assert_eq!(room(320.0, 0.88), None);
    }

    #[test]
    fn small_moves_add_up() {
        let mut left = 0;
        let sum: f32 = (0..24).map(|_| steps(&mut left, 5)).sum();
        assert!((sum - 0.03).abs() < 1e-6 && left == 0, "{sum} {left}");
        // a mouse's notch is 3%, as before
        assert_eq!(steps(&mut left, -120), -0.03);
    }

    #[test]
    fn a_touchpad_is_known_by_its_steps() {
        let (now, mut last) = (Instant::now(), None);
        assert!(!fingers(120, &mut last, now));
        assert!(fingers(-37, &mut last, now));
        assert!(fingers(-120, &mut last, now + Duration::from_millis(20)));
        assert!(!fingers(120, &mut last, now + Duration::from_secs(2)));
    }
}