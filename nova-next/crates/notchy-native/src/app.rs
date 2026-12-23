//! The live island: its window, the mouse, the song, the glass and the motion. The rules are the
//! current app's (nova-app core.rs, glass.rs) and its page's (renderer.js, style.css).
//! Nothing runs between events: still, the thread sleeps until the next look at the cursor.
use std::{
    sync::mpsc::{channel, Receiver, Sender},
    time::{Duration, Instant},
};

use serde_json::Value;
use windows::{
    core::{w, Result},
    Win32::{
        Foundation::*,
        Graphics::{Dwm::DwmFlush, Gdi::*},
        System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetLocalTime, Threading::*},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

use crate::{blur, grab, motion::*, paint::*, scene::*, song, song::Song};

const HOVER_INTENT: Duration = Duration::from_millis(280);
const LINE_INTENT: Duration = Duration::from_millis(2000);
const LINE_KEEP: Duration = Duration::from_millis(1500);
const HOVER_OUT: Duration = Duration::from_millis(160);
const GLASS_EVERY: Duration = Duration::from_millis(700);
const TAB_BAND: f32 = 56.0;
const WAVE_STEP: Duration = Duration::from_millis(16);
const WAKE: u32 = WM_APP; // something is waiting in the channel
const MOVED: u32 = WM_APP + 1; // the displays changed

enum Event {
    System(String),
    Lyrics(String, song::Lines),
    /// None: the screen behind is the same as last time
    Glass(Option<Vec<u8>>),
}

struct Shot {
    r: RECT,
    origin: (i32, i32),
    k: f64,
    size: (i32, i32),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    Idle,
    Compact,
    Open,
}

/// When step() has something to draw again.
#[derive(PartialEq)]
enum Due {
    Now,
    Wave,
    Later,
}

/// opacity, blur, scale of one layer
struct Fade([Anim; 3]);
impl Fade {
    fn new(l: Layer) -> Fade {
        Fade([Anim::new(l.opacity), Anim::new(l.blur), Anim::new(l.scale)])
    }
    fn show(&mut self, now: Instant, on: bool) {
        let [o, b, s] = &mut self.0;
        if on {
            o.go(now, 1.0, 0.26, 0.1, EASE);
            b.go(now, 0.0, 0.3, 0.1, EASE);
            s.go(now, 1.0, 0.45, 0.08, SPRING);
        } else {
            o.go(now, 0.0, 0.14, 0.0, EASE);
            b.go(now, Layer::OUT.blur, 0.18, 0.0, EASE);
            s.go(now, Layer::OUT.scale, 0.3, 0.0, OUT);
        }
    }
    fn get(&self, now: Instant) -> Layer {
        Layer { opacity: self.0[0].get(now), blur: self.0[1].get(now), scale: self.0[2].get(now) }
    }
}

/// Every value on its way somewhere.
struct Moves {
    w: Anim,
    h: Anim,
    r: Anim,
    shadow: Anim,
    tint: Anim,
    edge: Anim,
    glow: Anim,
    info: Fade,
    compact: Fade,
    open: Fade,
    art: Anim,
    art_glow: Anim,
    gear: Anim,
    hover: [Anim; TARGETS],
    press: [Anim; TARGETS],
}
impl Moves {
    fn new() -> Moves {
        let z = Anim::new(0.0);
        Moves { w: Anim::new(IDLE.0), h: Anim::new(IDLE.1), r: Anim::new(IDLE.2), shadow: z, tint: z, edge: z, glow: z, info: Fade::new(Layer::IN), compact: Fade::new(Layer::OUT), open: Fade::new(Layer::OUT), art: z, art_glow: z, gear: z, hover: [z; TARGETS], press: [z; TARGETS] }
    }
    /// Where everything goes for this mode (style.css's transitions).
    fn shape(&mut self, now: Instant, mode: Mode, shrinking: bool, line: bool, song: bool) {
        let open = mode == Mode::Open;
        let size = if open { OPEN } else if line { LINE } else if mode == Mode::Compact { COMPACT } else { IDLE };
        let (dur, curve) = if shrinking { (0.4, SOFT) } else { (0.5, SPRING) };
        let on = open as u8 as f32;
        self.w.go(now, size.0, dur, 0.0, curve);
        self.h.go(now, size.1, dur, 0.0, curve);
        self.r.go(now, size.2, 0.5, 0.0, SPRING);
        self.shadow.go(now, on, 0.4, 0.0, OUT);
        self.tint.go(now, on, 0.4, 0.0, OUT);
        self.edge.go(now, on, 0.2, 0.0, EASE);
        self.glow.go(now, (open && song) as u8 as f32, 0.6, 0.0, OUT);
        self.info.show(now, mode == Mode::Idle && !line);
        self.compact.show(now, mode == Mode::Compact && !line);
        self.open.show(now, open);
    }
    fn moving(&self, now: Instant) -> bool {
        [self.w, self.h, self.r, self.shadow, self.tint, self.edge, self.glow, self.art, self.art_glow, self.gear]
            .iter()
            .chain(&self.info.0)
            .chain(&self.compact.0)
            .chain(&self.open.0)
            .chain(&self.hover)
            .chain(&self.press)
            .any(|a| a.moving(now))
    }
}

/// The island's own display: its pixels and scale.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Place {
    left: i32,
    top: i32,
    width: i32,
    k: f32,
}
impl Place {
    /// shortcut: always the middle of the main display's top edge, until dragging it is brought over
    fn main_display() -> Place {
        unsafe {
            let m = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(m, &mut mi);
            let (mut dx, mut dy) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            Place { left: mi.rcMonitor.left, top: mi.rcMonitor.top, width: (mi.rcMonitor.right - mi.rcMonitor.left).max(1), k: dx as f32 / 96.0 }
        }
    }
    /// the window's left, in device pixels
    fn x(&self) -> i32 {
        let left = ((self.width as f32 / self.k - WIN_W) / 2.0).round();
        self.left + (left * self.k).round() as i32
    }
    fn size(&self) -> (i32, i32) {
        ((WIN_W * self.k).round() as i32, (WIN_H * self.k).round() as i32)
    }
}

