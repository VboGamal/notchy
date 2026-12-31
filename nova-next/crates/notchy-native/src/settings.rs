// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! Settings: the current Notchy's own page, unchanged, in a process of its own that is there only
//! while the window is open. So the island never holds a browser, and closing gives it all back.
use std::{cell::RefCell, path::PathBuf, rc::Rc, sync::{mpsc::{channel, Sender}, Arc, Mutex}};

use nova_core::{features::Features, settings::Store};
use nova_render::desktop;
use nova_services::{calendar::service::Calendar, ctx::Ctx, system::System};
use nova_web::{Bridge, Msg, Page};
use serde_json::{json, Value};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows::{
    core::{w, Interface, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{Com::CoTaskMemFree, LibraryLoader::GetModuleHandleW},
        UI::{HiDpi::*, Shell::ShellExecuteW, WindowsAndMessaging::*},
    },
};

use crate::{matches::{self, Follow}, names};

pub const CLASS: PCWSTR = w!("NotchyNativeSettings");
/// To the island: 0 read the settings again, 1 show a reminder now, 2 show it, 3 hide it, 4 back to its own place, 5 on the side, 6 off it, 7 the widgets changed.
pub const TELL: u32 = WM_APP + 4;
const ANSWER: u32 = WM_APP + 1;
/// From the island: a widget was taken off with its own menu.
pub const WIDGETS: u32 = WM_APP + 2;
/// An answer that no question waits for: the calendar's news.
const CALENDAR: u64 = u64::MAX;
/// And what a press on "Check now" found.
const CHECKED: u64 = u64::MAX - 1;
/// The switches the island follows; the page's others are left out until it does.
const CAN: &str = "['browserLine','lineAlways','barClear','hideFullscreen','mediaPill','trackPeek','netToasts','slowNetToast','smartClipboard','prayerAlerts','updateCheck','aiStatus','gameStats','asrHanafi','reminders','remindAyah','remindDhikr','remindDua','quietHours','hudVolume','hudBrightness','battery','kbdToast','capsToast','screenshotToast','privacyDots','clipboardHistory','appNotify','notifyCount','notifyTab','slideStats','slidePrayer','theme','closedTheme','adhanSound','meetings','autoLocation']";

thread_local! {
    static PAGE: RefCell<Option<Rc<Page>>> = const { RefCell::new(None) };
}

struct Settings {
    hwnd: HWND,
    island: HWND,
    dir: PathBuf,
    features: Features,
    place: Arc<System>,
    calendar: Arc<Calendar>,
    later: Sender<(u64, Value)>,
}

