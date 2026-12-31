// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The mini player: the current Notchy's own page (mini/index.html) around YouTube's, in a process of
//! its own that is there only while the video is. It tells where the video is on its output, a line a
//! second, and at the end whether the tab goes on ("12.5 play") or stays paused ("12.5 stop").
use std::{cell::RefCell, io::{Read, Write}, net::TcpListener, path::PathBuf, rc::Rc};

use nova_web::{Bridge, Msg, Page};
use serde_json::{json, Value};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, CoTaskMemPWSTR, NavigationStartingEventHandler, NewWindowRequestedEventHandler};
use windows::{
    core::{w, Interface, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Shell::ShellExecuteW, WindowsAndMessaging::*},
    },
};

pub const CLASS: PCWSTR = w!("NotchyNativeMini");
/// Another video takes its place: this one's tab stays paused where it got to.
pub const REPLACED: u32 = WM_APP + 1;
const FILES: &[(&str, &str)] = &[("/index.html", "text/html"), ("/mini.css", "text/css"), ("/mini.js", "text/javascript")];
const PAD: f32 = 10.0; // the clear margin around the card (its shadow)
const WIDTHS: (f32, f32) = (280.0, 960.0);
const SNAP: f32 = 60.0;
const GAP: f32 = 16.0;
const T_HOVER: usize = 1;
const T_RESIZE: usize = 2;
const BROWSERS: &[&str] = &["chrome", "msedge", "brave", "vivaldi", "opera"];

struct Win {
    page: Rc<Page>,
    dir: PathBuf,
    hovering: bool,
    /// the right corner is held; the cursor's x and the window as it began
    resize: Option<(bool, i32, RECT)>,
    time: f64,
}

thread_local! {
    static WIN: RefCell<Option<Win>> = const { RefCell::new(None) };
}

/// The browser a player's id belongs to; None for other apps, and for ids that can't go in a command.
pub fn browser(app: &str) -> Option<&'static str> {
    let ok = !app.is_empty() && app.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.!-".contains(&b));
    BROWSERS.iter().find(|p| ok && app.to_lowercase().contains(*p)).copied()
}

/// The video's id in a YouTube address.
pub fn youtube_id(url: &str) -> Option<&str> {
    ["?v=", "&v=", "youtu.be/", "/shorts/", "/live/", "/embed/"].iter().find_map(|m| {
        let id = url.split_once(m)?.1.get(..11)?;
        id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-').then_some(id)
    })
}

/// The page's own files at a local address: YouTube's player refuses a page without one. The port.
fn serve() -> std::io::Result<u16> {
    let l = TcpListener::bind("127.0.0.1:0")?;
    let port = l.local_addr()?.port();
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let mut buf = [0u8; 4096];
            let n = s.read(&mut buf).unwrap_or(0);
            let head = String::from_utf8_lossy(&buf[..n]);
            let path = head.strip_prefix("GET ").and_then(|h| h.split([' ', '?', '#']).next()).unwrap_or("");
            let file = FILES.iter().find(|(p, _)| *p == path).and_then(|(p, ty)| Some((nova_web::asset(&format!("mini{p}"))?.0, ty)));
            let _ = match file {
                Some((body, ty)) => s
                    .write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: {ty}; charset=utf-8\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes())
                    .and_then(|_| s.write_all(body)),
                None => s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
            };
        }
    });
    Ok(port)
}

fn tell(s: String) {
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{s}").and_then(|_| out.flush());
}

fn scale(h: HWND) -> f32 {
    unsafe { GetDpiForWindow(h).max(96) as f32 / 96.0 }
}

/// The window for a video `w` wide (CSS px).
fn size(w: f32, k: f32) -> (i32, i32) {
    (((w + 2.0 * PAD) * k).round() as i32, (((w * 9.0 / 16.0).round() + 2.0 * PAD) * k).round() as i32)
}

fn rect(h: HWND) -> RECT {
    let mut r = RECT::default();
    let _ = unsafe { GetWindowRect(h, &mut r) };
    r
}

fn work(r: &RECT) -> RECT {
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(MonitorFromRect(r, MONITOR_DEFAULTTONEAREST), &mut mi) };
    mi.rcWork
}

fn place(h: HWND, x: i32, y: i32, w: i32, t: i32) {
    let _ = unsafe { SetWindowPos(h, Some(HWND_TOPMOST), x, y, w, t, SWP_NOACTIVATE) };
}

fn cursor() -> POINT {
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    p
}

