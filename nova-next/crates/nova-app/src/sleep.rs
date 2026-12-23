//! My version: the island's page sleeps while there is nothing on it, so WebView2 (most of Nova's
//! memory) is closed. A small window drawn here stands in for the closed notch (the time, the mic /
//! camera dot, or the thin line over a browser). Anything the page would show wakes it again: the
//! cursor resting on the notch or a click (the core sends "hover"), a song playing, the volume or a
//! key changing, a notification, or the page's own next timer (a dhikr card, a prayer alert), which
//! it tells us before it sleeps. While asleep the page's events are kept (the latest of each) and
//! handed to it when it is back.
use std::{cell::RefCell, rc::Rc, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

use serde_json::{json, Value};
use windows::{
    core::{w, Result},
    Win32::{
        Foundation::*,
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::*,
        },
        System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetLocalTime},
        UI::WindowsAndMessaging::*,
    },
};
use windows_numerics::Matrix3x2;

use crate::App;

/// how long the page shows nothing before it sleeps
const IDLE: Duration = Duration::from_secs(30);
/// wake this long before the page's next timer, so it is ready when it fires
const EARLY_MS: f64 = 20_000.0;

/// Page events that only update what a sleeping page would show later: kept, they don't wake it.
const QUIET: &[&str] = &[
    "stats", "weather", "network", "prayer", "location", "calendar", "news", "plugins", "plugin-progress", "apps", "shelf", "downloads", "dl-thumb", "clipboard",
    "tasks", "features", "anchor", "backdrop", "near", "recording", "visibility", "saver", "general", "nova-dim", "update",
];

struct State {
    asleep: bool,
    waking: bool,
    waking_since: Instant,
    mode: String,
    mode_since: Instant,
    /// the page's next timer (ms since 1970), 0 for none; and whether it may sleep at all now
    next_ms: f64,
    may_sleep: bool,
    kept: Vec<(String, Value)>,
    sig: String,
    privacy: (bool, bool),
    notch: Option<Notch>,
    clock24: bool,
}

thread_local! {
    static S: RefCell<State> = RefCell::new(State {
        asleep: false, waking: false, waking_since: Instant::now(), mode: String::new(), mode_since: Instant::now(), next_ms: 0.0, may_sleep: false,
        kept: Vec::new(), sig: String::new(), privacy: (false, false), notch: None, clock24: false,
    });
}

fn now_ms() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as f64).unwrap_or(0.0)
}

/// The page's shape now ("idle", "compact", ...), its next timer and whether it may sleep (no
/// timer running, no radio). From views/sleep.js.
pub fn page_mode(v: &Value) {
    S.with(|s| {
        let mut s = s.borrow_mut();
        let mode = v.get("mode").and_then(Value::as_str).unwrap_or("").to_string();
        if mode != s.mode {
            s.mode = mode;
            s.mode_since = Instant::now();
        }
        s.next_ms = v.get("next").and_then(Value::as_f64).unwrap_or(0.0);
        s.may_sleep = v.get("may").and_then(Value::as_bool).unwrap_or(false);
    });
}

/// What in nova-sys's line makes the page show something (a HUD, a toast, the media pill).
fn media_sig(v: &Value) -> String {
    let f = |k: &str| v.get(k).map(|x| x.to_string()).unwrap_or_default();
    format!("{}|{}|{}|{}|{}|{}|{}", f("vol"), f("muted"), f("bright"), f("caps"), f("kl"), f("title"), f("ac"))
}

fn wakes(ch: &str, v: &Value, sig_changed: bool) -> bool {
    match ch {
        "media" => (v["has"] == true && v["playing"] == true) || sig_changed,
        "privacy" => v.get("mic").and_then(Value::as_array).is_some_and(|a| !a.is_empty()) || v.get("cam").and_then(Value::as_array).is_some_and(|a| !a.is_empty()),
        "hover" => v == &json!(true),
        _ => !QUIET.contains(&ch),
    }
}

thread_local! {
    static HWND_ISLAND: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
}
pub fn set_hwnd(h: HWND) {
    HWND_ISLAND.with(|c| c.set(h.0 as isize));
}

