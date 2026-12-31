// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! What to record: the screen goes dark but for one part, and a bar under it has the whole screen,
//! the sound, the microphone and the start. Part of the recorder's own process.
use std::sync::atomic::{AtomicBool, Ordering};

use windows::{
    core::{w, Result},
    Win32::{
        Foundation::*,
        Graphics::{Dwm::DwmFlush, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

use crate::{paint::*, record::fit};

pub struct Choice {
    /// in the screen's own pixels
    pub part: RECT,
    pub sound: bool,
    pub mic: bool,
}

const MINT: Rgba = Rgba(126.0, 240.0, 200.0, 1.0);
const RED: Rgba = Rgba(255.0, 69.0, 58.0, 1.0);
const WHITE: Rgba = Rgba(255.0, 255.0, 255.0, 1.0);
const DARK: Rgba = Rgba(0.0, 0.0, 0.0, 1.0);
const BAR: f32 = 44.0;
/// how near an edge is held, device px
const NEAR: i32 = 10;

/// Which sides of the part move with the cursor: left, top, right, bottom. All: the part itself.
type Sides = [bool; 4];

/// The sides under the cursor; None outside the part.
fn held(p: RECT, x: i32, y: i32) -> Option<Sides> {
    let near = |v: i32, at: i32| (v - at).abs() <= NEAR;
    if x < p.left - NEAR || x > p.right + NEAR || y < p.top - NEAR || y > p.bottom + NEAR {
        return None;
    }
    let s = [near(x, p.left), near(y, p.top), near(x, p.right), near(y, p.bottom)];
    Some(if s == [false; 4] { [true; 4] } else { s })
}

/// The part after its held sides moved, on a screen `w` x `h`.
fn pull(p: RECT, s: Sides, (dx, dy): (i32, i32), (w, h): (i32, i32)) -> RECT {
    if s == [true; 4] {
        let (dx, dy) = (dx.clamp(-p.left, w - p.right), dy.clamp(-p.top, h - p.bottom));
        return RECT { left: p.left + dx, top: p.top + dy, right: p.right + dx, bottom: p.bottom + dy };
    }
    let go = |on: bool, v: i32, d: i32, most: i32| if on { (v + d).clamp(0, most) } else { v };
    let (l, t, r, b) = (go(s[0], p.left, dx, w), go(s[1], p.top, dy, h), go(s[2], p.right, dx, w), go(s[3], p.bottom, dy, h));
    // past the other side it is turned over
    RECT { left: l.min(r), top: t.min(b), right: l.max(r), bottom: t.max(b) }
}

struct Area {
    hwnd: HWND,
    kit: Kit,
    s: Surface,
    part: RECT,
    sound: bool,
    mic: bool,
    /// the button under the cursor
    over: Option<usize>,
    /// what is dragged: its sides, where from, and the part as it was
    hold: Option<(Sides, (i32, i32), RECT)>,
}

impl Area {
    fn size(&self) -> (i32, i32) {
        (self.s.w, self.s.h)
    }
    fn whole(&self) -> bool {
        self.part == RECT { left: 0, top: 0, right: self.s.w, bottom: self.s.h }
    }
    fn words(&self) -> [&'static str; 4] {
        ["Full screen", if self.sound { "Sound on" } else { "Sound off" }, if self.mic { "Mic on" } else { "Mic off" }, "Record"]
    }
    /// The bar, and its buttons, CSS px.
    fn bar(&self) -> (Rect, [Rect; 4]) {
        // each as wide as its longest words, so nothing moves at a click
        let wide = ["Full screen", "Sound off", "Mic off", "Record"].map(|t| self.kit.measure(t, FACE) + 24.0);
        let w = wide.iter().sum::<f32>() + 3.0 * 8.0 + 14.0;
        let b = Rect::new((self.s.w as f32 / self.s.k - w) / 2.0, self.s.h as f32 / self.s.k - 64.0 - BAR, w, BAR);
        let mut x = b.x + 7.0;
        (b, wide.map(|w| {
            let r = Rect::new(x, b.y + 7.0, w, BAR - 14.0);
            x += w + 8.0;
            r
        }))
    }
    fn button(&self, x: i32, y: i32) -> Option<usize> {
        let (x, y) = (x as f32 / self.s.k, y as f32 / self.s.k);
        let (bar, all) = self.bar();
        // between them is the bar's too: nothing happens there
        all.iter().position(|r| r.has(x, y)).or(bar.has(x, y).then_some(usize::MAX))
    }

    fn draw(&self) -> Result<()> {
        let (s, kit, k) = (&self.s, &self.kit, self.s.k);
        let (w, h) = (s.w as f32 / k, s.h as f32 / k);
        let p = Rect::new(self.part.left as f32 / k, self.part.top as f32 / k, (self.part.right - self.part.left) as f32 / k, (self.part.bottom - self.part.top) as f32 / k);
        s.begin();
        let dim = DARK.alpha(0.6);
        for r in [Rect::new(0.0, 0.0, w, p.y), Rect::new(0.0, p.y + p.h, w, h - p.y - p.h), Rect::new(0.0, p.y, p.x, p.h), Rect::new(p.x + p.w, p.y, w - p.x - p.w, p.h)] {
            s.fill(r, 0.0, dim)?;
        }
        // a window's clear parts let the mouse through: almost clear
        s.fill(p, 0.0, DARK.alpha(0.01))?;
        s.ring(kit, p.inset(-1.0), 3.0, p.inset(1.0), 1.0, MINT)?;
        for (x, y) in [(p.x, p.y), (p.x + p.w, p.y), (p.x, p.y + p.h), (p.x + p.w, p.y + p.h)] {
            s.fill(Rect::new(x - 7.0, y - 7.0, 14.0, 14.0), 7.0, MINT)?;
            s.fill(Rect::new(x - 5.0, y - 5.0, 10.0, 10.0), 5.0, WHITE)?;
        }
        let said = format!("{} × {}", self.part.right - self.part.left, self.part.bottom - self.part.top);
        let tw = kit.measure(&said, FACE);
        let b = s.snap_rect(Rect::new(p.x + (p.w - tw) / 2.0 - 10.0, p.y + 10.0, tw + 20.0, 27.0));
        s.fill(b, 7.0, DARK.alpha(0.7))?;
        s.text(kit, &said, FACE, b.x + 10.0, b.y + (b.h - kit.line(FACE)) / 2.0, 0.0, 1000.0, false, WHITE)?;

        let (bar, all) = self.bar();
        s.shadow(kit, bar, BAR / 2.0, false, Shadow { y: 7.0, blur: 16.0, spread: 0.0, color: DARK.alpha(0.45) })?;
        s.fill(bar, BAR / 2.0, Rgba(21.0, 22.0, 30.0, 0.95))?;
        s.ring(kit, bar, BAR / 2.0, bar.inset(1.0), BAR / 2.0 - 1.0, WHITE.alpha(0.17))?;
        let on = [true, self.sound, self.mic, true];
        for (i, (r, t)) in all.into_iter().zip(self.words()).enumerate() {
            let c = if i == 3 { RED } else { WHITE.alpha(if on[i] { 0.16 } else { 0.0 } + if self.over == Some(i) { 0.08 } else { 0.0 }) };
            s.fill(r, r.h / 2.0, c)?;
            let ink = if on[i] { WHITE } else { WHITE.alpha(0.72) };
            s.text(kit, t, FACE, r.x + (r.w - kit.measure(t, FACE)) / 2.0, r.y + (r.h - kit.line(FACE)) / 2.0, 0.0, 1000.0, false, ink)?;
        }
        s.end()
    }

    fn show(&self, screen: RECT) -> Result<()> {
        self.draw()?;
        let (at, size, zero) = (POINT { x: screen.left, y: screen.top }, SIZE { cx: self.s.w, cy: self.s.h }, POINT::default());
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
        unsafe { UpdateLayeredWindow(self.hwnd, None, Some(&at), Some(&size), Some(self.s.dc), Some(&zero), COLORREF(0), Some(&blend), ULW_ALPHA) }
    }

    fn cursor(&self, x: i32, y: i32) {
        let sides = self.hold.map(|h| h.0).or_else(|| held(self.part, x, y));
        let id = match sides {
            _ if self.over.is_some_and(|i| i < 4) => IDC_HAND,
            _ if self.over.is_some() => IDC_ARROW,
            Some(s) if s == [true; 4] && !self.whole() => IDC_SIZEALL,
            Some(s @ [l, t, r, b]) if s != [true; 4] && (l || r) && (t || b) => if l == t { IDC_SIZENWSE } else { IDC_SIZENESW },
            Some([true, false, false, false] | [false, false, true, false]) => IDC_SIZEWE,
            Some([false, true, false, false] | [false, false, false, true]) => IDC_SIZENS,
            _ => IDC_CROSS,
        };
        unsafe {
            SetCursor(LoadCursorW(None, id).ok());
        }
    }
}
const FACE: Font = font(14.5, 600);

unsafe extern "system" fn wndproc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // sent, not posted: closing it and another window taking the mouse
    if msg == WM_CLOSE {
        PostQuitMessage(0);
        return LRESULT(0);
    }
    DefWindowProcW(h, msg, wp, lp)
}

/// None: left without recording.
pub fn choose(stop: &AtomicBool) -> Result<Option<Choice>> {
    unsafe {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let m = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(m, &mut info).ok()?;
        let screen = info.rcMonitor;
        let (mut dx, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let (k, w, h) = (dx as f32 / 96.0, screen.right - screen.left, screen.bottom - screen.top);

        let before = GetForegroundWindow();
        let inst = HINSTANCE(GetModuleHandleW(None)?.0);
        let class = w!("NotchyRecord");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst, lpszClassName: class, ..Default::default() });
        let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED, class, w!("Record the screen"), WS_POPUP, screen.left, screen.top, w, h, None, None, Some(inst), None)?;
        let kit = Kit::new(k)?;
        let s = Surface::new(&kit, w, h, k)?;
        let mut a = Area { hwnd, kit, s, part: RECT { left: w / 6, top: h / 6, right: w - w / 6, bottom: h - h / 6 }, sound: true, mic: false, over: None, hold: None };
        a.show(screen)?;
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let chosen = a.run(screen, stop)?;
        let _ = DestroyWindow(hwnd);
        // the keyboard back to what had it, and the bar off the screen before the first picture
        let _ = SetForegroundWindow(before);
        let _ = DwmFlush();
        let _ = DwmFlush();
        Ok(chosen.then(|| Choice { part: RECT { left: a.part.left + screen.left, top: a.part.top + screen.top, right: a.part.right + screen.left, bottom: a.part.bottom + screen.top }, sound: a.sound, mic: a.mic }))
    }
}

