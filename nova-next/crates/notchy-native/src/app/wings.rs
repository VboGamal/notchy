//! The windows of the two pieces beside the open island: made as the mouse arrives, gone once it closed.
use super::*;
use crate::scene::wings::{self, Lit, GAP, GROWS, H, LEAST, LOW, PARTS, W, WIN};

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
}
impl Drop for Wing {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}
pub struct Wings {
    both: [Wing; 2],
    /// how wide a piece is
    w: f32,
    /// coming (1) or going (0)
    show: Anim,
    hover: [Anim; PARTS],
    press: [Anim; PARTS],
    over: Option<(bool, Option<Target>)>,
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
        let half = p.width as f32 / p.k / 2.0 - self.mid(&p).abs();
        let w = (half - OPEN.0 / 2.0 - GAP - GROWS.0).min(W);
        (w >= LEAST).then_some(w)
    }
    /// How far from the display's middle the open island is.
    fn mid(&self, p: &Place) -> f32 {
        let fr = Frame { w: OPEN.0, h: OPEN.1, ..self.frame(Instant::now(), None) };
        let a = p.anchor();
        let at = spot_in_window(&self.s, &fr, a.0, a.1);
        (p.x() - p.left + at.0) as f32 / p.k + WIN_W / 2.0 - p.width as f32 / p.k / 2.0
    }
    pub fn is_wide(&self) -> bool {
        self.wing_room().is_some()
    }

    /// Their windows, not shown yet.
    pub fn hatch(&mut self) {
        let Some(w) = self.wing_room().filter(|_| self.wings.is_none()) else { return };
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
                    let s = Surface::new(&self.kit, (WIN.0 * k).round() as i32, (WIN.1 * k).round() as i32, k)?;
                    Ok(Wing { hwnd, s, scene: Scene::new(), grow: Anim::new(0.0) })
                };
                Ok([one()?, one()?])
            }
        };
        if let Ok(both) = made() {
            let z = Anim::new(0.0);
            self.wings = Some(Wings { both, w, show: z, hover: [z; PARTS], press: [z; PARTS], over: None, down: None, drawn: false, shown: false, moving: false });
            self.glass_at = None;
        }
    }

    /// Where each piece's window belongs, in device pixels.
    pub fn wing_areas(&self) -> Vec<(HWND, RECT)> {
        let Some(v) = &self.wings else { return vec![] };
        let p = self.spot();
        let fr = Frame { w: OPEN.0, h: OPEN.1, ..self.frame(Instant::now(), None) };
        let a = p.anchor();
        let at = spot_in_window(&self.s, &fr, a.0, a.1);
        let px = |v: f32| (v * p.k).round() as i32;
        let (mid, top) = (p.x() + at.0 + px(WIN_W / 2.0), p.y() + at.1 - if p.pose == Pose::Top { 0 } else { px(LOW) });
        let off = OPEN.0 / 2.0 + GAP + v.w / 2.0;
        v.both.iter().zip([-off, off]).map(|(one, off)| {
            let left = mid + px(off - WIN.0 / 2.0);
            (one.hwnd, RECT { left, top, right: left + one.s.w, bottom: top + one.s.h })
        }).collect()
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
            Some(v) if self.active && self.mode == Mode::Open => Rect { x: r.x - GAP - v.w, w: r.w + 2.0 * (GAP + v.w), ..r },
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
        let areas = self.wing_areas();
        let fr = Frame { solid: self.recording, ..self.frame(now, None) };
        let Some(v) = &mut self.wings else { return Ok(false) };
        v.show.go(now, on as u8 as f32, if on { 0.5 } else { 0.24 }, if on { 0.05 } else { 0.0 }, if on { SPRING } else { OUT });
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
        let lights = v.hover.iter().chain(&v.press).chain(v.both.iter().map(|o| &o.grow)).any(|a| a.moving(now));
        let moving = v.show.moving(now) || lights;
        // the landing is a frame of its own
        let landed = std::mem::replace(&mut v.moving, moving) && !moving;
        v.shown = true;
        if !(moving || landed || self.dirty || !v.drawn) {
            return Ok(false);
        }
        let draw = lights || landed || self.dirty || !v.drawn;
        for (i, (one, (_, area))) in v.both.iter_mut().zip(&areas).enumerate() {
            if draw {
                let lit = Lit { grow: one.grow.get(now), hover: v.hover.map(|a| a.get(now)), press: v.press.map(|a| a.get(now)) };
                one.scene.wing(&self.scene, &self.kit, &one.s, i == 0, v.w, &fr, &self.facts, &lit)?;
            }
            // out from behind the island
            let aside = ((1.0 - show) * if i == 0 { 70.0 } else { -70.0 } * self.place.k) as i32;
            let (at, size, zero) = (POINT { x: area.left + aside, y: area.top }, SIZE { cx: one.s.w, cy: one.s.h }, POINT::default());
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: (show.clamp(0.0, 1.0) * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
            let info = UPDATELAYEREDWINDOWINFO { cbSize: std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32, pptDst: &at, psize: &size, hdcSrc: one.s.dc, pptSrc: &zero, pblend: &blend, dwFlags: ULW_ALPHA, ..Default::default() };
            unsafe {
                let _ = UpdateLayeredWindowIndirect(one.hwnd, &info);
                if !self.trial.hidden && !IsWindowVisible(one.hwnd).as_bool() {
                    let _ = SetWindowPos(one.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
                }
            }
            if let Some(dir) = self.trial.film.as_ref().filter(|_| draw && std::env::var_os("NT_PICTURES").is_some()) {
                let p = Pixels { w: one.s.w as usize, h: one.s.h as usize, px: one.s.pixels().to_vec() };
                self.kit.write_png(&format!("{dir}/wing{i}-{:07.0}.png", (now - self.start).as_secs_f32() * 1000.0), &p)?;
            }
        }
        v.drawn = true;
        Ok(moving)
    }

    /// Which piece the mouse is on, for the light and for its growing.
    fn wing_over(&mut self, now: Instant, over: Option<(bool, Option<Target>)>) {
        let Some(v) = self.wings.as_mut() else { return };
        v.over = over;
        for (i, one) in v.both.iter_mut().enumerate() {
            let on = over.is_some_and(|o| o.0 == (i == 0));
            one.grow.go(now, on as u8 as f32, if on { 0.35 } else { 0.25 }, 0.0, if on { SPRING } else { OUT });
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
        let (k, w) = (self.place.k, v.w);
        let low = if self.spot().pose == Pose::Top { 0.0 } else { LOW };
        let wheel = matches!(m.message, WM_MOUSEWHEEL | WM_MOUSEHWHEEL);
        let mut p = POINT { x: (m.lParam.0 & 0xffff) as i16 as i32, y: (m.lParam.0 >> 16 & 0xffff) as i16 as i32 };
        if wheel {
            let _ = unsafe { windows::Win32::Graphics::Gdi::ScreenToClient(m.hwnd, &mut p) };
        }
        let (x, y) = (p.x as f32 / k - (WIN.0 - w) / 2.0, p.y as f32 / k - low);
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