/// Every event to the island page goes through here first. True: the page sleeps, the event is
/// kept for it (and, if it must show it, the page is woken: posted, as the app is busy now).
pub fn intercept(ch: &str, v: &Value) -> bool {
    let (asleep, wake) = S.with(|s| {
        let mut s = s.borrow_mut();
        let mut sig_changed = false;
        if ch == "media" {
            let sig = media_sig(v);
            sig_changed = !s.sig.is_empty() && sig != s.sig;
            s.sig = sig;
        }
        if ch == "privacy" {
            let on = |k: &str| v.get(k).and_then(Value::as_array).is_some_and(|a| !a.is_empty());
            s.privacy = (on("mic"), on("cam"));
        }
        if !s.asleep {
            return (false, false);
        }
        // the latest of each channel, in the order they first came
        match s.kept.iter_mut().find(|(c, _)| c == ch) {
            Some(k) => k.1 = v.clone(),
            None => s.kept.push((ch.to_string(), v.clone())),
        }
        (true, wakes(ch, v, sig_changed))
    });
    if wake {
        nova_core::log::info(&format!("sleep: woken by {ch}"));
        let h = HWND_ISLAND.with(|c| c.get());
        unsafe {
            let _ = PostMessageW(Some(HWND(h as *mut _)), crate::WM_SLEEP_WAKE, WPARAM(0), LPARAM(0));
        }
    }
    asleep
}

/// Once a second: time to sleep, or to wake for the page's next timer; the notch's time.
pub fn tick(app: &Rc<RefCell<App>>) {
    let (sleep, wake) = S.with(|s| {
        let s = s.borrow();
        let soon = s.next_ms > 0.0 && s.next_ms - now_ms() < EARLY_MS + 40_000.0;
        let sleep = !s.asleep && !s.waking && s.may_sleep && s.mode == "idle" && s.mode_since.elapsed() >= IDLE && !soon;
        let wake = s.asleep && !s.waking && s.next_ms > 0.0 && now_ms() >= s.next_ms - EARLY_MS;
        (sleep, wake)
    });
    // a page made again that never said it was ready: let the next wake try again
    S.with(|s| {
        let mut s = s.borrow_mut();
        if s.waking && s.waking_since.elapsed() > Duration::from_secs(10) {
            nova_core::log::error("sleep: the page made again never got ready");
            s.waking = false;
        }
    });
    // (not while a test drives the page through devtools, unless it tests this: --test-sleep)
    let allowed = crate::arg("--devtools-port").is_none() || crate::arg("--test-sleep").is_some();
    // only the Liquid notch stuck to the top is drawn here; floating, vertical or other themes stay awake
    let fits = {
        let a = app.borrow();
        a.core.features.get()["theme"] == "liquid" && a.core.docked() && a.core.prefs.get("vertical") != Some(&json!(true))
    };
    if sleep && allowed && fits && !app.borrow().core.active() {
        go_to_sleep(app);
    } else if wake {
        nova_core::log::info("sleep: woken for the page's next timer");
        wake_up(app);
    } else {
        draw(app);
    }
}

fn go_to_sleep(app: &Rc<RefCell<App>>) {
    let Some(page) = app.borrow_mut().page.take() else { return };
    unsafe {
        let _ = page.controller.Close();
    }
    crate::clear_page_slot();
    let clock24 = app.borrow().core.features.bool("clock24");
    S.with(|s| {
        let mut s = s.borrow_mut();
        s.asleep = true;
        s.kept.clear();
        s.clock24 = clock24;
        if s.notch.is_none() {
            s.notch = Notch::new().ok();
        }
    });
    nova_core::log::info("sleep: page closed");
    draw(app);
}

/// Makes the page again; "island-ready" (ready()) hands it what came meanwhile.
pub fn wake_up(app: &Rc<RefCell<App>>) {
    let go = S.with(|s| {
        let mut s = s.borrow_mut();
        let go = s.asleep && !s.waking;
        s.waking |= go;
        if go {
            s.waking_since = Instant::now();
        }
        go
    });
    if !go {
        return;
    }
    let t = Instant::now();
    let (env, hwnd) = {
        let s = app.borrow();
        (s.env.clone(), s.core.win.hwnd)
    };
    let Some(env) = env else { return };
    let mut r = RECT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut r);
    }
    let page = nova_web::Page::create(&env, hwnd, r.right, r.bottom, Some(nova_web::Bridge::Nova), |msg| {
        if let Some(a) = crate::app() {
            crate::router::handle(&a, msg, crate::router::Src::Island);
        }
    });
    match page {
        Ok(p) => {
            let p = Rc::new(p);
            p.pin_scale(unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd) } as f64 / 96.0);
            let _ = p.on_console(|line| nova_core::log::error(&format!("[renderer] {line}")));
            crate::watch_page(&p);
            let _ = p.navigate(&format!("{}index.html", nova_web::ORIGIN));
            app.borrow_mut().page = Some(p.clone());
            crate::set_page_slot(p);
            nova_core::log::info(&format!("sleep: page made again in {} ms", t.elapsed().as_millis()));
        }
        Err(e) => {
            nova_core::log::error(&format!("sleep: page not made: {e}"));
            S.with(|s| s.borrow_mut().waking = false);
        }
    }
}