/// Run without showing the window (tests and measuring): what is in front doesn't count, and the
/// player is left alone. `film`: a folder for the frame times and the commands it would have sent.
#[derive(Default)]
pub struct Trial {
    pub hidden: bool,
    pub film: Option<String>,
}

struct App {
    hwnd: HWND,
    trial: Trial,
    times: Vec<(f32, f32, f32)>,
    sent: Vec<String>,
    place: Place,
    kit: Kit,
    s: Surface,
    scene: Scene,
    m: Moves,
    tx: Sender<Event>,
    system: Sender<String>,
    glass: Sender<Shot>,

    song: Song,
    song_at: Instant,
    play_lock: Option<(bool, Instant)>,
    facts: Facts,
    vol_until: Instant,
    lines: song::Lines,
    /// Dragging the song's bar: 0..1
    seek: Option<f32>,
    down: Option<Target>,
    over: Option<Target>,

    mode: Mode,
    shrinking: bool,
    /// the cursor rests on the island (it takes the mouse now)
    active: bool,
    /// the page's hover: it stays HOVER_OUT longer
    hover: bool,
    out_at: Option<Instant>,
    pinned: bool,
    inside: Option<Instant>,
    far: bool,
    line: bool,
    line_off: Option<Instant>,
    browser: Option<RECT>,
    /// something is full screen (taken as so until the first word from the system: no flash over a game)
    full: bool,
    recording: bool,
    front: isize,
    shown: bool,

    glass_asked: bool,
    glass_at: Option<Instant>,
    front_glass: Vec<u8>,
    next_glass: Vec<u8>,
    fade: u8,

    start: Instant,
    dirty: bool,
    /// the still picture under the wave, and where the wave is (device pixels)
    under: Option<(RECT, Vec<u8>)>,
    drawn_bar: (u32, i32),
    drawn_at: Instant,
    /// how far the last picture reached
    reach: RECT,
}

unsafe extern "system" fn wndproc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            let _ = PostMessageW(Some(h), MOVED, WPARAM(0), LPARAM(0));
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}

/// "9:41 PM" (renderer.js tickClock)
fn clock() -> String {
    let t = unsafe { GetLocalTime() };
    format!("{}:{:02} {}", (t.wHour + 11) % 12 + 1, t.wMinute, if t.wHour < 12 { "AM" } else { "PM" })
}

/// The temperature the current Notchy last fetched (its file is only read), at most 3 hours old.
/// shortcut: fetched here once its own weather service is brought over.
fn temperature() -> Option<String> {
    let file = std::path::Path::new(&std::env::var_os("APPDATA")?).join("notchy").join("weather-cache.json");
    let v: Value = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as f64;
    (now - v["at"].as_f64()? < 3.0 * 3600e3).then_some(format!("{}°", v["weather"]["temp"].as_f64()?.round()))
}