impl Settings {
    fn tell(&self, what: usize) {
        unsafe {
            let _ = PostMessageW(Some(self.island), TELL, WPARAM(what), LPARAM(0));
        }
    }
    fn changed(&self) {
        self.tell(0);
        say("features", self.features.get());
    }
    /// Answers the page when `f` is done, on a thread of its own.
    fn later(&self, id: Option<u64>, f: impl FnOnce() -> Value + Send + 'static) {
        let (later, hwnd) = (self.later.clone(), self.hwnd.0 as isize);
        std::thread::spawn(move || {
            let _ = later.send((id.unwrap_or(0), f()));
            let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), ANSWER, WPARAM(0), LPARAM(0)) };
        });
    }
    /// The page's messages (prefs/preload.js); None when the answer comes later.
    fn handle(&mut self, channel: &str, args: &[Value], id: Option<u64>) -> Option<Value> {
        let arg = args.first().cloned().unwrap_or(Value::Null);
        match channel {
            "features-get" => return Some(self.features.get()),
            "features-set" => {
                // the island writes there too (the bell on its Prayer tab): never over what it changed
                self.features = Features::load(Store::new(self.dir.clone()));
                if self.features.set(&arg) {
                    self.changed();
                }
            }
            "features-reset" => {
                self.features.reset();
                self.changed();
            }
            "general-get" => return Some(json!({ "shown": true, "vertical": Store::new(self.dir.clone()).load("place.json").is_some_and(|p| p["side"].is_string()), "startWithWindows": crate::startup::on(), "version": env!("CARGO_PKG_VERSION"), "store": crate::startup::store(), "battery": -1, "saver": false })),
            "general-set" => {
                let on = args.get(1).is_some_and(|v| v == true);
                match arg.as_str() {
                    Some("startWithWindows") => crate::startup::set(on),
                    Some("shown") => self.tell(if on { 2 } else { 3 }),
                    Some("vertical") => self.tell(if on { 5 } else { 6 }),
                    Some("resetPosition") => self.tell(4),
                    _ => {}
                }
            }
            "prefs-window" => unsafe {
                if arg == "close" {
                    let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                } else if arg == "minimize" {
                    let _ = ShowWindow(self.hwnd, SW_MINIMIZE);
                }
            },
            "cal-get" => return Some(self.calendar.snapshot()),
            "cal-set" => {
                let v = self.calendar.set_url(arg.as_str().unwrap_or(""));
                self.tell(0);
                return Some(v);
            }
            "widgets-get" => {
                let mut v = desktop::panel(&self.dir);
                v["previews"] = desktop::previews(&self.dir);
                return Some(v);
            }
            "widgets-do" => {
                desktop::apply(&self.dir, &arg);
                self.tell(7);
                return Some(desktop::panel(&self.dir));
            }
            "adhan-get" => return Some(crate::adhan::info()),
            "adhan-pick" => {
                let fajr = arg == "fajr";
                let title = if fajr { "Choose the Fajr adhan" } else { "Choose the adhan" };
                return Some(match crate::files::pick(Some(self.hwnd), title, false, Some(("Audio", "*.mp3;*.m4a;*.ogg;*.opus;*.wav;*.aac"))) {
                    Some(p) => crate::adhan::set_file(fajr, &p),
                    None => json!({ "cancel": true }),
                });
            }
            "adhan-reset" => {
                crate::adhan::reset(arg == "fajr");
                return Some(crate::adhan::info());
            }
            "reminder-preview" => self.tell(1),
            "update-check" => self.later(Some(CHECKED), || match crate::update::check(crate::update::FEED) {
                Ok(Some(r)) => json!({ "state": "ready", "version": r.version }),
                Ok(None) => json!({ "state": "latest", "version": crate::update::VERSION }),
                Err(()) => json!({ "state": "failed" }),
            }),
            // the island does it: it is the one to be replaced
            "update-now" => self.tell(9),
            "bridge-status" => return Some(json!({ "state": "ok", "detail": "", "engine": "built-in" })),
            "loc-get" => return Some(self.place.location_info()),
            "loc-set" => {
                self.place.set_location(&arg);
                say("location", self.place.location_info());
                self.tell(0);
            }
            "loc-search" => {
                let place = self.place.clone();
                self.later(id, move || place.search_city(arg.as_str().unwrap_or("")).unwrap_or(Value::Null));
                return None;
            }
            "matches-get" => return Some(Follow::load(&Store::new(self.dir.clone())).page()),
            "matches-set" => {
                let store = Store::new(self.dir.clone());
                let f = Follow::load(&store).with(&arg);
                f.save(&store);
                self.tell(0);
                return Some(f.page());
            }
            "team-search" => {
                self.later(id, move || json!(matches::search(arg.as_str().unwrap_or(""))));
                return None;
            }
            // the page may only show pictures it is handed
            "match-pictures" => {
                self.later(id, move || {
                    let ids: Vec<String> = arg["ids"].as_array().into_iter().flatten().filter_map(|v| Some(v.as_str()?.into())).take(20).collect();
                    let l = matches::pictures(arg["leagues"] == true, &ids);
                    l.into_iter().map(|(id, b)| (id, json!(format!("data:image/png;base64,{}", nova_sys::media::base64(&b))))).collect::<serde_json::Map<_, _>>().into()
                });
                return None;
            }
            // the Store's package only: how each look shows two teams, for the page to choose from
            "team-names" => {
                if !cfg!(feature = "store") {
                    return Some(Value::Null);
                }
                self.later(id, || json!(names::LOOKS.map(|l| {
                    let of = |name: &str, c| {
                        let (side, px) = names::draw(l, name, c, 90.0);
                        json!({ "name": name, "side": side, "px": nova_sys::media::base64(&names::for_page(&px)) })
                    };
                    json!([l, [of("BAR", [[43.0, 79.0, 163.0], [178.0, 34.0, 68.0]]), of("RMA", [[242.0, 242.0, 246.0], [200.0, 176.0, 98.0]])]])
                })));
                return None;
            }
            "feedback-send" => {
                let dir = self.dir.clone();
                self.later(id, move || json!(crate::feedback::send(&dir, &arg)));
                return None;
            }
            "update-state" => return Some(json!({ "ready": null })),
            "plugins-list" => return Some(json!({ "plugins": [], "error": "" })),
            "dl-folders" => return Some(json!([])),
            _ => {}
        }
        Some(Value::Null)
    }
}