/// The page is back and listening: what came while it slept, then the notch goes.
pub fn ready(app: &Rc<RefCell<App>>) {
    let kept = S.with(|s| {
        let mut s = s.borrow_mut();
        if !s.asleep {
            return None;
        }
        s.asleep = false;
        s.waking = false;
        s.mode_since = Instant::now();
        if let Some(n) = &s.notch {
            n.hide();
        }
        Some(std::mem::take(&mut s.kept))
    });
    let Some(kept) = kept else { return };
    let send = |ch: &str, v: Value| (app.borrow().core.send)(ch, v);
    for (ch, v) in kept {
        send(&ch, v);
    }
    // the glass at once: until its first picture the open island would be see-through
    crate::capture_now(app);
}

fn draw(app: &Rc<RefCell<App>>) {
    S.with(|s| {
        let s = s.borrow();
        if !s.asleep {
            return;
        }
        let Some(n) = &s.notch else { return };
        let a = app.borrow();
        if !a.core.win.visible() {
            n.hide();
            return;
        }
        let (wx, wy) = a.core.win.pos();
        let r = a.core.island_rect;
        let line = a.core.is_line();
        n.show(wx + r.x + r.width / 2.0, wy + r.y, line, s.privacy, s.clock24);
    });
}

/// The stand-in for the closed notch: a layered window drawn with Direct2D (software, so no GPU
/// process), its time redrawn each minute.
struct Notch {
    hwnd: HWND,
    d2d: ID2D1Factory,
    fmt: IDWriteTextFormat,
    last: RefCell<String>,
}

extern "system" fn notch_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_MOUSEACTIVATE {
        return LRESULT(MA_NOACTIVATE as isize);
    }
    unsafe { DefWindowProcW(h, m, w, l) }
}