pub fn run(trial: Trial) -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _one = CreateMutexW(None, true, w!("NotchyNative.one"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Ok(());
        }
        let inst = HINSTANCE(GetModuleHandleW(None)?.0);
        let class = w!("NotchyNative");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst, lpszClassName: class, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
        let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT, class, w!("Notchy native"), WS_POPUP, 0, 0, 1, 1, None, None, Some(inst), None)?;
        // Ctrl+Alt+I, unless the current Notchy runs and has it
        let _ = RegisterHotKey(Some(hwnd), 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 'I' as u32);

        let (tx, rx) = channel();
        let window = hwnd.0 as isize;
        let send = move |tx: &Sender<Event>, e: Event| {
            let _ = tx.send(e);
            let _ = PostMessageW(Some(HWND(window as *mut _)), WAKE, WPARAM(0), LPARAM(0));
        };
        let t = tx.clone();
        let system = nova_sys::start(move |l| send(&t, Event::System(l)));
        let (glass, shots) = channel::<Shot>();
        let t = tx.clone();
        std::thread::Builder::new().name("glass".into()).spawn(move || {
            let mut last: Vec<u8> = Vec::new();
            for s in shots {
                let new = grab::behind(HWND(window as *mut _), s.r, s.origin, s.k, s.size.0, s.size.1);
                let made = new.filter(|px| {
                    let key: Vec<u8> = px.iter().step_by(997).copied().collect();
                    let changed = key != last;
                    last = key;
                    changed
                });
                send(&t, Event::Glass(made.map(|px| blur::glass(&px, s.size.0 as usize, s.size.1 as usize))));
            }
        })?;

        let place = Place::main_display();
        let kit = Kit::new(place.k)?;
        let s = Surface::new(&kit, place.size().0, place.size().1, place.k)?;
        let now = Instant::now();
        let facts = Facts { time: clock(), temp: temperature(), ..Default::default() };
        let mut app = App {
            hwnd, trial, times: Vec::new(), sent: Vec::new(), place, kit, s, scene: Scene::new(), m: Moves::new(), tx, system, glass,
            song: Song::default(), song_at: now, play_lock: None, facts, vol_until: now, lines: Vec::new(), seek: None, down: None, over: None,
            mode: Mode::Idle, shrinking: false, active: false, hover: false, out_at: None, pinned: false, inside: None, far: true, line: false, line_off: None, browser: None, full: true, recording: false, front: 0, shown: false,
            glass_asked: false, glass_at: None, front_glass: Vec::new(), next_glass: Vec::new(), fade: 0,
            start: now, dirty: true, under: None, drawn_bar: (0, 0), drawn_at: now, reach: RECT::default(),
        };
        app.live(rx)
    }
}