fn say(channel: &str, v: Value) {
    if let Some(p) = PAGE.with(|p| p.borrow().clone()) {
        p.event(channel, v);
    }
}

fn scale(h: HWND) -> f32 {
    unsafe { GetDpiForWindow(h).max(96) as f32 / 96.0 }
}

unsafe extern "system" fn wndproc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        // no system frame: the page draws its own title bar, the window keeps its resize edges
        WM_NCCALCSIZE if wp.0 != 0 => {
            if IsZoomed(h).as_bool() {
                let r = &mut (*(lp.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0];
                let b = GetSystemMetrics(SM_CXSIZEFRAME) + GetSystemMetrics(SM_CXPADDEDBORDER);
                *r = RECT { left: r.left + b, top: r.top + b, right: r.right - b, bottom: r.bottom - b };
            }
            return LRESULT(0);
        }
        WM_NCHITTEST => {
            let (x, y) = ((lp.0 & 0xffff) as i16 as i32, (lp.0 >> 16 & 0xffff) as i16 as i32);
            let mut r = RECT::default();
            let _ = GetWindowRect(h, &mut r);
            let e = (6.0 * scale(h)) as i32;
            let col = if x < r.left + e { 0 } else if x >= r.right - e { 2 } else { 1 };
            let row = if y < r.top + e { 0 } else if y >= r.bottom - e { 2 } else { 1 };
            return LRESULT([[HTTOPLEFT, HTTOP, HTTOPRIGHT], [HTLEFT, HTCLIENT, HTRIGHT], [HTBOTTOMLEFT, HTBOTTOM, HTBOTTOMRIGHT]][row][col] as isize);
        }
        WM_GETMINMAXINFO => {
            let k = scale(h);
            (*(lp.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: (640.0 * k) as i32, y: (480.0 * k) as i32 };
            return LRESULT(0);
        }
        WM_SIZE => {
            if let Some(p) = PAGE.with(|p| p.borrow().clone()) {
                let mut r = RECT::default();
                let _ = GetClientRect(h, &mut r);
                let _ = p.controller.SetBounds(r);
            }
        }
        WM_DPICHANGED => {
            let r = &*(lp.0 as *const RECT);
            let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            return LRESULT(0);
        }
        WIDGETS => {
            say("widgets", desktop::panel(&crate::data_dir()));
            return LRESULT(0);
        }
        WM_DESTROY => {
            if let Some(p) = PAGE.with(|p| p.borrow_mut().take()) {
                let _ = p.controller.Close();
            }
            PostQuitMessage(0);
        }
        _ => {}
    }
    DefWindowProcW(h, m, wp, lp)
}

/// Settings and the mini player share one browser profile, so both ask for it the same way.
/// HardwareMediaKeyHandling off: the mini player isn't a song playing in Windows.
pub const WEB_ARGS: &str = "--autoplay-policy=no-user-gesture-required --disable-features=HardwareMediaKeyHandling";
pub fn web_folder() -> String {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join(crate::app::folder()).join("EBWebView").to_string_lossy().into()
}

/// The page needs WebView2, which every Windows 11 has and some Windows 10 don't: says so, and opens
/// Microsoft's download of it if asked to.
fn has_webview() -> bool {
    let mut v = PWSTR::null();
    unsafe {
        if GetAvailableCoreWebView2BrowserVersionString(PCWSTR::null(), &mut v).is_ok() && !v.is_null() {
            CoTaskMemFree(Some(v.0 as *const _));
            return true;
        }
        let ask = w!("Settings needs Microsoft Edge WebView2 Runtime, which this computer doesn't have. It is free, from Microsoft.\n\nDownload it now? Then open Settings again.");
        if MessageBoxW(None, ask, w!("Notchy"), MB_YESNO | MB_ICONINFORMATION | MB_SETFOREGROUND) == IDYES {
            ShellExecuteW(None, w!("open"), w!("https://go.microsoft.com/fwlink/p/?LinkId=2124703"), None, None, SW_SHOWNORMAL);
        }
    }
    false
}