impl Notch {
    fn new() -> Result<Notch> {
        unsafe {
            let inst = GetModuleHandleW(None)?;
            let cls = WNDCLASSW { lpfnWndProc: Some(notch_proc), hInstance: HINSTANCE(inst.0), lpszClassName: w!("NovaIslandAsleep"), ..Default::default() };
            RegisterClassW(&cls);
            // clicks go through: the core sees the cursor and wakes the page
            let hwnd = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("NovaIslandAsleep"), w!(""), WS_POPUP, 0, 0, 1, 1, None, None, Some(HINSTANCE(inst.0)), None)?;
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let fmt = dw.CreateTextFormat(w!("Segoe UI Variable Display"), None, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, 13.0, w!("en-us"))?;
            fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            Ok(Notch { hwnd, d2d, fmt, last: RefCell::new(String::new()) })
        }
    }

    fn hide(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
        self.last.borrow_mut().clear();
    }

    /// `cx`, `top`: the notch's top centre on the screen (DIPs). The same sizes as style-2.css.
    fn show(&self, cx: f64, top: f64, line: bool, (mic, cam): (bool, bool), clock24: bool) {
        let t = unsafe { GetLocalTime() };
        let time = if clock24 { format!("{}:{:02}", t.wHour, t.wMinute) } else { format!("{}:{:02} {}", if t.wHour % 12 == 0 { 12 } else { t.wHour % 12 }, t.wMinute, if t.wHour < 12 { "AM" } else { "PM" }) };
        let key = format!("{cx}|{top}|{line}|{mic}|{cam}|{time}");
        if *self.last.borrow() == key {
            return;
        }
        *self.last.borrow_mut() = key;
        let d = crate::screen::nearest(cx, top + 10.0);
        let k = d.scale as f32;
        let dots = mic || cam;
        let (w, h, r) = if line { (120.0f32, 4.0f32, 2.0f32) } else { (if dots { 172.0 } else { 150.0 }, 30.0, 12.0) };
        let (pw, ph) = ((w * k).ceil() as i32, (h * k).ceil() as i32);
        let (px, py) = d.to_phys(cx - w as f64 / 2.0, top);
        let hi = rgba(140, 200, 255, 1.0); // Liquid's highlight (themes.css)
        let line_c = if cam { rgba(48, 209, 88, 1.0) } else if mic { rgba(255, 159, 10, 1.0) } else { hi };
        unsafe {
            let screen = GetDC(None);
            let mem = CreateCompatibleDC(Some(screen));
            let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: pw, biHeight: -ph, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let Ok(bmp) = CreateDIBSection(Some(mem), &bi, DIB_RGB_COLORS, &mut bits, None, 0) else {
                let _ = DeleteDC(mem);
                ReleaseDC(None, screen);
                return;
            };
            let old = SelectObject(mem, bmp.into());
            let props = D2D1_RENDER_TARGET_PROPERTIES { r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE, pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, ..Default::default() };
            if let Ok(rt) = self.d2d.CreateDCRenderTarget(&props) {
                if rt.BindDC(mem, &RECT { left: 0, top: 0, right: pw, bottom: ph }).is_ok() {
                    rt.SetDpi(96.0 * k, 96.0 * k);
                    rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
                    rt.BeginDraw();
                    rt.Clear(Some(&rgba(0, 0, 0, 0.0)));
                    rt.SetTransform(&Matrix3x2::identity());
                    let body = D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: 0.0, top: -r, right: w, bottom: h }, radiusX: r, radiusY: r };
                    if let Ok(b) = rt.CreateSolidColorBrush(&if line { line_c } else { rgba(0, 0, 0, 1.0) }, None) {
                        rt.FillRoundedRectangle(&body, &b);
                    }
                    if !line {
                        let text_r = if dots { w - 22.0 } else { w };
                        if let Ok(b) = rt.CreateSolidColorBrush(&rgba(255, 255, 255, 1.0), None) {
                            let s: Vec<u16> = time.encode_utf16().collect();
                            rt.DrawText(&s, &self.fmt, &D2D_RECT_F { left: 0.0, top: 0.0, right: text_r, bottom: h }, &b, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
                        }
                        let mut x = w - 12.0 - 7.0;
                        for (on, c) in [(cam, rgba(48, 209, 88, 1.0)), (mic, rgba(255, 159, 10, 1.0))] {
                            if on {
                                if let Ok(b) = rt.CreateSolidColorBrush(&c, None) {
                                    rt.FillEllipse(&D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: x + 3.5, Y: h / 2.0 }, radiusX: 3.5, radiusY: 3.5 }, &b);
                                }
                                x -= 11.0;
                            }
                        }
                    }
                    let _ = rt.EndDraw(None, None);
                }
            }
            let pt = POINT { x: px, y: py };
            let sz = SIZE { cx: pw, cy: ph };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            let _ = UpdateLayeredWindow(self.hwnd, Some(screen), Some(&pt), Some(&sz), Some(mem), Some(&src), COLORREF(0), Some(&blend), ULW_ALPHA);
            SelectObject(mem, old);
            let _ = DeleteObject(bmp.into());
            let _ = DeleteDC(mem);
            ReleaseDC(None, screen);
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }
}

fn rgba(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_wakes() {
        assert!(wakes("media", &json!({ "has": true, "playing": true }), false));
        assert!(!wakes("media", &json!({ "has": false }), false));
        assert!(wakes("media", &json!({ "has": false }), true)); // the volume changed
        assert!(!wakes("stats", &json!({}), false));
        assert!(wakes("reminder-now", &json!({}), false));
        assert!(!wakes("privacy", &json!({ "mic": [], "cam": [] }), false));
        assert!(wakes("privacy", &json!({ "mic": ["Zoom"], "cam": [] }), false));
        assert!(wakes("hover", &json!(true), false) && !wakes("hover", &json!(false), false));
    }

    // asleep, the page's events are kept: the latest of each, in the order they first came; awake,
    // nothing is kept and nothing is swallowed
    #[test]
    fn keeps_the_latest_of_each() {
        assert!(!intercept("stats", &json!(1)));
        S.with(|s| s.borrow_mut().asleep = true);
        assert!(intercept("stats", &json!(1)));
        assert!(intercept("hover", &json!(true)));
        assert!(intercept("stats", &json!(2)));
        assert!(intercept("hover", &json!(false)));
        let kept = S.with(|s| s.borrow().kept.clone());
        assert_eq!(kept, vec![("stats".to_string(), json!(2)), ("hover".to_string(), json!(false))]);
    }
}