/// One side of the window, `len` long in `lo..hi`: to an edge it was left near, and never past it.
fn settle(at: i32, len: i32, lo: i32, hi: i32, k: f32) -> i32 {
    let [pad, snap, gap] = [PAD, SNAP, GAP].map(|v| (v * k).round() as i32);
    let mut to = at;
    if (at + pad - lo).abs() < snap {
        to = lo + gap - pad;
    }
    if (hi - (at + len - pad)).abs() < snap {
        to = hi - len - gap + pad;
    }
    to.min(hi - len + pad).max(lo - pad)
}

/// Dropped: to the edges near it, and remembered.
fn snap(h: HWND) {
    let (r, k) = (rect(h), scale(h));
    let (wa, w, t) = (work(&r), r.right - r.left, r.bottom - r.top);
    let (x, y) = (settle(r.left, w, wa.left, wa.right, k), settle(r.top, t, wa.top, wa.bottom, k));
    place(h, x, y, w, t);
    WIN.with(|v| {
        if let Some(v) = v.borrow().as_ref() {
            let _ = nova_core::settings::Store::new(v.dir.clone()).save("mini.json", &json!({ "x": x, "y": y, "w": w as f32 / k - 2.0 * PAD }));
        }
    });
}

fn hover(h: HWND) {
    let (p, r) = (cursor(), rect(h));
    let on = p.x >= r.left && p.x <= r.right && p.y >= r.top && p.y <= r.bottom;
    let page = WIN.with(|w| {
        let mut w = w.borrow_mut();
        let w = w.as_mut().filter(|w| w.hovering != on)?;
        w.hovering = on;
        Some(w.page.clone())
    });
    if let Some(p) = page {
        p.event("mini-hover", json!(on));
    }
}

/// Follows the corner, growing away from the edge the window sits against.
fn resize(h: HWND) {
    let Some((right, from, r)) = WIN.with(|w| w.borrow().as_ref().and_then(|w| w.resize)) else { return };
    let k = scale(h);
    let dx = (cursor().x - from) * if right { 1 } else { -1 };
    let (w, t) = size(((r.right - r.left + dx) as f32 / k - 2.0 * PAD).clamp(WIDTHS.0, WIDTHS.1), k);
    let wa = work(&r);
    let low = r.top + r.bottom > wa.top + wa.bottom;
    place(h, if right { r.left } else { r.right - w }, if low { r.bottom - t } else { r.top }, w, t);
}

fn end(h: HWND, go_on: bool) {
    let Some(w) = WIN.with(|w| w.borrow_mut().take()) else { return };
    tell(format!("{:.2} {}", w.time.max(0.0), if go_on { "play" } else { "stop" }));
    unsafe {
        let _ = w.page.controller.Close();
        let _ = DestroyWindow(h);
    }
}

extern "system" fn wndproc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_TIMER if wp.0 == T_HOVER => hover(h),
            WM_TIMER if wp.0 == T_RESIZE => resize(h),
            WM_EXITSIZEMOVE => snap(h),
            WM_SIZE => {
                if let Some(p) = WIN.with(|w| w.try_borrow().ok().and_then(|w| w.as_ref().map(|w| w.page.clone()))) {
                    let mut r = RECT::default();
                    let _ = GetClientRect(h, &mut r);
                    let _ = p.controller.SetBounds(r);
                }
            }
            WM_DPICHANGED => {
                let r = &*(lp.0 as *const RECT);
                place(h, r.left, r.top, r.right - r.left, r.bottom - r.top);
                return LRESULT(0);
            }
            WM_CLOSE | REPLACED => {
                end(h, m == WM_CLOSE);
                return LRESULT(0);
            }
            WM_DESTROY => PostQuitMessage(0),
            _ => {}
        }
        DefWindowProcW(h, m, wp, lp)
    }
}

/// The page's messages (mini/preload.js).
fn heard(h: HWND, channel: &str, arg: &Value) {
    match channel {
        "mini-time" | "mini-close" => {
            let t = if channel == "mini-time" { arg.as_f64() } else { arg["time"].as_f64() };
            WIN.with(|w| {
                if let (Some(w), Some(t)) = (w.borrow_mut().as_mut(), t) {
                    w.time = t;
                }
            });
            if channel == "mini-time" {
                tell(format!("{:.2}", t.unwrap_or(0.0)));
            } else {
                // after this message is done with: the page can't be closed from inside its own call
                let _ = unsafe { PostMessageW(Some(h), if arg["resume"] == true { WM_CLOSE } else { REPLACED }, WPARAM(0), LPARAM(0)) };
            }
        }
        "mini-resize-start" => {
            WIN.with(|w| w.borrow_mut().as_mut().map(|w| w.resize = Some((arg != "bl", cursor().x, rect(h)))));
            unsafe { SetTimer(Some(h), T_RESIZE, 10, None) };
        }
        "mini-resize-end" => {
            if WIN.with(|w| w.borrow_mut().as_mut().and_then(|w| w.resize.take())).is_some() {
                let _ = unsafe { KillTimer(Some(h), T_RESIZE) };
                snap(h);
            }
        }
        _ => {}
    }
}