impl Area {
    /// Until Record (true), or Esc.
    unsafe fn run(&mut self, screen: RECT, stop: &AtomicBool) -> Result<bool> {
        let mut msg = MSG::default();
        let mut dirty = false;
        while !stop.load(Ordering::Relaxed) && GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            loop {
                if let Some(done) = self.input(&msg, &mut dirty) {
                    return Ok(done);
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
                if !PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    break;
                }
            }
            if std::mem::take(&mut dirty) {
                self.show(screen)?;
                let _ = DwmFlush();
            }
        }
        Ok(false)
    }

    /// Some: it is over, and whether to record.
    unsafe fn input(&mut self, m: &MSG, dirty: &mut bool) -> Option<bool> {
        let (x, y) = ((m.lParam.0 & 0xffff) as i16 as i32, (m.lParam.0 >> 16 & 0xffff) as i16 as i32);
        match m.message {
            WM_QUIT => return Some(false),
            WM_KEYDOWN if m.wParam.0 == VK_ESCAPE.0 as usize => return Some(false),
            WM_KEYDOWN if m.wParam.0 == VK_RETURN.0 as usize => return Some(true),
            WM_MOUSEMOVE => {
                if let Some((sides, from, was)) = self.hold {
                    self.part = pull(was, sides, (x - from.0, y - from.1), self.size());
                    *dirty = true;
                } else {
                    let over = self.button(x, y);
                    *dirty |= over != self.over;
                    self.over = over;
                }
                self.cursor(x, y);
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => match self.button(x, y) {
                Some(3) => return Some(true),
                Some(i) => {
                    match i {
                        0 => self.part = RECT { left: 0, top: 0, right: self.s.w, bottom: self.s.h },
                        1 => self.sound = !self.sound,
                        2 => self.mic = !self.mic,
                        _ => {}
                    }
                    *dirty = true;
                }
                None => {
                    SetCapture(self.hwnd);
                    // a new part from here, unless this one is held
                    self.hold = Some(match held(self.part, x, y).filter(|s| *s != [true; 4] || !self.whole()) {
                        Some(s) => (s, (x, y), self.part),
                        None => ([false, false, true, true], (x, y), RECT { left: x, top: y, right: x, bottom: y }),
                    });
                }
            },
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                if let Some((sides, from, was)) = self.hold.take() {
                    // where it was let go: a quick hand's last move may not have come
                    self.part = pull(was, sides, (x - from.0, y - from.1), self.size());
                    let all = RECT { left: 0, top: 0, right: self.s.w, bottom: self.s.h };
                    // too small to record (a click): as it was, or the middle of the screen
                    if fit(self.part, all).is_none() {
                        self.part = fit(was, all).unwrap_or(RECT { left: self.s.w / 6, top: self.s.h / 6, right: self.s.w - self.s.w / 6, bottom: self.s.h - self.s.h / 6 });
                    }
                    *dirty = true;
                }
            }
            _ => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_part_moves_and_grows_within_the_screen() {
        let r = |left, top, right, bottom| RECT { left, top, right, bottom };
        let (p, size) = (r(100, 100, 500, 400), (1920, 1080));
        assert_eq!((held(p, 300, 250), held(p, 60, 250)), (Some([true; 4]), None));
        assert_eq!((held(p, 103, 396), held(p, 505, 250)), (Some([true, false, false, true]), Some([false, false, true, false])));
        assert_eq!(pull(p, [true; 4], (-300, 2000), size), r(0, 780, 400, 1080));
        assert_eq!(pull(p, [false, false, true, true], (5000, -50), size), r(100, 100, 1920, 350));
        // over the other side
        assert_eq!(pull(p, [true, false, false, false], (600, 9), size), r(500, 100, 700, 400));
    }
}