impl App {
    fn live(&mut self, rx: Receiver<Event>) -> Result<()> {
        let mut poll = Instant::now();
        let mut slow = Instant::now();
        let mut msg = MSG::default();
        // the wave needs steps finer than the 15.6 ms a plain wait is counted in
        let timer = unsafe { CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0)? };
        loop {
            while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
                if msg.message == WM_QUIT {
                    return self.report();
                }
                if msg.hwnd == self.hwnd {
                    self.input(&msg)?;
                }
                unsafe { DispatchMessageW(&msg) };
            }
            while let Ok(e) = rx.try_recv() {
                self.event(e)?;
            }
            let now = Instant::now();
            if now >= poll {
                self.poll(now);
                poll = now + Duration::from_millis(if !self.shown { 600 } else if self.far { 100 } else { 40 });
            }
            if now >= slow {
                slow = now + Duration::from_secs(5);
                let time = clock();
                let temp = temperature();
                if time != self.facts.time || temp != self.facts.temp {
                    (self.facts.time, self.facts.temp, self.dirty) = (time, temp, true);
                }
            }
            if self.out_at.is_some_and(|t| now - t >= HOVER_OUT) {
                (self.out_at, self.hover) = (None, false);
            }
            self.set_mode(now);
            self.lyric();
            let due = self.step(now)?;
            if due == Due::Now {
                // moving: the next frame at the display's own pace
                let t = Instant::now();
                let ok = unsafe { DwmFlush() }.is_ok();
                if !ok || t.elapsed() < Duration::from_millis(1) {
                    std::thread::sleep(Duration::from_millis(4));
                }
                continue;
            }
            let mut until = poll;
            if let Some(t) = self.out_at {
                until = until.min(t + HOVER_OUT);
            }
            if due == Due::Wave {
                until = until.min(self.drawn_at + WAVE_STEP);
            }
            let wait = until.saturating_duration_since(Instant::now()).max(Duration::from_micros(500));
            unsafe {
                SetWaitableTimer(timer, &-(wait.as_nanos() as i64 / 100), 0, None, None, false)?;
                MsgWaitForMultipleObjectsEx(Some(&[timer]), INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            }
        }
    }

    // ---- what happened ----
    fn event(&mut self, e: Event) -> Result<()> {
        match e {
            Event::System(l) => {
                if let Ok(v) = serde_json::from_str::<Value>(&l) {
                    if v.get("has").is_some() {
                        self.system_line(&v)?;
                    }
                }
            }
            Event::Lyrics(key, lines) => {
                if key == self.song.key() {
                    self.lines = lines;
                }
            }
            Event::Glass(g) => {
                self.glass_asked = false;
                if let Some(g) = g {
                    if self.front_glass.is_empty() || self.mode != Mode::Open {
                        self.front_glass = g;
                        self.fade = 0;
                        self.scene.set_glass(Some(self.front_glass.clone()));
                        self.dirty |= self.mode == Mode::Open;
                    } else {
                        self.next_glass = g;
                        // the page's ten steps at 240 Hz are 42 ms: as long in three
                        self.fade = 3;
                    }
                }
            }
        }
        Ok(())
    }

    /// renderer.js onMedia
    fn system_line(&mut self, v: &Value) -> Result<()> {
        let now = Instant::now();
        let mut m = Song::from(v);
        if let Some((want, until)) = self.play_lock {
            if m.playing == want {
                self.play_lock = None;
            } else if now < until && m.has {
                m.playing = want;
                m.pos = self.song.now(self.song_at);
            }
        }
        m.front &= !self.trial.hidden;
        let changed = m.key() != self.song.key();
        (self.song, self.song_at) = (m, now);
        if changed {
            self.lines.clear();
            if self.song.has {
                self.scene.set_art(Art::placeholder(&self.kit, &format!("{}{}", self.song.title, self.song.app), self.place.k)?);
                if !self.song.title.is_empty() {
                    let (tx, key, s, hwnd) = (self.tx.clone(), self.song.key(), self.song.clone(), self.hwnd.0 as isize);
                    std::thread::spawn(move || {
                        let _ = tx.send(Event::Lyrics(key, song::lyrics(&s.title, &s.by, s.dur)));
                        let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), WAKE, WPARAM(0), LPARAM(0)) };
                    });
                }
            }
        }
        if let Some(t) = v["thumb"].as_str().filter(|t| !t.is_empty()) {
            // a cover that can't be read leaves the drawn one
            if let Ok(a) = Art::from_bytes(&self.kit, &song::unbase64(t), self.place.k) {
                self.scene.set_art(a);
                self.dirty = true;
            }
        }
        if now >= self.vol_until {
            if let Some(vol) = v["vol"].as_f64() {
                let vol = if v["muted"] == true { 0.0 } else { vol as f32 };
                self.dirty |= vol != self.facts.vol;
                self.facts.vol = vol;
            }
        }
        let px = |k: &str| v["browser"][k].as_i64().unwrap_or(0) as i32;
        self.browser = v["browser"].is_object().then(|| RECT { left: px("x"), top: px("y"), right: px("x") + px("w"), bottom: px("y") + px("h") });
        self.full = v["fs"] == true && !self.trial.hidden;
        let rec = v["rec"] == true;
        self.dirty |= rec != self.recording;
        self.recording = rec;
        self.take_song();
        self.keep_on_top();
        Ok(())
    }

    /// The song's words and state to what is drawn.
    fn take_song(&mut self) {
        let now = Instant::now();
        let (f, s) = (&mut self.facts, &self.song);
        let next = Facts { has: s.has, title: if s.title.is_empty() { "Unknown".into() } else { s.title.clone() }, artist: s.artist.clone(), playing: s.playing, dur: s.dur, browser: s.in_browser(), ..f.clone() };
        if next != *f {
            *f = next;
            self.dirty = true;
        }
        let on = s.playing as u8 as f32;
        self.m.art.go(now, on, 0.5, 0.0, SPRING);
        self.m.art_glow.go(now, on, 0.5, 0.0, EASE);
    }

    /// views/lyrics.js tick
    fn lyric(&mut self) {
        let now = if self.lines.is_empty() {
            None
        } else {
            let p = self.song.now(self.song_at) + 0.3;
            let i = self.lines.partition_point(|l| l.0 <= p);
            Some(if i == 0 { "♪" } else { self.lines[i - 1].1.as_str() })
        };
        if now != self.facts.lyric.as_deref() {
            self.facts.lyric = now.map(String::from);
            self.dirty |= self.mode == Mode::Open;
        }
    }

    /// Another app came to the front: a full-screen viewer can take the topmost place (island.rs).
    fn keep_on_top(&mut self) {
        let fg = unsafe { GetForegroundWindow() }.0 as isize;
        if std::mem::replace(&mut self.front, fg) != fg && self.shown && !self.trial.hidden {
            unsafe {
                let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
            }
        }
    }

    // ---- the mouse ----
    /// The cursor in CSS px inside the window.
    fn cursor(&self) -> (f32, f32) {
        let mut p = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut p);
        }
        ((p.x - self.place.x()) as f32 / self.place.k, (p.y - self.place.top) as f32 / self.place.k)
    }

    fn island(&self, now: Instant) -> Rect {
        let w = self.m.w.get(now);
        Rect::new(WIN_W / 2.0 - w / 2.0, 0.0, w, self.m.h.get(now))
    }

    /// core.rs poll_cursor and update_line
    fn poll(&mut self, now: Instant) {
        self.update_line(now);
        if !self.shown {
            return;
        }
        let (x, y) = self.cursor();
        let r = self.island(now);
        let (fx, fy) = ((r.x - x).max(x - r.x - r.w).max(0.0), (r.y - y).max(y - r.y - r.h).max(0.0));
        self.far = fx.hypot(fy) > 400.0;
        let pad = if self.active { 8.0 } else if self.line { 6.0 } else { 2.0 };
        if fx > pad || fy > pad || self.trial.hidden {
            self.inside = None;
            self.set_active(now, false);
        } else {
            let since = *self.inside.get_or_insert(now);
            let click = !self.line && unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } as u16 & 0x8000 != 0;
            if !self.active && (now - since >= if self.line { LINE_INTENT } else { HOVER_INTENT } || click) {
                self.set_active(now, true);
            }
        }
        let over = if self.active && self.mode == Mode::Open { self.hit(x, y) } else { None };
        self.set_over(now, over);
        // the glass is taken as the cursor arrives, so it is ready when the island opens
        if (self.mode == Mode::Open || self.inside.is_some()) && !self.recording && !self.glass_asked && self.glass_at.is_none_or(|t| now - t >= GLASS_EVERY) {
            self.ask_glass(now);
        }
    }

    fn hit(&self, x: f32, y: f32) -> Option<Target> {
        let r = Rect::new((WIN_W - OPEN.0) / 2.0, 0.0, OPEN.0, OPEN.1);
        Places::new(&self.kit, r, &self.facts).hit(&self.facts, x, y)
    }

    fn set_active(&mut self, now: Instant, on: bool) {
        if on == self.active {
            return;
        }
        self.active = on;
        unsafe {
            let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            let t = WS_EX_TRANSPARENT.0 as isize;
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, if on { ex & !t } else { ex | t });
        }
        if on {
            (self.hover, self.out_at) = (true, None);
        } else {
            self.out_at = Some(now);
            (self.seek, self.down) = (None, None);
        }
    }

    fn set_over(&mut self, now: Instant, over: Option<Target>) {
        // the bar stays grown while it is dragged
        let over = if self.seek.is_some() { Some(Target::Seek) } else { over };
        if over == self.over {
            return;
        }
        self.over = over;
        let on = over.map(Target::index);
        for (i, a) in self.m.hover.iter_mut().enumerate() {
            a.go(now, (on == Some(i)) as u8 as f32, 0.18, 0.0, if i == Target::Seek.index() { OUT } else { EASE });
        }
        self.m.gear.go(now, (over == Some(Target::Settings)) as u8 as f32, 0.5, 0.0, SPRING);
    }

    /// The thin line over a browser's tabs.
    fn update_line(&mut self, now: Instant) {
        if self.active || self.mode == Mode::Open {
            return;
        }
        let k = self.place.k;
        let (w, h, _) = if self.mode == Mode::Compact { COMPACT } else { IDLE };
        let (x, y) = (self.place.x() as f32 + (WIN_W - w) / 2.0 * k, self.place.top as f32);
        let want = self.browser.is_some_and(|b| x < b.right as f32 && x + w * k > b.left as f32 && y < b.top as f32 + TAB_BAND * k && y + h * k > b.top as f32);
        if want == self.line {
            self.line_off = None;
        } else if want || now - *self.line_off.get_or_insert(now) >= LINE_KEEP {
            (self.line, self.line_off, self.dirty) = (want, None, true);
        }
    }

    fn input(&mut self, m: &MSG) -> Result<()> {
        let now = Instant::now();
        let at = || ((m.lParam.0 & 0xffff) as i16 as f32 / self.place.k, (m.lParam.0 >> 16 & 0xffff) as i16 as f32 / self.place.k);
        match m.message {
            WM_MOUSEMOVE if self.active => {
                let (x, y) = at();
                if self.seek.is_some() {
                    self.seek = Some(self.along(x));
                    self.dirty = true;
                }
                let over = self.hit(x, y);
                self.set_over(now, over);
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if self.mode == Mode::Open => {
                let (x, y) = at();
                self.down = self.hit(x, y);
                if let Some(t) = self.down {
                    self.m.press[t.index()].go(now, 1.0, 0.25, 0.0, SPRING);
                }
                if self.down == Some(Target::Seek) {
                    unsafe { SetCapture(self.hwnd) };
                    self.seek = Some(self.along(x));
                    self.dirty = true;
                }
            }
            WM_LBUTTONUP => {
                let (x, y) = at();
                self.m.press.iter_mut().for_each(|a| a.go(now, 0.0, 0.25, 0.0, SPRING));
                let down = self.down.take();
                if let Some(v) = self.seek.take() {
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                    self.song.pos = v * self.song.dur;
                    self.song_at = now;
                    self.command(format!("seek {:.1}", self.song.pos));
                    self.dirty = true;
                } else if down.is_some() && down == self.hit(x, y) {
                    self.click(now, down.unwrap());
                }
            }
            WM_MOUSEWHEEL if self.active => {
                // one notch is 3%
                let step = ((m.wParam.0 >> 16) as i16 as f32 / 120.0 * 0.03).clamp(-0.05, 0.05);
                self.facts.vol = ((self.facts.vol + step).clamp(0.0, 1.0) * 100.0).round() / 100.0;
                self.vol_until = now + Duration::from_millis(900);
                self.command(format!("vol {:.3}", self.facts.vol));
                self.dirty = true;
            }
            WM_RBUTTONUP => self.menu(),
            WM_HOTKEY => {
                self.pinned = !self.pinned;
                self.hover &= self.pinned;
            }
            MOVED => {
                self.place = Place::main_display();
                self.kit = Kit::new(self.place.k)?;
                self.s = Surface::new(&self.kit, self.place.size().0, self.place.size().1, self.place.k)?;
                self.scene = Scene::new();
                if !self.front_glass.is_empty() {
                    self.scene.set_glass(Some(self.front_glass.clone()));
                }
                // the cover at the new scale comes with the song, asked for as new
                self.song = Song::default();
                (self.dirty, self.shown) = (true, false);
            }
            _ => {}
        }
        Ok(())
    }

    fn along(&self, x: f32) -> f32 {
        let b = Places::new(&self.kit, Rect::new((WIN_W - OPEN.0) / 2.0, 0.0, OPEN.0, OPEN.1), &self.facts).bar;
        ((x - b.x) / b.w).clamp(0.0, 1.0)
    }

    fn command(&mut self, c: String) {
        if self.trial.hidden {
            self.sent.push(c);
        } else {
            let _ = self.system.send(c);
        }
    }

    fn click(&mut self, now: Instant, t: Target) {
        match t {
            Target::Prev => self.command("prev".into()),
            Target::Next => self.command("next".into()),
            Target::Toggle if self.song.has => {
                self.command("toggle".into());
                // shown at once, and held until the player says the same (it lags about half a second)
                self.song.pos = self.song.now(self.song_at);
                self.song_at = now;
                self.song.playing = !self.song.playing;
                self.play_lock = Some((self.song.playing, now + Duration::from_millis(1800)));
                self.take_song();
            }
            // the other tabs, Settings and the mini player are the next pieces
            _ => {}
        }
    }

    /// shortcut: only "Quit", until the app's own menu is brought over
    fn menu(&self) {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else { return };
            let _ = AppendMenuW(menu, MF_STRING, 1, w!("Quit"));
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let _ = SetForegroundWindow(self.hwnd);
            let picked = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY, p.x, p.y, None, self.hwnd, None);
            let _ = DestroyMenu(menu);
            if picked.0 == 1 {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }

    // ---- the shape ----
    fn is_line(&self) -> bool {
        self.line && self.mode != Mode::Open
    }

    fn set_mode(&mut self, now: Instant) {
        let next = if self.hover || self.pinned {
            Mode::Open
        } else if self.song.has && self.song.playing && !self.song.front {
            Mode::Compact
        } else {
            Mode::Idle
        };
        if next != self.mode {
            self.shrinking = (next as u8) < self.mode as u8;
            self.mode = next;
            self.dirty = true;
        }
        self.m.shape(now, next, self.shrinking, self.line, self.song.has);
    }

    fn ask_glass(&mut self, now: Instant) {
        let p = &self.place;
        let wide = p.width as f64 / p.k as f64;
        let k = (wide / 3.0).round() / wide;
        let (w, h) = p.size();
        let r = RECT { left: p.x(), top: p.top, right: p.x() + w, bottom: p.top + h };
        self.glass_asked = self.glass.send(Shot { r, origin: (p.left, p.top), k: k / p.k as f64, size: ((WIN_W as f64 * k).round() as i32, (WIN_H as f64 * k).round() as i32) }).is_ok();
        self.glass_at = Some(now);
    }

    // ---- drawing ----
    /// Draws what is due.
    fn step(&mut self, now: Instant) -> Result<Due> {
        if self.full {
            if std::mem::take(&mut self.shown) {
                self.set_active(now, false);
                (self.hover, self.pinned, self.out_at) = (false, false, None);
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                }
            }
            return Ok(Due::Later);
        }
        let moving = self.m.moving(now) || self.fade > 0;
        // the bar and its times move on their own
        self.facts.pos = match self.seek {
            Some(v) => v * self.song.dur,
            None => self.song.now(self.song_at),
        };
        let bar = if self.mode == Mode::Open && self.song.dur > 0.0 { (self.facts.pos as u32, (self.facts.pos / self.song.dur * 244.0 * self.place.k).round() as i32) } else { (0, 0) };
        let wave = self.song.playing && !self.is_line() && self.mode != Mode::Idle;
        if !moving && self.shown && !self.dirty && bar == self.drawn_bar {
            if wave && now - self.drawn_at >= WAVE_STEP {
                self.draw_wave(now);
            }
            return Ok(if wave { Due::Wave } else { Due::Later });
        }
        if self.fade > 0 {
            let last = self.fade == 1;
            for (a, b) in self.front_glass.iter_mut().zip(&self.next_glass) {
                *a = if last { *b } else { (*a as f32 + (*b as f32 - *a as f32) * 0.5).round() as u8 };
            }
            self.fade -= 1;
            if last {
                self.next_glass = Vec::new();
            }
            self.scene.set_glass(Some(self.front_glass.clone()));
        }
        let fr = self.frame(now, if moving { Some(self.clock(now)) } else { None });
        let t = Touch { hover: self.m.hover.map(|a| a.get(now)), press: self.m.press.map(|a| a.get(now)) };
        self.scene.draw(&self.kit, &self.s, &fr, &self.facts, &t)?;
        self.under = None;
        if !moving {
            self.scene.settle(self.mode != Mode::Open);
            self.kit.trim();
            if wave {
                let r = self.scene.wave(&self.kit, &self.s, &fr, &self.facts, None);
                let k = self.place.k;
                let rc = RECT { left: (r.x * k) as i32 - 1, top: (r.y * k) as i32 - 1, right: ((r.x + r.w) * k) as i32 + 2, bottom: ((r.y + r.h) * k) as i32 + 2 };
                self.under = Some((rc, self.rows(rc).flat_map(|r| self.s.pixels()[r].to_vec()).collect()));
                self.scene.wave(&self.kit, &self.s, &fr, &self.facts, Some(self.clock(now)));
            }
        }
        (self.dirty, self.drawn_bar, self.drawn_at) = (false, bar, now);
        // the island and its shadow, now and in the picture before: the rest is empty in both
        let (r, k, m) = (fr.rect(), self.place.k, 32.0);
        let now_at = RECT { left: (((r.x - m) * k) as i32).max(0), top: 0, right: (((r.x + r.w + m) * k) as i32).min(self.s.w), bottom: (((r.h + m) * k) as i32).min(self.s.h) };
        let was = std::mem::replace(&mut self.reach, now_at);
        let t_draw = now.elapsed();
        self.put(self.shown.then(|| RECT { left: was.left.min(now_at.left), top: 0, right: was.right.max(now_at.right), bottom: was.bottom.max(now_at.bottom) }));
        if !self.shown {
            self.shown = true;
            if !self.trial.hidden {
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                    let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
            }
        }
        if let Some(dir) = &self.trial.film {
            self.times.push(((now - self.start).as_secs_f32(), t_draw.as_secs_f32() * 1000.0, now.elapsed().as_secs_f32() * 1000.0));
            if std::env::var_os("NT_PICTURES").is_some() && (moving || self.times.len() < 4) {
                let p = Pixels { w: self.s.w as usize, h: self.s.h as usize, px: self.s.pixels().to_vec() };
                self.kit.write_png(&format!("{dir}/{:07.0}.png", (now - self.start).as_secs_f32() * 1000.0), &p)?;
            }
        }
        Ok(if moving { Due::Now } else if wave { Due::Wave } else { Due::Later })
    }

    /// The wave's own clock (an hour at most: finer steps than a day's seconds have).
    fn clock(&self, now: Instant) -> f32 {
        ((now - self.start).as_secs_f64() % 3600.0) as f32
    }

    fn frame(&self, now: Instant, wave: Option<f32>) -> Frame {
        let m = &self.m;
        Frame {
            cx: WIN_W / 2.0,
            w: m.w.get(now),
            h: m.h.get(now),
            r: m.r.get(now).max(0.0),
            is_line: self.is_line(),
            shadow: m.shadow.get(now),
            tint: m.tint.get(now),
            sheen_open: self.mode == Mode::Open,
            edge: m.edge.get(now),
            glow: m.glow.get(now),
            info: m.info.get(now),
            compact: m.compact.get(now),
            open: m.open.get(now),
            art: m.art.get(now),
            art_glow: m.art_glow.get(now),
            wave,
            gear: m.gear.get(now),
            solid: self.recording,
        }
    }

    fn rows(&self, r: RECT) -> impl Iterator<Item = std::ops::Range<usize>> {
        let w = self.s.w;
        (r.top.max(0)..r.bottom).map(move |y| ((y * w + r.left) * 4) as usize..((y * w + r.right) * 4) as usize)
    }

    /// Only the wave moves: its little box is put back and drawn again.
    fn draw_wave(&mut self, now: Instant) {
        let Some((rc, px)) = &self.under else {
            self.dirty = true;
            return;
        };
        let line = ((rc.right - rc.left) * 4) as usize;
        for (to, from) in self.rows(*rc).zip(px.chunks_exact(line)) {
            self.s.pixels_mut()[to].copy_from_slice(from);
        }
        self.scene.wave(&self.kit, &self.s, &self.frame(now, None), &self.facts, Some(self.clock(now)));
        self.put(Some(*rc));
        self.drawn_at = now;
    }

    /// The picture to the screen, or the part of it that changed.
    fn put(&self, part: Option<RECT>) {
        let size = SIZE { cx: self.s.w, cy: self.s.h };
        let (at, zero) = (POINT { x: self.place.x(), y: self.place.top }, POINT::default());
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
        let part = part.as_ref().map_or(std::ptr::null(), |r| r as *const RECT);
        let info = UPDATELAYEREDWINDOWINFO { cbSize: std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32, pptDst: &at, psize: &size, hdcSrc: self.s.dc, pptSrc: &zero, pblend: &blend, dwFlags: ULW_ALPHA, prcDirty: part, ..Default::default() };
        unsafe {
            let _ = UpdateLayeredWindowIndirect(self.hwnd, &info);
        }
    }

    /// A trial's frame times: when, and how long each took to draw.
    fn report(&self) -> Result<()> {
        if let Some(dir) = &self.trial.film {
            let text: String = self.times.iter().map(|(at, draw, all)| format!("{at:.3} {draw:.1} {all:.1}\n")).collect();
            std::fs::write(format!("{dir}/frames.txt"), text)?;
            std::fs::write(format!("{dir}/commands.txt"), self.sent.join("\n"))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The page's own values while it opens, closes and turns back half way (ref.mjs motion).
    #[test]
    fn moves_like_the_page() {
        let text = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/ref/out/motion.txt"));
        let rows: Vec<Vec<&str>> = text.lines().map(|l| l.split(' ').collect()).collect();
        assert_eq!(rows.len(), 31);
        let t = Instant::now();
        let mut far = Vec::new();
        for name in ["open", "close", "back"] {
            let mut m = Moves::new();
            m.shape(t, Mode::Compact, false, false, true);
            let mut from = t + Duration::from_secs(2);
            m.shape(from, Mode::Open, false, false, true);
            if name != "open" {
                from += Duration::from_millis(if name == "close" { 2000 } else { 200 });
                m.shape(from, Mode::Compact, true, false, true);
            }
            for row in rows.iter().filter(|r| r[0] == name) {
                let n: Vec<f32> = row[1..].iter().map(|v| v.parse().unwrap()).collect();
                let at = from + Duration::from_millis(n[0] as u64);
                let (c, o) = (m.compact.get(at), m.open.get(at));
                let tint = TINT_CLOSED.mix(TINT_OPEN, m.tint.get(at).clamp(0.0, 1.0)).3;
                let ours = [m.w.get(at), m.h.get(at), m.r.get(at), m.shadow.get(at), tint, m.glow.get(at), c.opacity, c.blur, c.scale, o.opacity, o.blur, o.scale];
                for (i, (a, b)) in ours.iter().zip(&n[1..]).enumerate() {
                    if (a - b).abs() > if i < 3 { 0.6 } else { 0.03 } {
                        far.push(format!("{name} {} ms, value {i}: {a:.3} here, {b:.3} in the page", n[0]));
                    }
                }
            }
        }
        assert!(far.is_empty(), "{}", far.join("\n"));
    }
}