/// A link of the player's opens in the default browser.
fn outside(url: &str) {
    if url.to_ascii_lowercase().starts_with("https://") {
        unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL) };
    }
}

fn query(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

pub fn run(id: &str, t: f64, title: &str, dir: PathBuf) -> Result<(), String> {
    let e = |e: windows::core::Error| e.to_string();
    let saved = nova_core::settings::Store::new(dir.clone()).load("mini.json").unwrap_or(Value::Null);
    let hwnd = unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let inst = HINSTANCE(GetModuleHandleW(None).map_err(e)?.0);
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst, lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).map_err(e)?, ..Default::default() });
        let (x, y) = (saved["x"].as_i64().unwrap_or(0) as i32, saved["y"].as_i64().unwrap_or(0) as i32);
        CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP, CLASS, w!("Mini Player"), WS_POPUP, x, y, 1, 1, None, None, Some(inst), None).map_err(e)?
    };
    let k = scale(hwnd);
    let (w, h) = size((saved["w"].as_f64().unwrap_or(420.0) as f32).clamp(WIDTHS.0, WIDTHS.1), k);
    // the first time: the bottom right corner
    let wa = work(&rect(hwnd));
    let r = rect(hwnd);
    let (x, y) = if saved["x"].is_number() { (r.left, r.top) } else { (wa.right - w, wa.bottom - h) };
    place(hwnd, x, y, w, h);

    let env = nova_web::environment(&crate::settings::web_folder(), crate::settings::WEB_ARGS)?;
    let page = Rc::new(Page::create(&env, hwnd, w, h, Some(Bridge::Mini), move |msg| {
        if let Msg::Send { channel, args } = msg {
            heard(hwnd, &channel, args.first().unwrap_or(&Value::Null));
        }
    })?);
    let own = format!("http://127.0.0.1:{}/", serve().map_err(|e| e.to_string())?);
    let start = format!("{own}index.html?v={id}&t={t:.2}&title={}", query(title));
    unsafe {
        // the page's bar moves the window
        if let Ok(s) = page.webview.Settings().and_then(|s| s.cast::<ICoreWebView2Settings9>()) {
            let _ = s.SetIsNonClientRegionSupportEnabled(true);
        }
        let mut token = 0;
        page.webview
            .add_NewWindowRequested(
                &NewWindowRequestedEventHandler::create(Box::new(|_, args| {
                    if let Some(args) = args {
                        let mut uri = PWSTR::null();
                        args.Uri(&mut uri)?;
                        outside(&CoTaskMemPWSTR::from(uri).to_string());
                        args.SetHandled(true)?;
                    }
                    Ok(())
                })),
                &mut token,
            )
            .map_err(e)?;
        page.webview
            .add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args {
                        let mut uri = PWSTR::null();
                        args.Uri(&mut uri)?;
                        let uri = CoTaskMemPWSTR::from(uri).to_string();
                        if !uri.starts_with(&own) {
                            args.SetCancel(true)?;
                            outside(&uri);
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )
            .map_err(e)?;
        SetTimer(Some(hwnd), T_HOVER, 120, None);
    }
    WIN.with(|v| *v.borrow_mut() = Some(Win { page: page.clone(), dir, hovering: false, resize: None, time: t }));
    snap(hwnd); // a remembered place, kept on the screen
    page.navigate(&start)?;
    drop(page);
    let mut msg = MSG::default();
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn videos_and_edges() {
        for u in ["https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=3", "https://www.youtube.com/watch?list=x&v=dQw4w9WgXcQ", "https://youtu.be/dQw4w9WgXcQ", "https://www.youtube.com/shorts/dQw4w9WgXcQ"] {
            assert_eq!(youtube_id(u), Some("dQw4w9WgXcQ"));
        }
        assert_eq!(youtube_id("https://www.youtube.com/watch?v=short"), None);
        assert_eq!((browser("Chrome"), browser("Spotify.exe"), browser("chrome x")), (Some("chrome"), None, None));
        // near an edge: 16 px from it, the clear margin outside; far from both: left alone; outside: brought back
        assert_eq!(settle(1500, 440, 0, 1920, 1.0), 1920 - 440 - 16 + 10);
        assert_eq!(settle(600, 440, 0, 1920, 1.0), 600);
        assert_eq!(settle(5000, 440, 0, 1920, 1.0), 1920 - 440 + 10);
    }
}
