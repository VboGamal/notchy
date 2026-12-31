// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! What is on the screen under the island, a third of its size: the glass is made of it
//! (nova-app glass.rs, grab_box: the same pixels as the page gets).
use windows::Win32::{
    Foundation::{HWND, RECT},
    Graphics::{Dwm::DwmFlush, Gdi::*},
    UI::WindowsAndMessaging::{GetForegroundWindow, InternalGetWindowText, SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE},
};

/// The island is out of every capture (its own recording's).
static OUT: std::sync::Mutex<bool> = std::sync::Mutex::new(false);
pub fn hide(hwnd: HWND, on: bool) {
    let mut out = OUT.lock().unwrap();
    *out = on;
    let _ = unsafe { SetWindowDisplayAffinity(hwnd, if on { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE }) };
}

/// Another of its windows is out of them too, when the island is.
pub fn join(hwnd: HWND) {
    if *OUT.lock().unwrap() {
        let _ = unsafe { SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) };
    }
}

/// What is under each area (and how big its picture is), without Notchy's own windows: they are out of
/// captures for one frame, then back at once.
pub fn behind(own: &[HWND], areas: &[(RECT, (i32, i32))], origin: (i32, i32), k: f64) -> Option<Vec<Vec<u8>>> {
    let out = OUT.lock().unwrap();
    unsafe {
        let all = |to| own.iter().for_each(|h| {
            let _ = SetWindowDisplayAffinity(*h, to);
        });
        all(WDA_EXCLUDEFROMCAPTURE);
        let _ = DwmFlush();
        let g = areas.iter().map(|(r, (cw, ch))| grab(*r, origin, k, *cw, *ch)).collect();
        if !*out {
            all(WDA_NONE);
        }
        g
    }
}

/// A strip just under (0), left (1) or right (2) of the island's window, where nothing of its own is
/// drawn: whether it changed tells that the screen did, for a fraction of what a picture for the glass
/// takes. (A browser's tabs and address change only the top, which is beside it.)
pub fn strip(r: RECT, side: usize) -> Option<Vec<u8>> {
    match side {
        0 => copy(r.left, r.bottom + 1, r.right - r.left, 4),
        1 => copy(r.left - 3, r.top, 2, r.bottom - r.top),
        _ => copy(r.right + 1, r.top, 2, r.bottom - r.top),
    }
}

/// The window in front and its title: another one, or another tab in it.
pub fn front() -> (isize, Vec<u16>) {
    unsafe {
        let h = GetForegroundWindow();
        let mut t = [0u16; 128];
        // (it asks the window nothing, so one that hangs can't hold the glass)
        let n = InternalGetWindowText(h, &mut t);
        (h.0 as isize, t[..n.max(0) as usize].to_vec())
    }
}

/// A part of the screen, BGRA.
fn copy(x: i32, y: i32, w: i32, h: i32) -> Option<Vec<u8>> {
    let mut px = vec![0u8; (w * h * 4) as usize];
    unsafe {
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(mem, bmp.into());
        let ok = BitBlt(mem, 0, 0, w, h, Some(screen), x, y, SRCCOPY).is_ok();
        let mut info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let rows = GetDIBits(mem, bmp, 0, h as u32, Some(px.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
        SelectObject(mem, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        (ok && rows != 0).then_some(px)
    }
}

fn grab(r: RECT, origin: (i32, i32), k: f64, cw: i32, ch: i32) -> Option<Vec<u8>> {
    // the first small pixel on the display's own grid
    let gx = ((r.left - origin.0) as f64 * k).round() as i32;
    let gy = ((r.top - origin.1) as f64 * k).round() as i32;
    let inv = 1.0 / k;
    let sx0 = origin.0 + (gx as f64 * inv).floor() as i32;
    let sy0 = origin.1 + (gy as f64 * inv).floor() as i32;
    let sw = ((cw as f64 + 1.0) * inv).ceil() as i32 + 2;
    let sh = ((ch as f64 + 1.0) * inv).ceil() as i32 + 2;
    let src = copy(sx0, sy0, sw, sh)?;
    // each small pixel is the display's at its own centre (bilinear)
    let px = |x: i32, y: i32, c: usize| src[((y.clamp(0, sh - 1) * sw + x.clamp(0, sw - 1)) * 4) as usize + c] as f64;
    let mut out = vec![255u8; (cw * ch * 4) as usize];
    for j in 0..ch {
        let fy = (gy + j) as f64 * inv + 0.5 * inv - 0.5 - (sy0 - origin.1) as f64;
        let (y0, ay) = (fy.floor() as i32, fy - fy.floor());
        for i in 0..cw {
            let fx = (gx + i) as f64 * inv + 0.5 * inv - 0.5 - (sx0 - origin.0) as f64;
            let (x0, ax) = (fx.floor() as i32, fx - fx.floor());
            for c in 0..3 {
                let top = px(x0, y0, c) * (1.0 - ax) + px(x0 + 1, y0, c) * ax;
                let low = px(x0, y0 + 1, c) * (1.0 - ax) + px(x0 + 1, y0 + 1, c) * ax;
                out[((j * cw + i) * 4) as usize + c] = (top * (1.0 - ay) + low * ay).round() as u8;
            }
        }
    }
    Some(out)
}