pub fn run(island: isize, dir: PathBuf) -> Result<(), String> {
    // a test run: nothing on the screen
    let away = std::env::var_os("NT_PICTURES").is_some();
    if !away && !has_webview() {
        return Ok(());
    }
    let e = |e: windows::core::Error| e.to_string();
    let hwnd = unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let inst = HINSTANCE(GetModuleHandleW(None).map_err(e)?.0);
        // #0f0f15 until the page paints
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst, lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).map_err(e)?, hbrBackground: CreateSolidBrush(COLORREF(0x00150f0f)), ..Default::default() });
        let mut work = RECT::default();
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut work as *mut _ as *mut _), Default::default());
        let k = GetDpiForSystem() as f32 / 96.0;
        let (w, h) = (((940.0 * k) as i32).min(work.right - work.left), ((680.0 * k) as i32).min(work.bottom - work.top));
        CreateWindowExW(WINDOW_EX_STYLE(0), CLASS, w!("Notchy Settings"), WS_POPUP | WS_THICKFRAME | WS_MINIMIZEBOX | WS_SYSMENU | WS_CAPTION, if away { -4000 } else { (work.left + work.right - w) / 2 }, (work.top + work.bottom - h) / 2, w, h, None, None, Some(inst), None).map_err(e)?
    };
    let _ = crate::FOLDER.set(dir.clone());
    crate::adhan::apply();
    let store = Store::new(dir.clone());
    let features = Features::load(store);
    let lang = if features.get()["prefsLang"] == "ar" { "?lang=ar" } else { "" };
    let (later, answers) = channel();
    let ctx = Ctx { emit: Arc::new(|_, _| {}), dir: dir.clone(), features: Arc::new(Mutex::new(features.get())) };
    let calendar = Calendar::new(ctx.clone());
    let (news, to) = (later.clone(), hwnd.0 as isize);
    calendar.on_change(move |v| {
        // with no link there is nothing to say
        if v["updated"] != 0 || v["error"] != "" {
            let _ = news.send((CALENDAR, v));
            let _ = unsafe { PostMessageW(Some(HWND(to as *mut _)), ANSWER, WPARAM(0), LPARAM(0)) };
        }
    });
    calendar.start();
    let mut me = Settings { hwnd, island: HWND(island as *mut _), dir, features, place: System::new(ctx), calendar, later };

    let env = nova_web::environment(&web_folder(), WEB_ARGS)?;
    let mut r = RECT::default();
    unsafe {
        let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        let _ = GetClientRect(hwnd, &mut r);
    }
    let page = Rc::new(Page::create(&env, hwnd, r.right, r.bottom, Some(Bridge::Prefs), move |msg| {
        let (channel, args, id) = match msg {
            Msg::Send { channel, args } => (channel, args, None),
            Msg::Invoke { id, channel, args } => (channel, args, Some(id)),
        };
        if let (Some(v), Some(id), Some(p)) = (me.handle(&channel, &args, id), id, PAGE.with(|p| p.borrow().clone())) {
            p.resolve(id, v);
        }
    })?);
    page.set_background(0x0f, 0x0f, 0x15, 255)?;
    unsafe {
        // the page's title bar moves the window
        if let Ok(s) = page.webview.Settings().and_then(|s| s.cast::<ICoreWebView2Settings9>()) {
            let _ = s.SetIsNonClientRegionSupportEnabled(true);
        }
        page.webview.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(include_str!("settings.js").replace("CAN)", &format!("{CAN})"))), None).map_err(e)?;
    }
    PAGE.with(|p| *p.borrow_mut() = Some(page.clone()));
    page.navigate(&format!("{}prefs/index.html{lang}", nova_web::ORIGIN))?;
    drop(page);
    let mut msg = MSG::default();
    unsafe {
        let _ = ShowWindow(hwnd, if away { SW_SHOWNOACTIVATE } else { SW_SHOW });
        if !away {
            let _ = SetForegroundWindow(hwnd);
        }
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            while let Ok((id, v)) = answers.try_recv() {
                if id == CHECKED {
                    say("update-check", v);
                } else if id == CALENDAR {
                    say("calendar", v);
                } else if let Some(p) = PAGE.with(|p| p.borrow().clone()) {
                    p.resolve(id, v);
                }
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}