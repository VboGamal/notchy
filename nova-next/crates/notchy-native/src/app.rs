//! The live island: its window, the mouse, the song, the glass and the motion. The rules are the
//! current app's (nova-app core.rs, glass.rs) and its page's (renderer.js, style.css).
//! Nothing runs between events: still, the thread sleeps until the next look at the cursor.
use std::{
    path::{Path, PathBuf},
    sync::{atomic::{AtomicBool, AtomicU64, Ordering::Relaxed}, mpsc::{channel, Receiver, RecvTimeoutError, Sender}},
    time::{Duration, Instant},
};

use nova_core::{features::Features, settings::Store};
use nova_render::desktop;
use nova_services::{appnotify::AppNotify, calendar::service::Calendar, ctx::Ctx, network::Network, system::System};
use serde_json::{json, Value};
use windows::{
    core::{w, Result},
    Win32::{
        Foundation::*,
        Graphics::{Dwm::DwmFlush, Gdi::*},
        System::{LibraryLoader::GetModuleHandleW, SystemInformation::{GetLocalTime, GetTickCount64}, Threading::*},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

use crate::{ai, call, closed::Face, fx, game, inbox, theme, banners, blur, settings, card, card::Card, grab, lists::{self, Key, Lists}, matches::{self, Matches}, mini, motion::*, names, paint::*, phone, prayer, prayer::Prayer, record::{self, Take}, scene::*, startup, sound::{self, Ask, Told}, song, song::Song, system, timer::{self, Done, Timer}, tray::{self, Pick}};

mod alerts;
mod bar;
mod from_phone;
mod glide;
mod new_version;
mod month;
mod wings;
use alerts::*;
use from_phone::Phone;

/// The mouse that stops on the notch opens it after this; one that goes on over it, after HOVER_INTENT.
const HOVER_CALM: Duration = Duration::from_millis(120);
const HOVER_INTENT: Duration = Duration::from_millis(280);
/// As the line by a browser's tabs: only a mouse that stays still.
const LINE_INTENT: Duration = Duration::from_millis(1000);
/// Slower than this the mouse has stopped, CSS px a second: on the notch, on the line.
const CALM: f32 = 150.0;
const STILL: f32 = 50.0;
/// How long a browser is there before the notch makes way for it, and gone before it comes back.
const MAKE_WAY: Duration = Duration::from_millis(250);
const COME_BACK: Duration = Duration::from_millis(600);
/// The two halves of that move, in seconds: out of the way, then softly in at the other place.
const OUT_FOR: f32 = 0.22;
const IN_FOR: f32 = 0.38;
/// Fast, then slower and slower (design/wide/motion.js).
const GLIDE: [f32; 4] = [0.16, 1.0, 0.3, 1.0];
/// The way out gathers speed: with GLIDE it was gone in three pictures.
const LEAVE: [f32; 4] = [0.4, 0.0, 0.8, 0.7];
/// How long the island waits for its glass before it opens without.
const GLASS_WAIT: Duration = Duration::from_millis(250);
/// The three pieces close: how long the middle one waits for the others, and how long it takes, in
/// seconds; soft at both ends. (design/wide/motion.js, the second one, a little quicker)
const SHUT_AFTER: f32 = 0.1;
const SHUT_FOR: f32 = 0.33;
pub const WINGS_BACK: f32 = 0.27;
pub const BACK: [f32; 4] = [0.35, 0.2, 0.3, 1.0];
const HOVER_OUT: Duration = Duration::from_millis(160);
/// How much bigger the closed notch is under the mouse: it answers at once, and opens a moment later.
const SWELL: (f32, f32) = (8.0, 3.0);
/// Everything is this much bigger than the page's CSS pixels, with the closed notch at 100% in Settings.
const SCALE: f32 = 1.2;
/// How much bigger a piece of the open island is under the mouse, whole.
const GROWN: f32 = 0.96 / 0.88;
/// The scale of the piece under the mouse, where the others are at `rest`.
fn grown(rest: f32) -> f32 {
    rest * GROWN
}
/// A value worked out by two ways that should meet is exactly there.
fn near(v: f32, to: f32) -> f32 {
    if (v - to).abs() < 0.0005 * to { to } else { v }
}
/// The open island at 100% in Settings, beside that.
const OPEN_REST: f32 = 0.88;
/// Settings' sizes, percent: the closed notch's (all that isn't open goes with it), the open island's, and
/// what it is over a browser (the bar it opens as there goes with that).
static SIZES: [std::sync::atomic::AtomicU32; 3] = [const { std::sync::atomic::AtomicU32::new(100) }; 3];
/// The closed notch's, docked out of a browser's way or not, and the open island's.
fn sizes(docked: bool) -> (f32, f32) {
    let at = |i: usize| SIZES[i].load(std::sync::atomic::Ordering::Relaxed) as f32;
    (at(if docked { 2 } else { 0 }), at(1))
}
/// True when Settings has others than before.
fn set_sizes(f: &Features) -> bool {
    let was = (sizes(false), sizes(true));
    for (to, key) in SIZES.iter().zip(["closedSize", "openSize", "browserSize"]) {
        to.store(f.get()[key].as_f64().unwrap_or(100.0).clamp(70.0, 130.0) as u32, std::sync::atomic::Ordering::Relaxed);
    }
    (sizes(false), sizes(true)) != was
}
/// How much bigger than WIN_W x WIN_H the window is: a big open island over a small closed notch needs it.
fn window_grows(sizes: (f32, f32)) -> f32 {
    rest(sizes).max(1.0)
}
/// The open island's scale beside the closed one's.
fn rest((closed, open): (f32, f32)) -> f32 {
    open_rest() * open / closed
}
/// The classic card is as big as it was.
fn open_rest() -> f32 {
    if theme::classic() { 1.0 } else { OPEN_REST }
}

/// When the notch makes way for a browser and when it comes back: only for what lasts, so one that is
/// opened and closed fast leaves it where it is.
#[derive(Default)]
struct Steady(Option<Instant>);
impl Steady {
    fn due(&mut self, now: Instant, want: bool, there: bool) -> bool {
        if want == there {
            self.0 = None;
            return false;
        }
        now - *self.0.get_or_insert(now) >= if want { MAKE_WAY } else { COME_BACK }
    }
}
/// The notch on its way between its two places: to the browser's or back, and whether it already changed
/// places. It does that only after a picture in which nothing of it was seen.
#[derive(Clone, Copy)]
struct Hop {
    away: bool,
    gone: bool,
    there: bool,
}
/// How far off its place it is drawn (CSS px), how opaque, and how big, `v` of the way there.
fn hop_look(pose: Pose, v: f32) -> ((f32, f32), f32, f32) {
    let off = 1.0 - v;
    match pose {
        // up and out over the screen's edge; the end of it fades, for a display that is above this one
        Pose::Top => ((0.0, -46.0 * off), (v * 2.5).min(1.0), 1.0),
        Pose::Low => ((0.0, 26.0 * off), v, 1.0 - 0.14 * off),
        Pose::Left => ((-26.0 * off, 0.0), v, 1.0),
        Pose::Right => ((26.0 * off, 0.0), v, 1.0),
    }
}
/// The island on the screen's side beside a browser: a thin handle.
const EDGE: (f32, f32, f32) = (6.0, 110.0, 3.0);
/// How long the island is on its way open or closed.
const MOVE_MS: u64 = 500;
const GLASS_EVERY: Duration = Duration::from_millis(700);
/// How often the open island looks whether the screen behind it changed.
const GLASS_LOOK: Duration = Duration::from_millis(50);
const TAB_BAND: f32 = 56.0;
const WAVE_STEP: Duration = Duration::from_millis(16);
/// Untouched this long, the eyes and the cat sleep (ms).
const ASLEEP_AFTER: u32 = 60_000;
const WAKE: u32 = WM_APP; // something is waiting in the channel
const MOVED: u32 = WM_APP + 1; // the displays changed
const PICKED: u32 = WM_APP + 3; // a day in the calendar, year << 16 | month << 8 | day
const MENU: u32 = WM_APP + 6; // the icon by the clock was pressed
const WOKE: u32 = WM_APP + 7; // the computer is back from sleep
const TASKBAR: u32 = WM_APP + 8; // Windows' taskbar started again, without the icon
const TRY: u32 = WM_APP + 2; // hidden runs only: 1 a card now, 2 a prayer's alert now, 3 to 9 a tab, 10 the timer ends in lParam ms, 11 the microphone, 12 the volume, 13 made-up apps, 14 the microphone (1) and camera (2) in use, 15 the graphics card at lParam °C, 16 five made-up copies, 17 a notification (long when lParam is 1), 18 song lParam plays, 19 the internet goes (0) or is back (1), 20 the keyboard is lParam, 21 a copied address (0), sum (1), colour (2), 29 the Alerts tab, 30 lParam notifications at once, 31 the notifications' bell is pressed

enum Event {
    System(String),
    Lyrics(String, song::Lines),
    Sound(Told),
    /// the network's and the notifications' threads: what, and the news
    Service(String, Value),
    Matches(matches::News),
    Record(record::News),
    Phone(phone::News),
    /// chosen for the phone
    Files(Vec<PathBuf>),
    Update(new_version::News),
    Boosted(crate::boost::Done),
    /// a copied picture, and that it is taller than wide
    Shot(Pixels, bool),
    /// the text just copied
    Copied(String),
    Numbers(system::Told),
    /// None: the screen behind is the same as last time
    /// the island's, then the ones of the two pieces beside it
    Glass(Option<Vec<Vec<u8>>>),
}

/// The strips around the open island, one at each look, and the window in front: a change there gives the glass a new
/// picture at once. What never rests (a film) uses up its turns, and is followed at GLASS_EVERY like before.
#[derive(Default)]
struct Behind {
    strips: [Option<Vec<u8>>; 3],
    /// the strip of the next look
    side: usize,
    front: (isize, Vec<u16>),
    still: u8,
    used: u8,
    /// looks left after another window or tab: it is drawn a moment later, maybe only behind the island
    after: u8,
}
impl Behind {
    fn changed(&mut self, strip: Option<Vec<u8>>, front: (isize, Vec<u16>)) -> bool {
        let was = std::mem::replace(&mut self.strips[self.side], strip);
        let same = was.is_none() || was == self.strips[self.side];
        self.side = (self.side + 1) % 3;
        if front != self.front {
            self.front = front;
            // shortcut: a title that never rests costs a film's worth of pictures, limit it if one turns up
            (self.after, self.used) = (10, 0);
        }
        self.after = self.after.saturating_sub(1);
        if same && self.after == 0 {
            self.still = self.still.saturating_add(1);
            if self.still >= 10 {
                self.used = 0;
            }
            return false;
        }
        self.still = 0;
        self.used = self.used.saturating_add(1);
        self.used <= 20
    }
}
struct Shot {
    /// it is open, or about to be
    seen: bool,
    r: RECT,
    origin: (i32, i32),
    k: f64,
    size: (i32, i32),
    /// the windows of the pieces beside it, where each is, and its picture's size
    wings: Vec<(isize, RECT, (i32, i32))>,
}

#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
enum Mode {
    Idle,
    Compact,
    Toast,
    /// the next song's banner
    Peek,
    Card,
    Open,
}

/// A timer's end that can't be missed: again and again until the island is pressed.
struct Alarm {
    until: Instant,
    next: Instant,
    /// focus ends with a softer sound
    soft: bool,
}
const ALARM: Duration = Duration::from_secs(30);
const ALARM_EVERY: Duration = Duration::from_secs(2);
const SHAKE: f32 = 0.9;
const SEND_EVERY: Duration = Duration::from_millis(60);
const LOOK_EVERY: Duration = Duration::from_secs(3);
const BRIGHT_EVERY: Duration = Duration::from_millis(150);
/// the bars on their way are drawn at most this often
/// A moving theme's pictures: thirty a second, twenty on battery, and how long it plays for its opening.
const FX_EVERY: Duration = Duration::from_millis(33);
const FX_SPARING: Duration = Duration::from_millis(50);
const FX_ENTRY: f32 = 2.5;
const PARTY_EVERY: Duration = Duration::from_millis(16);
const BARS_EVERY: Duration = Duration::from_millis(33);
const HOT: f32 = 85.0; // °C
const BLINK: Duration = Duration::from_millis(530);
const NOTE_LENGTH: usize = 500;
const DAY_LENGTH: usize = 30;
const HOT_AGAIN: Duration = Duration::from_secs(600);

/// Two fingers sideways on the touchpad (or a wheel that tilts): one song each time, however long
/// they go on. Until they rest for a moment it is the same swipe.
struct Roll(i32, Instant);
impl Roll {
    fn add(&mut self, now: Instant, by: i32) -> Option<bool> {
        if now - std::mem::replace(&mut self.1, now) > Duration::from_millis(250) {
            self.0 = 0;
        }
        if self.0.abs() >= 120 {
            return None;
        }
        self.0 += by;
        (self.0.abs() >= 120).then_some(self.0 > 0)
    }
}
/// How far the island is dragged sideways for another song, CSS px.
const SWIPE: f32 = 40.0;

/// How far the island is shaken aside after `t` seconds: twice .45s, eased between each stop.
fn shake(t: f32) -> f32 {
    if !(0.0..SHAKE).contains(&t) {
        return 0.0;
    }
    let p = (t / 0.45).fract();
    let (from, to, k) = if p < 0.25 { (0.0, -6.0, p * 4.0) } else if p < 0.75 { (-6.0, 6.0, p * 2.0 - 0.5) } else { (6.0, 0.0, p * 4.0 - 3.0) };
    from + (to - from) * bezier([0.0, 0.0, 0.58, 1.0], k)
}

/// How fast the mouse goes, from where it was at each look.
#[derive(Default)]
struct Pace {
    at: Option<(f32, f32, Instant)>,
    /// since when it is slower than the limit
    calm: Option<Instant>,
}
impl Pace {
    /// True when it moved since the last look.
    fn see(&mut self, now: Instant, (x, y): (f32, f32), limit: f32) -> bool {
        let Some((x0, y0, t)) = self.at.replace((x, y, now)) else {
            self.calm = None;
            return true;
        };
        let far = (x - x0).hypot(y - y0);
        // two looks at the same moment say nothing about its speed
        let secs = (now - t).as_secs_f32().max(0.008);
        if far > (limit * secs).max(1.0) {
            self.calm = None;
        } else {
            self.calm.get_or_insert(now);
        }
        far > 0.0
    }
    /// When it opens for a mouse that came at `since`.
    fn opens(&self, since: Instant, line: bool) -> Option<Instant> {
        // calm before it came doesn't count
        let calm = self.calm.map(|c| c.max(since));
        if line { calm.map(|c| c + LINE_INTENT) } else { Some(calm.map_or(since + HOVER_INTENT, |c| (c + HOVER_CALM).min(since + HOVER_INTENT))) }
    }
}

/// Whether a mouse button is down, or was since the last question. `first`: only now, what was before is forgotten.
fn pressed(first: bool) -> bool {
    [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].map(|k| unsafe { GetAsyncKeyState(k.0 as i32) } as u16).iter().any(|s| s & 0x8000 != 0 || (!first && s & 1 != 0))
}

/// Every device pixel of a box in the window, `at` being where the picture starts: left, top, right, bottom.
fn on_screen(b: Rect, at: (i32, i32), k: f32) -> (i32, i32, i32, i32) {
    (at.0 + (b.x * k) as i32 - 1, at.1 + (b.y * k) as i32 - 1, at.0 + ((b.x + b.w) * k) as i32 + 2, at.1 + ((b.y + b.h) * k) as i32 + 2)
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
    /// The open island's words come sooner than the page's: they are what the mouse came for.
    fn show_open(&mut self, now: Instant, on: bool, curve: [f32; 4]) {
        if on {
            let [o, b, s] = &mut self.0;
            o.go(now, 1.0, 0.2, 0.04, EASE);
            b.go(now, 0.0, 0.22, 0.04, EASE);
            s.go(now, 1.0, 0.42, 0.03, curve);
        } else {
            self.show(now, false);
        }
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
    /// The three pieces close: the words of the middle one go with it, and those of the closed notch come
    /// once it is nearly that small.
    fn show_shut(&mut self, now: Instant, on: bool) {
        let [o, b, s] = &mut self.0;
        if on {
            o.go(now, 1.0, 0.18, 0.24, EASE);
            b.go(now, 0.0, 0.18, 0.24, EASE);
            s.go(now, 1.0, 0.18, 0.24, OUT);
        } else {
            o.go(now, 0.0, 0.2, SHUT_AFTER, EASE);
            b.go(now, Layer::OUT.blur, 0.0, 0.34, EASE);
            s.go(now, Layer::OUT.scale, 0.0, 0.34, OUT);
        }
    }
    /// The reminder card comes in a little slower than the rest.
    fn show_card(&mut self, now: Instant, on: bool) {
        if on {
            let [o, b, s] = &mut self.0;
            o.go(now, 1.0, 0.3, 0.12, EASE);
            b.go(now, 0.0, 0.35, 0.12, EASE);
            s.go(now, 1.0, 0.5, 0.1, SPRING);
        } else {
            self.show(now, false);
        }
    }
    fn get(&self, now: Instant) -> Layer {
        Layer { opacity: self.0[0].get(now), blur: self.0[1].get(now), scale: self.0[2].get(now) }
    }
}

/// Every value on its way somewhere.
struct Moves {
    /// on the screen's side
    side: bool,
    /// a capsule at the screen's bottom, out of a browser's way
    low: bool,
    /// the bar it opens as there
    bar: Option<(f32, f32, f32)>,
    /// it opens as three pieces; the one card moves as it always did
    three: bool,
    /// the open island's scale at rest
    zoom: f32,
    /// the mouse is on the open island itself, between its pieces: it is bigger, as they are
    grow: Anim,
    /// closing, the middle piece gets smaller with all that is in it
    fold: Anim,
    /// the mouse is on the closed notch: it is a little bigger
    touched: bool,
    w: Anim,
    h: Anim,
    r: Anim,
    shadow: Anim,
    tint: Anim,
    glow: Anim,
    info: Fade,
    compact: Fade,
    toast: Fade,
    card: Fade,
    open: Fade,
    peek: Fade,
    carded: Anim,
    /// each tab's gap, name's room, name's opacity and colour
    tabs: [[Anim; 4]; TABS],
    thumb: [Anim; 2],
    view: Anim,
    art: Anim,
    art_glow: Anim,
    gear: Anim,
    /// dragged aside by a swipe, and back
    pull: Anim,
    /// the timer's ring, on its way after a press
    ring: Anim,
    /// the volume's bar in the notch
    level: Anim,
    /// the System tab's bars
    loads: [Anim; 4],
    /// the dots of the microphone and camera in use
    dot: Anim,
    /// the dot of the new notifications
    news: Anim,
    hover: [Anim; TARGETS],
    press: [Anim; TARGETS],
}
impl Moves {
    fn new() -> Moves {
        let z = Anim::new(0.0);
        Moves { side: false, low: false, bar: None, three: false, zoom: 1.0, grow: z, fold: z, touched: false, w: Anim::new(IDLE.0), h: Anim::new(IDLE.1), r: Anim::new(IDLE.2), shadow: z, tint: z, glow: z, info: Fade::new(Layer::IN), compact: Fade::new(Layer::OUT), toast: Fade::new(Layer::OUT), card: Fade::new(Layer::OUT), open: Fade::new(Layer::OUT), peek: Fade::new(Layer::OUT), carded: z, tabs: tab_looks(0).map(|l| [l.gap, l.room, l.name, l.ink].map(Anim::new)), thumb: [Anim::new(3.0), Anim::new(86.0)], view: Anim::new(1.0), art: z, art_glow: z, gear: z, pull: z, ring: z, level: z, loads: [z; 4], news: z, dot: Anim::new(1.0), hover: [z; TARGETS], press: [z; TARGETS] }
    }
    /// Where everything goes for this mode (style.css's transitions). `own`: the alert's or the card's size.
    fn shape(&mut self, now: Instant, mode: Mode, shrinking: bool, line: bool, song: bool, own: (f32, f32, f32), (alert, clear): (bool, bool), (marks, dots): (u8, bool)) {
        let open = mode >= Mode::Peek || (mode == Mode::Toast && clear);
        let touched = self.touched && mode <= Mode::Compact && !line;
        let size = match mode {
            // (the page keeps another size here, wider and lower: this one is what its tabs were made for)
            Mode::Open => self.bar.unwrap_or((OPEN.0 * self.zoom, OPEN.1 * self.zoom, OPEN.2 * self.zoom)),
            Mode::Card | Mode::Toast => own,
            Mode::Peek => PEEK,
            _ if line && self.side => EDGE,
            _ if line => LINE,
            Mode::Compact if self.side => SIDE_COMPACT,
            Mode::Idle if self.side => SIDE_IDLE,
            Mode::Compact => (COMPACT.0 + wider(false, marks, dots), COMPACT.1, COMPACT.2),
            Mode::Idle => (IDLE.0 + wider(true, marks, dots), IDLE.1, IDLE.2),
        };
        let size = if touched { (size.0 + SWELL.0, size.1 + SWELL.1, size.2) } else { size };
        let size = if self.low && mode <= Mode::Compact && !self.side { (size.0, size.1, size.1 / 2.0) } else { size };
        if open {
            let to = (mode == Mode::Card) as u8 as f32;
            // from closed there is nothing to change from
            if self.shadow.get(now) <= 0.0 { self.carded = Anim::new(to) } else { self.carded.go(now, to, 0.4, 0.0, OUT) }
        }
        // to its bigger closed size and back: quick, and no spring
        let (was, opened) = (self.open.0[0].to == 1.0, mode == Mode::Open);
        let shuts = was && !opened && self.three;
        if was && opened && self.bar.is_none() && self.w.to != size.0 {
            // another size from Settings: at once, as its words are
            [self.w, self.h, self.r] = [size.0, size.1, size.2].map(Anim::new);
        }
        let swells = !open && mode != Mode::Toast && (self.w.to - size.0).abs() == SWELL.0 && (self.h.to - size.1).abs() == SWELL.1;
        // (on a side nothing is beside it to wait for)
        let low = self.bar.is_some() || (self.side && self.three);
        let (dur, curve) = if low && opened { (0.42, bar::GLIDE) } else if low && !open && !swells { (0.28, bar::GLIDE) } else if opened && self.three { (0.5, QUART) } else if shuts && !low { (SHUT_FOR, BACK) } else if shuts { (0.28, QUART) } else if swells { (0.16, OUT) } else if shrinking { (0.4, SOFT) } else { (0.5, SPRING) };
        let on = open as u8 as f32;
        // the pieces beside it go first
        let (after, midway) = (if shuts && !low { SHUT_AFTER } else { 0.0 }, self.w.moving(now));
        self.w.go(now, size.0, dur, after, curve);
        self.h.go(now, size.1, dur, after, curve);
        if opened != (self.fold.to == 0.0) {
            self.fold.go(now, !opened as u8 as f32, if midway { 0.1 } else { 0.0 }, 0.0, OUT);
        }
        if (opened && self.three) || shuts || low { self.r.go(now, size.2, dur, after, curve) } else { self.r.go(now, size.2, 0.5, 0.0, SPRING) }
        let dark = if shuts && !low { SHUT_FOR } else { 0.4 };
        self.shadow.go(now, on, dark, after, OUT);
        // it opens as glass at once: black for long, it seemed to become glass only later
        // and closing it is glass until it is small
        let (dark, wait) = if opened && self.three { (0.1, 0.0) } else if after > 0.0 { (0.22, 0.2) } else { (dark, 0.0) };
        self.tint.go(now, on, dark, wait, if wait > 0.0 { EASE } else { OUT });
        self.glow.go(now, ((matches!(mode, Mode::Open | Mode::Peek) && song) || mode == Mode::Card || (mode == Mode::Toast && alert)) as u8 as f32, 0.6, 0.0, OUT);
        let (idle, compact) = (mode == Mode::Idle && !line, mode == Mode::Compact && !line);
        if after > 0.0 && (idle || compact) {
            (if idle { &mut self.info } else { &mut self.compact }).show_shut(now, true);
        } else {
            self.info.show(now, idle);
            self.compact.show(now, compact);
        }
        self.toast.show(now, mode == Mode::Toast);
        self.card.show_card(now, mode == Mode::Card);
        if after > 0.0 && !open { self.open.show_shut(now, false) } else if opened || self.open.0[0].to > 0.0 { self.open.show_open(now, opened, if self.three { QUART } else { SPRING }) }
        self.peek.show(now, mode == Mode::Peek);
    }
    fn looks(&self, now: Instant) -> [TabLook; TABS] {
        self.tabs.map(|t| TabLook { gap: t[0].get(now), room: t[1].get(now).max(0.0), name: t[2].get(now), ink: t[3].get(now) })
    }
    fn tab(&mut self, now: Instant, open: usize) {
        for (t, l) in self.tabs.iter_mut().zip(tab_looks(open)) {
            t[0].go(now, l.gap, 0.3, 0.0, SPRING);
            t[1].go(now, l.room, 0.38, 0.0, SPRING);
            t[2].go(now, l.name, 0.2, 0.0, EASE);
            t[3].go(now, l.ink, 0.18, 0.0, EASE);
        }
        self.view = Anim::new(0.0);
        self.view.go(now, 1.0, 0.38, 0.0, SPRING);
    }
    /// The buttons that light up, let go or give under a press right now.
    fn lit(&self, now: Instant) -> impl Iterator<Item = usize> + '_ {
        (0..TARGETS).filter(move |i| self.hover[*i].moving(now) || self.press[*i].moving(now) || (*i == Target::Settings.index() && self.gear.moving(now)))
    }
    fn moving(&self, now: Instant) -> bool {
        self.lit(now).next().is_some() || self.travels(now)
    }
    /// Anything but the buttons' light.
    fn travels(&self, now: Instant) -> bool {
        [self.w, self.h, self.r, self.grow, self.shadow, self.tint, self.glow, self.art, self.art_glow, self.pull, self.ring, self.level, self.dot, self.news, self.carded, self.view]
            .iter()
            .chain(self.tabs.iter().flatten())
            .chain(&self.thumb)
            .chain(&self.toast.0)
            .chain(&self.card.0)
            .chain(&self.info.0)
            .chain(&self.compact.0)
            .chain(&self.open.0)
            .chain(&self.peek.0)
            .any(|a| a.moving(now))
    }
}

/// Whether other apps' notifications have their own tab.
fn listed(f: &Features) -> bool {
    f.bool("appNotify") && f.bool("notifyTab")
}

/// The island's own display: its pixels and scale.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Place {
    left: i32,
    top: i32,
    width: i32,
    k: f32,
    /// how far from the display's middle it was dragged
    mid: f32,
    /// how far down: its top, or its middle on a side; 0 is on the top edge
    down: f32,
    pose: Pose,
    /// the display's part without the taskbar, from its top (CSS px, as the rest)
    work: (f32, f32),
    /// its window (CSS px)
    win: (f32, f32),
}
/// Half of the widest closed island, and of the tallest one on a side (core.rs PILL_HALF_W, V_PILL_HALF_H).
const HALF: (f32, f32) = (139.0, 124.0);

/// Where the island's own (0, 0) falls in its window, in device pixels, for its anchor there
/// (renderer.js positionIsland): the island is always drawn in the middle of the window's top. The anchor
/// is in the surface's own px, whatever scale it draws at.
pub fn spot_in_window(s: &Surface, fr: &Frame, x: f32, y: f32) -> (i32, i32) {
    let r = Frame { cx: WIN_W / 2.0, ..fr.clone() }.rect();
    let px = |v: f32| (v * s.k).round() as i32;
    let b = s.snap_rect(r);
    let (wide, tall) = (s.w as f32 / s.k, s.h as f32 / s.k);
    match fr.pose {
        Pose::Left => (-px(b.x), px((y - r.h / 2.0).clamp(4.0, (tall - r.h - 4.0).max(4.0)))),
        Pose::Right => (s.w - px(b.x + b.w), px((y - r.h / 2.0).clamp(4.0, (tall - r.h - 4.0).max(4.0)))),
        p => {
            let left = (x - r.w / 2.0).clamp(4.0, (wide - r.w - 4.0).max(4.0));
            (px(left - r.x), if p == Pose::Top { 0 } else { px(y.clamp(0.0, (tall - r.h - 6.0).max(0.0))) })
        }
    }
}
impl Place {
    /// Where it was dragged to, or the middle of the main display's top edge.
    fn load(dir: &Path) -> Place {
        let v = Store::new(dir.into()).load("place.json").unwrap_or(Value::Null);
        let n = |k: &str| v[k].as_f64().unwrap_or(0.0);
        let pose = match v["side"].as_str() {
            Some("left") => Pose::Left,
            Some("right") => Pose::Right,
            _ => Pose::Low,
        };
        Place::at(POINT { x: n("x") as i32, y: n("y") as i32 }, n("mid") as f32, n("down") as f32, pose)
    }

    /// On the display at `p`, that far from its middle and its top. Near the top it is on the edge.
    fn at(p: POINT, mid: f32, down: f32, pose: Pose) -> Place {
        Place::sized_at(p, mid, down, pose, sizes(false))
    }
    /// The same, out of a browser's way: on the display's bottom or its left side.
    fn docked(p: POINT, pose: Pose) -> Place {
        let at = |down| Place::sized_at(p, 0.0, down, pose, sizes(true));
        let (from, to) = at(0.0).work;
        at(if pose.side() { (from + to) / 2.0 } else { to })
    }
    fn sized_at(p: POINT, mid: f32, down: f32, pose: Pose, sizes: (f32, f32)) -> Place {
        unsafe {
            let m = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(m, &mut mi);
            let (mut dx, mut dy) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            let (width, k) = ((mi.rcMonitor.right - mi.rcMonitor.left).max(1), dx as f32 / 96.0 * SCALE * sizes.0 / 100.0);
            let work = ((mi.rcWork.top - mi.rcMonitor.top) as f32 / k, (mi.rcWork.bottom - mi.rcMonitor.top) as f32 / k);
            let pose = if pose.side() { pose } else if down < 28.0 { Pose::Top } else { Pose::Low };
            let room = (width as f32 / k / 2.0 - HALF.0).max(0.0);
            let down = match pose {
                Pose::Top => 0.0,
                Pose::Low => down.clamp(0.0, (work.1 - 40.0).max(0.0)),
                _ => down.clamp(work.0 + HALF.1, (work.1 - HALF.1).max(work.0 + HALF.1)),
            };
            Place { left: mi.rcMonitor.left, top: mi.rcMonitor.top, width, k, mid: if pose == Pose::Top && mid.abs() < 40.0 { 0.0 } else { mid.clamp(-room, room) }, down, pose, work, win: (WIN_W * window_grows(sizes), WIN_H * window_grows(sizes)) }
        }
    }
    /// The window's left and top on the display.
    fn corner(&self) -> (f32, f32) {
        let wide = self.width as f32 / self.k;
        let (w, h) = self.win;
        let last = (self.work.1 - h).max(0.0);
        match self.pose {
            Pose::Left => (0.0, (self.down - h / 2.0).clamp(self.work.0.min(last), last).round()),
            Pose::Right => (wide - w, (self.down - h / 2.0).clamp(self.work.0.min(last), last).round()),
            p => (((wide - w) / 2.0 + self.mid).clamp(0.0, (wide - w).max(0.0)).round(), if p == Pose::Top { 0.0 } else { (self.down - 8.0).clamp(0.0, last).round() }),
        }
    }
    /// The island's anchor in the window (core.rs layout).
    fn anchor(&self) -> (f32, f32) {
        let c = self.corner();
        (self.width as f32 / self.k / 2.0 + self.mid - c.0, self.down - c.1)
    }
    /// the window's left, in device pixels
    fn x(&self) -> i32 {
        if self.pose == Pose::Right { self.left + self.width - self.size().0 } else { self.left + (self.corner().0 * self.k).round() as i32 }
    }
    fn y(&self) -> i32 {
        self.top + (self.corner().1 * self.k).round() as i32
    }
    fn size(&self) -> (i32, i32) {
        ((self.win.0 * self.k).round() as i32, (self.win.1 * self.k).round() as i32)
    }
    /// The same place on the display, with the notch in the size it has now.
    fn sized(&self) -> Place {
        let p = POINT { x: self.left + self.width / 2, y: self.top };
        let by = self.k / Place::at(p, 0.0, 0.0, Pose::Top).k;
        // one that floats close to the top still floats
        Place::at(p, self.mid * by, if self.pose == Pose::Low { (self.down * by).max(28.0) } else { self.down * by }, self.pose)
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
    /// the open island has a piece on each side (Settings), and these while the mouse is near
    three: bool,
    wings: Option<wings::Wings>,
    /// Windows moves it: with what, whether it does now, and never on a computer that can't
    glide: Option<glide::Glide>,
    /// the last alert, banner or card, while it goes
    alert: Option<glide::Big>,
    glides: bool,
    /// it couldn't be made then
    no_glide: Option<Instant>,
    /// since when it waits for its glass to open
    glass_wait: Option<Instant>,
    /// where it belongs, while it is out of a browser's way
    home: Option<Place>,
    bar: bar::Bar,
    /// what is left of a wheel's last move, and when two fingers last made one
    turned: (i32, Option<Instant>),
    /// a made-up mouse on the screen (tests)
    mouse: Option<POINT>,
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
    sound: Sender<Ask>,
    /// when the devices and apps were last looked at
    sound_at: Instant,
    /// the volume, and an app's, not sent yet (one every 60 ms while it is dragged)
    vol_due: Option<f32>,
    app_due: Option<(u32, f32)>,
    vol_sent: Instant,
    /// the slider held on the Sound tab
    slide: Option<Target>,
    /// tells the numbers' thread: the System tab is seen, something is full screen
    seen: Sender<(bool, bool, bool)>,
    seen_now: (bool, bool, bool),
    bright_due: Option<i64>,
    bright_sent: Instant,
    bright_until: Instant,
    hot_at: Option<Instant>,
    lists: Lists,
    /// the system's count of copies, once it is known
    copies: Option<f64>,
    /// when the caret last came or went
    blinked: Instant,
    half: u16,
    /// the date field's calendar
    month: Option<month::Month>,
    /// Ctrl+Alt+N opened the island: it closes with the note
    noting: bool,
    /// the window that had the keyboard before the island took it
    keys_from: isize,

    song: Song,
    song_at: Instant,
    play_lock: Option<(bool, Instant)>,
    facts: Facts,
    vol_until: Instant,
    /// the volume was heard once
    vol_known: bool,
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
    /// open for one thing (a note, what was missed), until that is done; the user's own pin is facts.kept
    pinned: bool,
    /// something is full screen on the island's display, hidden for it or not
    screened: bool,
    /// Settings is in front: a kept island is out of its way
    aside: bool,
    inside: Option<Instant>,
    /// how the mouse moves near it, and when it is to be looked at again
    pace: Pace,
    /// the buttons lit in the picture before, and whether it was drawn for them alone
    lit_last: Vec<usize>,
    lit_only: bool,
    look: Instant,
    /// it closes from open: the mouse that comes back finds it open
    closing: bool,
    far: bool,
    line: bool,
    steady: Steady,
    hop: Option<Hop>,
    /// how much of the way it is in its place, and what the picture on the screen has of that
    near: Anim,
    shift: ((f32, f32), f32, f32),
    browser: Option<RECT>,
    /// hidden: something is full screen and the user wants that (taken as so until the first word from the system: no flash over a game)
    full: bool,
    /// and it covers the island's own display: the island is hidden
    covered: bool,
    recording: bool,
    /// this app's own recording of the screen
    take: Option<Take>,
    phone: Option<Phone>,
    front: isize,
    shown: bool,

    /// this app's own folder, and the settings in it
    dir: PathBuf,
    features: Features,
    prayer: Option<Prayer>,
    /// when the prayer times were last looked at, ms since 1970
    looked: f64,
    toast_until: Option<Instant>,
    /// the adhan that plays, and its alert
    adhan: Option<(call::Playing, Toast)>,
    /// the calendar's link, its reader (once there is a link) and its meetings
    cal_url: String,
    calendar: Option<std::sync::Arc<Calendar>>,
    meetings: Meetings,
    matches: Matches,
    zone: String,
    /// keeps prayer-cache.json, which the desktop's widgets read
    times_file: Option<std::sync::Arc<nova_services::prayer::Prayer>>,
    /// what a click on the alert does
    act: Option<Act>,
    /// how tall the notification is when it is shown whole
    note_h: f32,
    heard: Heard,
    focused: bool,
    /// how many came while the user focuses, and how many nobody has seen
    held_back: usize,
    count: inbox::Count,
    /// the closed notch has its dot: something new was not seen yet
    news: bool,
    notes: Option<std::sync::Arc<AppNotify>>,
    ctx: Ctx,
    weather: std::sync::Arc<System>,
    /// whether the microphone and the camera are watched for the dots
    dots: std::sync::Arc<std::sync::atomic::AtomicBool>,
    peek_until: Option<Instant>,
    timer: Timer,
    alarm: Option<Alarm>,
    shaken: Option<Instant>,
    /// a goal, or an alert that matters, came to the notch
    party: Option<Instant>,
    /// what Claude is doing; the notch says that it waits or is done with rings, once
    ai: ai::Ai,
    ai_view: Option<ai::View>,
    ai_rings: bool,
    /// the full-screen window in front, and the figures over it when it is a game
    game: (isize, Option<game::Over>),
    /// the user's own days counted down to
    days: Vec<timer::Day>,
    /// the reminders still to come before any is repeated
    bag: Vec<card::Item>,
    /// when the next one is due, ms since 1970
    remind_at: f64,
    /// the card on screen: what is left of its time, its whole time, and its height
    card: Option<(f32, f32)>,
    card_h: f32,
    /// where the cursor was when the card came: under a resting one its time goes on
    card_cursor: (f32, f32),
    counted: Instant,
    copied_until: Option<Instant>,
    oops_until: Option<Instant>,
    /// a video is being taken out of its tab
    popping: bool,
    /// hidden from the menu
    away: bool,
    /// pressed on an empty part: where, and that it is dragged now
    press: Option<(POINT, bool)>,
    /// it takes the mouse though it is still shut: the wheel, a press and a swipe are its own
    touch: bool,
    /// dragged sideways for another song: how far, CSS px
    swipe: Option<f32>,
    roll: Roll,
    /// the wheel or a swipe was used on the shut island: it stays shut until then
    rest: Option<Instant>,
    /// the volume in the clock's place on the open island, until then
    vol_shown: Option<Instant>,
    /// how far from its middle the island is held
    grab: (f32, f32),
    /// stays shut until the cursor leaves
    leave: bool,

    glass_asked: bool,
    glass_at: Option<Instant>,
    next_glass: Vec<u8>,
    fade: u8,

    start: Instant,
    dirty: bool,
    /// the picture before was drawn on the move
    moved: bool,
    /// a newer version there is, when to look and when to ask next
    update: Option<new_version::Release>,
    update_at: Instant,
    ask_at: Instant,
    updating: bool,
    /// "Update now" in Settings: what is found next is put in place without asking
    install_now: bool,
    /// until when what Boost did is said
    boost_until: Option<Instant>,
    /// the still picture under the wave, and where the wave is (device pixels)
    under: Option<(RECT, Vec<u8>)>,
    /// a moving theme: its clock, how old this opening is, how fast it runs, the beat it hears, when
    /// it was drawn, and what lies over it
    fx: Moving,
    over_fx: Option<Over>,
    /// the first picture of the effect, on its way; and how far the still picture is taken apart
    fx_first: Option<std::thread::JoinHandle<fx::Fx>>,
    lifting: Option<Lifting>,
    drawn_bar: (u32, i32),
    drawn_at: Instant,
    /// how far the last picture reached
    reach: RECT,
    /// the keyboard in use when the shortcuts were last looked at
    layout: HKL,
    /// how many times in a row something went wrong
    failed: u32,
}

/// The still island over its effect is drawn twice more (over white, over black), each at a wave's step
/// of its own: both at once would be a long frame just as it lands.
enum Lifting {
    White,
    Black(RECT, Vec<u8>),
}

struct Moving {
    t: f32,
    age: f32,
    rate: f32,
    beat: fx::Beat,
    at: Instant,
}

unsafe extern "system" fn wndproc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            let _ = PostMessageW(Some(h), MOVED, WPARAM(0), LPARAM(0));
            LRESULT(0)
        }
        WM_POWERBROADCAST if wp.0 as u32 == PBT_APMRESUMEAUTOMATIC => {
            let _ = PostMessageW(Some(h), WOKE, WPARAM(0), LPARAM(0));
            LRESULT(1)
        }
        m if m == tray::started() => {
            let _ = PostMessageW(Some(h), TASKBAR, WPARAM(0), LPARAM(0));
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_NOTIFY => {
            if let Some(day) = month::picked(lp) {
                let _ = PostMessageW(Some(h), PICKED, WPARAM(day), LPARAM(0));
            }
            LRESULT(0)
        }
        tray::TRAY => {
            if matches!(lp.0 as u32, WM_LBUTTONUP | WM_RBUTTONUP) {
                let _ = PostMessageW(Some(h), MENU, WPARAM(0), LPARAM(0));
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            tray::remove(h);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}

/// The files that were let go over the island.
fn dropped(w: WPARAM) -> Vec<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows::Win32::UI::Shell::{DragFinish, DragQueryFileW, HDROP};
    let h = HDROP(w.0 as *mut _);
    unsafe {
        let l = (0..DragQueryFileW(h, u32::MAX, None)).map(|i| {
            let mut name = vec![0u16; DragQueryFileW(h, i, None) as usize + 1];
            let n = DragQueryFileW(h, i, Some(&mut name)) as usize;
            std::ffi::OsString::from_wide(&name[..n]).into()
        });
        let l = l.collect();
        DragFinish(h);
        l
    }
}

/// "9:41 PM" (renderer.js tickClock)
fn clock() -> String {
    let t = unsafe { GetLocalTime() };
    prayer::hour(t.wHour as u32, t.wMinute as u32)
}

/// The temperature last fetched (nova-services system.rs saves it), at most 3 hours old.
fn temperature(dir: &Path) -> Option<String> {
    Some(format!("{}°", weather(dir)?["temp"].as_f64()?.round()))
}
fn weather(dir: &Path) -> Option<Value> {
    // read again only when it was written: it is asked for every 5 s, and is new twice an hour
    thread_local!(static READ: std::cell::RefCell<Option<(PathBuf, std::time::SystemTime, Value)>> = const { std::cell::RefCell::new(None) });
    let file = dir.join("weather-cache.json");
    let at = std::fs::metadata(&file).ok()?.modified().ok()?;
    let v = READ.with_borrow_mut(|r| {
        if r.as_ref().is_none_or(|r| r.0 != file || r.1 != at) {
            *r = Some((file.clone(), at, serde_json::from_slice(&std::fs::read(&file).ok()?).ok()?));
        }
        r.as_ref().map(|r| r.2.clone())
    })?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as f64;
    (now - v["at"].as_f64()? < 3.0 * 3600e3).then(|| v["weather"].clone())
}

fn now_ms() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_millis() as f64)
}

/// The current Notchy's folder: only ever read.
/// The Store's package keeps to itself: a Notchy from GitHub on the same computer has other settings.
pub fn folder() -> &'static str {
    if startup::store() { "notchy-glass" } else { "notchy-native" }
}

fn theirs() -> PathBuf {
    Path::new(&std::env::var_os("APPDATA").unwrap_or_default()).join("notchy")
}

/// This app's own folder (a trial's: its film's), starting with the settings the current Notchy has.
fn own_folder(trial: &Trial) -> PathBuf {
    let dir = trial.film.as_ref().map_or_else(|| theirs().with_file_name(folder()), PathBuf::from);
    let _ = std::fs::create_dir_all(&dir);
    for f in ["features.json", "location.json", "location-cache.json", "weather-cache.json"] {
        if !dir.join(f).exists() {
            let _ = std::fs::copy(theirs().join(f), dir.join(f));
        }
    }
    dir
}

/// What being open needed goes back to Windows: the heap keeps the pages it freed for the next time.
fn give_back() {
    use windows::Win32::System::Memory::*;
    let version_and_flags = [1u32, 0];
    unsafe {
        let _ = HeapSetInformation(None, HeapOptimizeResources, Some(version_and_flags.as_ptr() as *const _), 8);
    }
}

/// Plain text to the clipboard.
fn copy_text(hwnd: HWND, s: &str) -> Result<()> {
    use windows::Win32::System::{DataExchange::*, Memory::*};
    let t: Vec<u16> = s.encode_utf16().chain([0]).collect();
    unsafe {
        if !nova_sys::clip::open_for(Some(hwnd)) {
            return Err(windows::core::Error::from_thread());
        }
        let done = (|| {
            EmptyClipboard()?;
            let m = GlobalAlloc(GMEM_MOVEABLE, t.len() * 2)?;
            std::ptr::copy_nonoverlapping(t.as_ptr(), GlobalLock(m) as *mut u16, t.len());
            let _ = GlobalUnlock(m);
            // CF_UNICODETEXT; the memory is the clipboard's from here on
            if let Err(e) = SetClipboardData(13, Some(HANDLE(m.0))) {
                let _ = GlobalFree(Some(m));
                return Err(e);
            }
            Ok(())
        })();
        let _ = CloseClipboard();
        done
    }
}

/// The shortcuts' numbers and letters, with Ctrl+Alt: the island, a note, the microphone, the recorder.
const KEYS: [(i32, char); 4] = [(1, 'I'), (2, 'N'), (3, 'K'), (4, 'R')];

/// AltGr is Ctrl+Alt to Windows, and on some keyboards it writes a letter with one of these keys (ń, í).
fn writes(key: char, layout: HKL) -> bool {
    let mut held = [0u8; 256];
    for k in [VK_CONTROL, VK_LCONTROL, VK_MENU, VK_RMENU] {
        held[k.0 as usize] = 0x80;
    }
    let mut b = [0u16; 8];
    // 4: the keyboard's own state stays as it is; under 0 is an accent that waits for its letter
    let n = unsafe { ToUnicodeEx(key as u32, MapVirtualKeyExW(key as u32, MAPVK_VK_TO_VSC, Some(layout)), &held, &mut b, 4, Some(layout)) };
    n < 0 || (n > 0 && b[0] >= 32)
}

/// Until that process has ended (10 seconds at most).
pub fn wait_for(pid: u32) {
    use windows::Win32::{Foundation::CloseHandle, System::Threading::*};
    unsafe {
        if let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            let _ = WaitForSingleObject(p, 10_000);
            let _ = CloseHandle(p);
        }
    }
}

pub fn run(trial: Trial) -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // on battery Windows runs what has no window in front on slow cores: not this, it answers the mouse
        let full = PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED, StateMask: 0 };
        let _ = SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, &full as *const _ as *const _, std::mem::size_of_val(&full) as u32);
        let _one = CreateMutexW(None, true, w!("NotchyNative.one"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS && !trial.hidden {
            // opened again: the one that runs shows itself, if it was hidden from its menu
            if let Ok(h) = FindWindowW(w!("NotchyNative"), w!("Notchy native")) {
                let _ = PostMessageW(Some(h), settings::TELL, WPARAM(2), LPARAM(0));
            }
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
        // nothing here goes by the browser's tabs or address bar: it is not asked for them
        nova_sys::tabs::WANTED.store(false, Relaxed);
        nova_sys::omni::WANTED.store(false, Relaxed);
        let system = nova_sys::start(move |l| send(&t, Event::System(l)));
        let (glass, shots) = channel::<Shot>();
        let t = tx.clone();
        std::thread::Builder::new().name("glass".into()).spawn(move || {
            let mut last: Vec<u8> = Vec::new();
            let mut behind = Behind::default();
            // the last one asked for, and how many looks at the strip since
            let mut open: Option<(Shot, u32)> = None;
            loop {
                let next = if open.is_some() { shots.recv_timeout(GLASS_LOOK) } else { shots.recv().map_err(|_| RecvTimeoutError::Disconnected) };
                match (next, &mut open) {
                    (Ok(s), _) => open = Some((s, 0)),
                    (Err(RecvTimeoutError::Disconnected), _) => return,
                    // not asked for again: it closed
                    (_, Some((s, n))) if !s.seen || *n > 20 => {
                        open = None;
                        continue;
                    }
                    (_, Some(_)) if glide::MOVES.load(Relaxed) => continue,
                    (_, Some((s, n))) => {
                        *n += 1;
                        if !behind.changed(grab::strip(s.r, behind.side), grab::front()) {
                            continue;
                        }
                    }
                    _ => continue,
                }
                let Some((s, _)) = &open else { continue };
                let own: Vec<HWND> = [window, glide::HOST.load(Relaxed)].into_iter().chain(s.wings.iter().map(|w| w.0)).map(|h| HWND(h as *mut _)).collect();
                let areas: Vec<_> = [(s.r, s.size)].into_iter().chain(s.wings.iter().map(|w| (w.1, w.2))).collect();
                let new = grab::behind(&own, &areas, s.origin, s.k);
                let made = new.filter(|all| {
                    // (pieces made again have none, whatever is behind them)
                    let key: Vec<u8> = s.wings.iter().flat_map(|w| w.0.to_ne_bytes()).chain(all.iter().flatten().step_by(997).copied()).collect();
                    let changed = key != last;
                    last = key;
                    changed
                });
                send(&t, Event::Glass(made.map(|all| {
                    all.iter().zip(&areas).enumerate().map(|(i, (px, (_, (w, h))))| {
                        let to = if i == 0 { (WIN_W, WIN_H) } else { crate::scene::wings::WIN };
                        blur::glass(px, *w as usize, *h as usize, to.0 as usize, to.1 as usize)
                    }).collect()
                })));
            }
        })?;

        let (sound, asks) = channel();
        let t = tx.clone();
        std::thread::Builder::new().name("sound".into()).spawn(move || sound::work(asks, |told| send(&t, Event::Sound(told))))?;
        let (seen, told) = channel();
        let t = tx.clone();
        let dots = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(Features::load(Store::new(own_folder(&trial))).bool("privacyDots")));
        let on = dots.clone();
        std::thread::Builder::new().name("numbers".into()).spawn(move || system::work(told, &on, |n| send(&t, Event::Numbers(n))))?;
        // Ctrl+Alt+K and Ctrl+Alt+N, unless the current Notchy runs and has them
        if !trial.hidden {
            let _ = RegisterHotKey(Some(hwnd), 2, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 'N' as u32);
            let _ = RegisterHotKey(Some(hwnd), 3, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 'K' as u32);
            let _ = RegisterHotKey(Some(hwnd), 4, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 'R' as u32);
            windows::Win32::UI::Shell::DragAcceptFiles(hwnd, true);
        }

        // other apps' notifications, the internet, the place and its weather, by the current Notchy's own code
        let t = tx.clone();
        let dir = own_folder(&trial);
        let shared = Features::load(Store::new(dir.clone())).get();
        let ctx = Ctx { emit: std::sync::Arc::new(move |what, v| send(&t, Event::Service(what.into(), v))), dir, features: std::sync::Arc::new(std::sync::Mutex::new(shared)) };
        let weather = System::new(ctx.clone());
        if !trial.hidden {
            Network::new(ctx.clone()).start();
            weather.start_weather();
        }

        let _ = crate::FOLDER.set(own_folder(&trial));
        let features = Features::load(Store::new(own_folder(&trial)));
        set_sizes(&features);
        let three = features.get()["openLook"] != "card";
        theme::set_classic(!three);
        let place = Place::load(&own_folder(&trial));
        theme::set(features.get()["theme"].as_str().unwrap_or("liquid"));
        theme::set_accent(features.get()["accent"].as_str().and_then(css_color));
        theme::wear_closed(features.bool("closedTheme"));
        names::choose(features.get()["teamName"].as_str().unwrap_or(""));
        let kit = Kit::new(place.k)?;
        let s = Surface::new(&kit, place.size().0, place.size().1, place.k)?;
        let now = Instant::now();
        let dir = own_folder(&trial);
        prayer::H24.store(features.bool("clock24"), std::sync::atomic::Ordering::Relaxed);
        let facts = Facts { face: Face::parse(features.get()["closedLook"].as_str().unwrap_or("")), played: Played::parse(features.get()["closedSong"].as_str().unwrap_or("")), time: clock(), temp: temperature(&dir), alerts: features.bool("prayerAlerts"), hush: features.bool("notifyMuted"), inbox: listed(&features).then(Default::default), ..Default::default() };
        let mut known = Matches::default();
        known.follow(matches::Follow::load(&Store::new(dir.clone())));
        // a new version is looked for a minute after start
        let first_look = Duration::from_secs(if trial.hidden { 2 } else { 60 });
        let mut app = App {
            hwnd, trial, times: Vec::new(), sent: Vec::new(), place, kit, s, scene: Scene::new(), m: Moves::new(), tx, system, glass, sound, sound_at: now, vol_due: None, app_due: None, vol_sent: now, slide: None,
            seen, seen_now: (false, true, false), bright_due: None, bright_sent: now, bright_until: now, hot_at: None,
            lists: Lists::load(Store::new(dir.clone()), Store::new(theirs())), copies: None, blinked: now, half: 0, month: None, noting: false, keys_from: 0,
            song: Song::default(), song_at: now, play_lock: None, facts, vol_until: now, vol_known: false, lines: Vec::new(), seek: None, down: None, over: None,
            mode: Mode::Idle, shrinking: false, active: false, hover: false, out_at: None, pinned: false, screened: false, aside: false, inside: None, pace: Pace::default(), lit_last: Vec::new(), lit_only: false, look: now, closing: false, far: true, line: false, steady: Steady::default(), hop: None, near: Anim::new(1.0), shift: ((0.0, 0.0), 1.0, 1.0), browser: None, full: true, covered: true, recording: false, take: None, phone: None, front: 0, shown: false,
            days: timer::load(&dir), timer: Timer::default(), alarm: None, shaken: None, party: None, ai: ai::Ai::new(), ai_view: None, ai_rings: false, game: (0, None),
            dir, features, prayer: None, looked: now_ms() - 60e3, toast_until: None, adhan: None, cal_url: String::new(), calendar: None, meetings: Meetings::default(), matches: known, zone: nova_prayer::icu::default_zone(), times_file: None, act: None, note_h: 0.0, heard: Heard::default(), focused: false, held_back: 0, count: Default::default(), news: false, notes: None, ctx, weather, dots, peek_until: None, bag: Vec::new(), remind_at: 0.0, card: None, card_h: 140.0, card_cursor: (0.0, 0.0), counted: now, copied_until: None, oops_until: None, popping: false, away: false, press: None, touch: false, swipe: None, roll: Roll(0, now), rest: None, vol_shown: None, grab: (0.0, 0.0), leave: false,
            three, wings: None, glide: None, alert: None, glides: false, no_glide: None, glass_wait: None, home: None, bar: bar::Bar::new(), turned: (0, None), mouse: None,
            glass_asked: false, glass_at: None, next_glass: Vec::new(), fade: 0,
            start: now, dirty: true, moved: false, update: None, update_at: now + first_look, ask_at: now, updating: false, install_now: false, boost_until: None, under: None, fx: Moving { t: 3.0, age: 0.0, rate: 0.0, beat: fx::Beat::default(), at: now }, over_fx: None, fx_first: None, lifting: None, drawn_bar: (0, 0), drawn_at: now, reach: RECT::default(), layout: HKL::default(), failed: 0,
        };
        app.m.side = app.place.pose.side();
        app.show_side();
        app.show_lists();
        app.listen();
        app.pop_ups(true);
        if !app.trial.hidden {
            app.lists.known(nova_sys::clip::read_text());
            tray::add(app.hwnd, &app.dir);
        }
        app.schedule(false);
        app.read_calendar();
        if !app.trial.hidden {
            let h = hwnd.0 as isize;
            desktop::hooks(
                Box::new(move || {
                    let _ = PostMessageW(Some(HWND(h as *mut _)), settings::TELL, WPARAM(8), LPARAM(0));
                }),
                Box::new(|| {
                    if let Ok(w) = FindWindowW(settings::CLASS, None) {
                        let _ = PostMessageW(Some(w), settings::WIDGETS, WPARAM(0), LPARAM(0));
                    }
                }),
            );
            let times = nova_services::prayer::Prayer::new(app.ctx.clone(), app.weather.clone());
            times.start();
            app.times_file = Some(times);
            app.show_widgets();
        }
        // a word from its maker, once: the first time this update opens
        let hello = app.dir.join("hello-2.2.0");
        if !hello.exists() && std::fs::write(&hello, "").is_ok() {
            app.toast(Instant::now(), Toast { note: Note::Words, label: "ابسط يا مداح".into(), ..Default::default() }, 7000);
        }
        app.live(rx)
    }
}

impl App {
    fn live(&mut self, rx: Receiver<Event>) -> Result<()> {
        let mut slow = Instant::now();
        let mut opened = None;
        let mut second = Instant::now();
        let mut msg = MSG::default();
        // the wave needs steps finer than the 15.6 ms a plain wait is counted in; Windows 10 before 1803 only has the plain one
        let timer = unsafe { CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0).or_else(|_| CreateWaitableTimerExW(None, None, 0, TIMER_ALL_ACCESS.0))? };
        loop {
            while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
                if msg.message == WM_QUIT {
                    self.pop_ups(false);
                    if !self.trial.hidden {
                        for class in [settings::CLASS, mini::CLASS] {
                            if let Ok(h) = unsafe { FindWindowW(class, None) } {
                                let _ = unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) };
                            }
                        }
                    }
                    return self.report();
                }
                if self.is_wing(msg.hwnd) {
                    self.wing_input(&msg);
                } else if msg.hwnd == self.hwnd {
                    let done = self.input(&msg);
                    self.carry_on(done)?;
                } else if msg.message == WM_KEYDOWN && msg.wParam.0 == VK_ESCAPE.0 as usize && self.month.as_ref().is_some_and(|m| m.0 == msg.hwnd) {
                    self.close_month();
                }
                unsafe {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            while let Ok(e) = rx.try_recv() {
                let done = self.event(e);
                self.carry_on(done)?;
            }
            let mut now = Instant::now();
            if now >= self.look {
                // (it brings the next look nearer when it waits for something)
                self.look = now + Duration::from_millis(600);
                self.poll(now);
                // what that took is not taken from the moves
                now = Instant::now();
                if self.shown {
                    self.look = self.look.min(now + Duration::from_millis(if self.far { 100 } else { 40 }));
                }
            }
            if self.mode == Mode::Open {
                opened = Some(now);
            }
            if now >= slow {
                slow = now + Duration::from_secs(5);
                // well after it closed: this takes half a millisecond
                if opened.is_some_and(|t| now - t > Duration::from_secs(2)) {
                    opened = None;
                    give_back();
                }
                let time = clock();
                let temp = temperature(&self.dir);
                if time != self.facts.time || temp != self.facts.temp {
                    (self.facts.time, self.facts.temp, self.dirty) = (time, temp, true);
                }
                self.show_side();
                if self.shown {
                    self.glide_make();
                }
            }
            if now >= second {
                second = now + Duration::from_secs(1);
                let done = self.second(now);
                self.carry_on(done)?;
            }
            self.count_down(now);
            self.run_timer(now);
            self.run_sound(now);
            self.run_numbers(now);
            self.read_note(now);
            if self.facts.lists.typing && now - self.blinked >= BLINK {
                (self.facts.lists.caret, self.blinked, self.dirty) = (!self.facts.lists.caret, now, true);
            }
            if self.out_at.is_some_and(|t| now - t >= HOVER_OUT) {
                (self.out_at, self.hover) = (None, false);
            }
            let rec = self.take.as_ref().filter(|t| !t.stopped).and_then(|t| t.since).map(|t| (now - t).as_secs() as u32);
            self.dirty |= rec != self.facts.rec;
            self.facts.rec = rec;
            self.set_mode(now);
            self.lyric();
            let done = self.fly(now).and_then(|flies| self.step(now).map(|due| if flies { Due::Now } else { due }));
            let due = match done {
                Ok(due) => {
                    self.failed = 0;
                    self.glide_ends();
                    due
                }
                Err(e) => {
                    self.carry_on(Err(e))?;
                    continue;
                }
            };
            if due == Due::Now {
                // moving: the next frame at the display's own pace
                let t = Instant::now();
                let ok = unsafe { DwmFlush() }.is_ok();
                if !ok || t.elapsed() < Duration::from_millis(1) {
                    std::thread::sleep(Duration::from_millis(4));
                }
                continue;
            }
            let mut until = self.look.min(second);
            for t in [self.toast_until, self.vol_shown, self.copied_until, self.oops_until, self.peek_until, self.phone.as_ref().map(|p| p.until)].into_iter().flatten() {
                until = until.min(t);
            }
            if let Some(t) = self.out_at {
                until = until.min(t + HOVER_OUT);
            }
            if let Some(e) = self.timer.end {
                // the next second it shows
                until = until.min(e).min(now + Duration::from_secs_f32(self.timer.left(now).fract() + 0.001));
            }
            if let (Some(s), Some(t)) = (self.facts.rec, self.take.as_ref().and_then(|t| t.since)) {
                until = until.min(t + Duration::from_secs(s as u64 + 1));
            }
            if self.vol_due.is_some() || self.app_due.is_some() {
                until = until.min(self.vol_sent + SEND_EVERY);
            }
            if self.facts.lists.typing {
                until = until.min(self.blinked + BLINK);
            }
            if self.bright_due.is_some() {
                until = until.min(self.bright_sent + BRIGHT_EVERY);
            }
            if self.gliding(now) {
                until = until.min(self.drawn_at + BARS_EVERY);
            }
            if let Some(a) = &self.alarm {
                until = until.min(a.next).min(a.until);
            }
            if due == Due::Wave {
                until = until.min(self.drawn_at + self.wave_step());
            }
            let wait = until.saturating_duration_since(Instant::now()).max(Duration::from_micros(500));
            unsafe {
                SetWaitableTimer(timer, &-(wait.as_nanos() as i64 / 100), 0, None, None, false)?;
                MsgWaitForMultipleObjectsEx(Some(&[timer]), INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            }
        }
    }

    /// Something Windows refused for a moment (a display coming or going, no memory left) doesn't end the
    /// notch: what it draws with is made again. The same again and again does.
    fn carry_on(&mut self, done: Result<()>) -> Result<()> {
        let Err(e) = done else { return Ok(()) };
        self.failed += 1;
        if self.failed > 5 {
            return Err(e);
        }
        std::thread::sleep(Duration::from_millis(50 << self.failed));
        if self.rescale().is_err() {
            // tried again with the next picture
            (self.dirty, self.shown) = (true, false);
        }
        Ok(())
    }

    // ---- prayers and reminders ----
    fn load_prayer(&mut self) {
        let adjust = self.features.get()["hijriAdjust"].as_i64().unwrap_or(0);
        self.prayer = Prayer::load(&self.dir, now_ms(), self.features.bool("asrHanafi"), adjust);
    }

    /// Other apps' notifications, from when they are first wanted.
    fn listen(&mut self) {
        if let Some(n) = &self.notes {
            n.set_enabled(self.features.bool("appNotify"));
        }
        if self.notes.is_none() && !self.trial.hidden && self.features.bool("appNotify") {
            nova_sys::notify::request();
            let n = AppNotify::new(self.ctx.clone());
            n.start();
            self.notes = Some(n);
        }
    }

    /// Windows' own pop-ups for the notifications the island shows: off while it runs, and as they were
    /// after. Only for the main version (a file "main" in its folder): it is a setting of Windows'.
    fn pop_ups(&self, running: bool) {
        // nor from the Store's package: what it writes to the registry stays its own
        if self.trial.hidden || startup::store() || !self.dir.join("main").exists() {
            return;
        }
        if running && self.features.bool("appNotify") {
            banners::hide(&banners::home());
        } else {
            banners::restore(&banners::home());
        }
    }

    /// Back from sleep, or the internet is back: the weather and the prayer times at once, after a
    /// moment for the Wi-Fi.
    pub(super) fn catch_up(&self) {
        let (weather, times) = (self.weather.clone(), self.times_file.clone());
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(5));
            weather.refresh_now();
            if let Some(t) = times {
                t.retry();
            }
        });
    }

    /// Settings changed something.
    fn settle(&mut self, now: Instant) {
        let found_by_itself = self.features.bool("autoLocation");
        let spot = |f: &Features| (f.bool("browserLine"), f.get()["browserSpot"].clone());
        let was = spot(&self.features);
        self.features = Features::load(Store::new(self.dir.clone()));
        let moves = spot(&self.features) != was;
        *self.ctx.features.lock().unwrap() = self.features.get();
        self.dots.store(self.features.bool("privacyDots"), std::sync::atomic::Ordering::Relaxed);
        self.facts.alerts = self.features.bool("prayerAlerts");
        self.facts.hush = self.features.bool("notifyMuted");
        theme::set(self.features.get()["theme"].as_str().unwrap_or("liquid"));
        theme::set_accent(self.features.get()["accent"].as_str().and_then(css_color));
        let three = self.features.get()["openLook"] != "card";
        let another = std::mem::replace(&mut self.three, three) != three;
        theme::set_classic(!three);
        (self.wings, self.glide) = (None, None);
        // beside a browser another way: from where it belongs
        if moves {
            if let Some(p) = self.home.take() {
                self.go_to(p);
            }
            self.line = false;
            self.land();
        }
        if set_sizes(&self.features) | another {
            self.resize();
        }
        theme::wear_closed(self.features.bool("closedTheme"));
        if names::choose(self.features.get()["teamName"].as_str().unwrap_or("")) && cfg!(feature = "store") {
            self.scene.forget_names();
        }
        self.facts.played = Played::parse(self.features.get()["closedSong"].as_str().unwrap_or(""));
        self.facts.face = Face::parse(self.features.get()["closedLook"].as_str().unwrap_or(""));
        self.dirty = true;
        // its font is the kit's, and what was made with the old kit goes with it
        let (k, (w, h)) = (self.place.k, self.place.size());
        if let Ok((kit, s)) = Kit::new(k).and_then(|kit| Surface::new(&kit, w, h, k).map(|s| (kit, s))) {
            (self.kit, self.s, self.glass_at, self.shown) = (kit, s, None, false);
            self.scene.renew();
        }
        prayer::H24.store(self.features.bool("clock24"), std::sync::atomic::Ordering::Relaxed);
        self.facts.time = clock();
        self.matches.follow(matches::Follow::load(&Store::new(self.dir.clone())));
        // the place too: saved by that process, told to this one's weather
        let place = Store::new(self.dir.clone()).load("location.json").unwrap_or(Value::Null);
        let was = self.weather.location_info();
        if place["lat"] != was["lat"] || place["lon"] != was["lon"] {
            self.weather.set_location(&place);
        }
        if !self.features.bool("autoLocation") {
            self.weather.forget_place();
        } else if !found_by_itself {
            self.weather.refresh_now();
        }
        self.load_prayer();
        match (listed(&self.features), self.facts.inbox.is_some()) {
            (true, false) => self.facts.inbox = Some(Default::default()),
            (false, true) => {
                if self.facts.tab == ALERTS {
                    self.select(now, 0);
                }
                self.facts.inbox = None;
                self.scene.keep_apps(&Default::default());
            }
            _ => {}
        }
        self.tell_count(now);
        self.listen();
        self.pop_ups(true);
        self.read_calendar();
        if let Some(t) = &self.times_file {
            t.refresh();
        }
        desktop::time_format(self.features.bool("clock24"));
        self.show_times();
        self.schedule(false);
        (self.sound_at, self.dirty) = (now - LOOK_EVERY, true);
    }

    /// The desktop's widgets, the current Notchy's own; with none there, nothing of theirs is made.
    fn show_widgets(&self) {
        desktop::show(&self.dir);
    }
    /// The calendar's link as Settings saved it: read from then on, and never before there is one.
    fn read_calendar(&mut self) {
        let url = Store::new(self.dir.clone()).load("calendar.json").and_then(|c| c["url"].as_str().map(str::to_string)).unwrap_or_default();
        if url == self.cal_url || self.trial.hidden {
            return;
        }
        match &self.calendar {
            Some(c) => {
                c.set_url(&url);
            }
            None => {
                let c = Calendar::new(self.ctx.clone());
                c.start();
                self.calendar = Some(c);
            }
        }
        self.cal_url = url;
    }

    /// The Settings window, a process of its own; the one that is open comes to the front.
    fn open_settings(&mut self) {
        if self.trial.hidden {
            return self.sent.push("settings".into());
        }
        unsafe {
            if let Ok(h) = FindWindowW(settings::CLASS, None) {
                if IsIconic(h).as_bool() {
                    let _ = ShowWindow(h, SW_RESTORE);
                }
                let _ = SetForegroundWindow(h);
                return;
            }
        }
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).arg("--settings").arg((self.hwnd.0 as isize).to_string()).arg(&self.dir).spawn();
        }
        // out of its way
        (self.pinned, self.hover) = (false, false);
    }

    /// Once a second: the prayer times, their alerts, and whether a reminder is due.
    fn second(&mut self, now: Instant) -> Result<()> {
        let ms = now_ms();
        let first = self.looked;
        self.looked = ms;
        if self.prayer.as_ref().is_none_or(|p| !p.holds(ms)) && (self.prayer.is_some() || (ms / 60e3) as u64 != (first / 60e3) as u64) {
            self.load_prayer();
        }
        self.show_times();
        self.show_matches();
        self.look_at_face(ms);
        self.look_at_ai(ms, first);
        self.over_game();
        self.slow_net(now);
        if self.facts.alerts {
            match self.prayer.as_ref().and_then(|p| p.call(first, ms)) {
                Some(prayer::Call::Now(name, at)) => {
                    if !self.trial.hidden {
                        prayer::chime();
                    }
                    self.call_to_prayer(now, name, at);
                }
                Some(prayer::Call::Soon(name, at)) => self.toast(now, Toast { label: format!("{name} بعد 10 دقائق"), value: at, ..Default::default() }, 5000),
                None => {}
            }
        }
        self.hear(now);
        self.look_for_update(now);
        self.tell_count(now);
        self.meet(now, ms);
        // apps that sent their first notification since: their pop-ups off too
        if (ms / 60e3) as u64 != (first / 60e3) as u64 && self.features.bool("appNotify") {
            self.pop_ups(true);
        }
        if ms >= self.remind_at && self.card.is_none() && self.features.bool("reminders") && !self.timer.focusing() && !self.quiet() && self.shown && self.mode < Mode::Toast {
            // the glass first, so the card doesn't come up without it
            if self.solid() || self.glass_at.is_some_and(|t| !self.glass_asked && now - t < Duration::from_millis(1500)) {
                self.show_card(now)?;
            } else if !self.glass_asked {
                self.ask_glass(now);
            }
        }
        Ok(())
    }

    /// The figures over a game, there only while it is in front and full screen.
    fn over_game(&mut self) {
        let front = unsafe { GetForegroundWindow() };
        if !self.full || !self.features.bool("gameStats") {
            if !self.trial.hidden {
                self.game = (0, None);
            }
        } else if self.game.0 != front.0 as isize {
            // on the game's own display
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = unsafe { GetMonitorInfoW(MonitorFromWindow(front, MONITOR_DEFAULTTONEAREST), &mut mi) };
            let r = mi.rcMonitor;
            self.game = (front.0 as isize, game::in_front(front).and_then(|pid| game::Over::new(self.kit_at_rest(), self.place.k, (r.left + (r.right - r.left) / 2, r.top), pid).ok()));
        }
        if let Some(g) = &mut self.game.1 {
            let _ = g.tick(&self.kit);
            if self.trial.hidden {
                self.sent.push(format!("{:?}", g.shown));
            }
        }
    }

    /// What the chosen look of the closed notch shows, once a second.
    fn look_at_face(&mut self, ms: f64) {
        let face = self.facts.face;
        let mut idle = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        let asleep = matches!(face, Face::Eyes | Face::Cat) && !self.trial.hidden && unsafe { GetLastInputInfo(&mut idle).as_bool() && (windows::Win32::System::SystemInformation::GetTickCount64() as u32).wrapping_sub(idle.dwTime) > ASLEEP_AFTER };
        let ring = (face == Face::Ring).then(|| {
            let next = self.prayer.as_ref().map(|p| p.view(ms, false));
            let near = next.and_then(|v| {
                let secs = v.left.split(':').fold(0, |n, p| n * 60 + p.parse::<u32>().unwrap_or(0));
                (secs <= 1800).then(|| ((100 - secs / 18) as f32 / 100.0, Rgba(255.0, 212.0, 121.0, 1.0), format!("{} {}", v.name, prayer::short(&v.left))))
            });
            let battery = self.facts.sys.bat.map(|(p, ac)| (p as f32 / 100.0, if ac { Rgba(48.0, 209.0, 88.0, 1.0) } else { Rgba(138.0, 180.0, 255.0, 1.0) }, String::new()));
            near.or(battery)
        }).flatten();
        let today = (face == Face::Match).then(|| self.facts.matches.as_ref()).flatten().filter(|m| m.ours && m.when.0 == "Today" && !m.live()).map(|m| {
            let [a, b] = &m.big.sides;
            let color = |s: &matches::Side| s.colors.first().copied().unwrap_or(Rgba(255.0, 255.0, 255.0, 1.0));
            (format!("{} - {} {}", a.short, b.short, m.when.1).trim_end().to_string(), [color(a), color(b)])
        });
        if (asleep, &ring, &today) != (self.facts.asleep, &self.facts.ring, &self.facts.today) {
            (self.facts.asleep, self.facts.ring, self.facts.today, self.dirty) = (asleep, ring, today, true);
        }
    }

    /// Claude's state, every other second and not under a full screen.
    fn look_at_ai(&mut self, ms: f64, first: f64) {
        if !self.features.bool("aiStatus") {
            self.ai_view = None;
        } else if !self.trial.hidden && !self.covered {
            if (ms / 2e3) as u64 != (first / 2e3) as u64 {
                self.ai.look(ms);
            }
            let v = self.ai.view(ms);
            self.say_ai(v);
        }
    }
    fn say_ai(&mut self, v: Option<ai::View>) {
        let state = |v: Option<ai::View>| v.map(|v| v.state);
        if state(v) != state(self.ai_view) {
            self.ai_rings = v.is_some_and(|v| v.state != ai::State::Working);
        }
        self.ai_view = v;
    }

    /// The alert of a prayer's time; with the adhan's sound on, it is there as long as the adhan.
    fn call_to_prayer(&mut self, now: Instant, name: &str, at: String) {
        let t = Toast { note: Note::Prayer, stays: true, label: format!("حان الآن موعد صلاة {name}"), value: at, ..Default::default() };
        let file = if self.features.bool("adhanSound") { call::file(name == "الفجر") } else { None };
        self.adhan = file.map(|f| (call::play(&f, self.trial.hidden && std::env::var_os("NT_LOUD").is_none()), t.clone()));
        self.toast(now, t, 9000);
    }
    /// While the adhan plays its alert stays, and comes back after another one: a click on it is what
    /// stops the sound. A file that can't be played leaves the alert its usual time.
    fn hear(&mut self, now: Instant) {
        let Some((sound, t)) = &self.adhan else { return };
        let (over, t, shown) = (sound.over(), t.clone(), self.facts.toast.note == Note::Prayer && self.toast_until.is_some());
        if over {
            self.adhan = None;
        } else if shown {
            // no shorter than it already is
            self.toast_until = self.toast_until.max(Some(now + Duration::from_millis(2500)));
        } else if self.toast_until.is_none() {
            self.toast(now, t, 2500);
        }
    }

    /// The Prayer tab's words and the Timer tab's days, worked out only while they are seen.
    fn show_times(&mut self) {
        // its own tab was looked at; without that tab, the open island is enough
        if self.mode == Mode::Open && (self.facts.tab == ALERTS || self.facts.inbox.is_none()) {
            self.count.seen();
            self.tell_count(Instant::now());
            if self.facts.inbox.as_mut().is_some_and(|v| v.tell(now_ms())) {
                self.dirty = true;
            }
        }
        if self.facts.tab == 2 && self.mode == Mode::Open {
            let t = unsafe { GetLocalTime() };
            let chips = timer::chips(&self.days, timer::days(t.wYear as i64, t.wMonth as i64, t.wDay as i64));
            let v = &mut self.facts.timer;
            if chips != v.chips {
                v.scroll = v.scroll.min(chips.len().saturating_sub(3));
                (v.chips, self.dirty) = (chips, true);
            }
        }
        if (self.facts.tab == 1 || self.facts.wide) && self.mode == Mode::Open {
            let v = self.prayer.as_ref().map(|p| p.view(now_ms(), self.features.bool("slidePrayer")));
            if v != self.facts.prayer {
                (self.facts.prayer, self.dirty) = (v, true);
            }
        }
    }

    /// The number on the closed notch, by what is new and what Settings says.
    fn tell_count(&mut self, now: Instant) {
        self.news = self.count.shown(now) > 0 && self.features.bool("notifyCount") && self.features.bool("appNotify");
    }

    /// Asks for the matches when they are due (not over a full screen: a game has the connection to
    /// itself), and shows them as they are at this minute.
    fn show_matches(&mut self) {
        let seen = self.facts.tab == MATCHES && self.mode == Mode::Open;
        if !self.trial.hidden && !self.full {
            if let Some(o) = self.matches.order(now_ms(), seen) {
                let (tx, hwnd) = (self.tx.clone(), self.hwnd.0 as isize);
                std::thread::spawn(move || {
                    let _ = tx.send(Event::Matches(o.run()));
                    let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), WAKE, WPARAM(0), LPARAM(0)) };
                });
            }
        }
        let mut v = self.matches.view(now_ms(), &self.zone);
        if let (Some(v), Some(was)) = (&mut v, &self.facts.matches) {
            v.at = if seen { was.at.min(v.rows.len().saturating_sub(MATCH_ROWS)) } else { 0 };
            v.goal = was.goal.clone();
        }
        if v != self.facts.matches {
            (self.facts.matches, self.dirty) = (v, true);
        }
        for (id, b) in &self.matches.crests {
            if !self.scene.has_crest(id) {
                self.scene.set_crest(&self.kit, id, b, self.place.k);
                self.dirty = true;
            }
        }
        for (id, b) in &self.matches.badges {
            if !self.scene.has_crest(id) {
                self.scene.set_name(id, b, self.place.k);
                self.dirty = true;
            }
        }
        if self.facts.matches.is_none() && self.facts.tab == MATCHES {
            self.select(Instant::now(), 0);
        }
    }

    /// The next song's banner is not shown over a goal's.
    fn show_goal(&mut self, now: Instant, g: Option<matches::Goal>) {
        self.show_matches();
        if let (Some(g), Some(v)) = (g, &mut self.facts.matches) {
            (v.goal, self.dirty) = (Some(g), true);
            self.party = (self.mode == Mode::Peek).then_some(now);
            self.peek_until = Some(now + Duration::from_secs(7));
            if !self.glass_asked && !self.solid() {
                self.ask_glass(now);
            }
        }
    }
    fn goal_shown(&self) -> bool {
        self.facts.matches.as_ref().is_some_and(|m| m.goal.is_some())
    }

    /// The closed island's words on the screen's side.
    fn show_side(&mut self) {
        if !self.place.pose.side() && !self.three && !self.bar_on() {
            return;
        }
        let t = unsafe { GetLocalTime() };
        let v = weather(&self.dir);
        let side = Side {
            // shortcut: English day names whatever Windows' language; the page asks Windows
            day: format!("{} {}", t.wDay, ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][t.wDayOfWeek as usize % 7]),
            sky: v.map(|v| system::sky(v["code"].as_i64().unwrap_or(3), v["isDay"] == true)),
            load: self.facts.sys.stats.as_ref().filter(|_| self.features.bool("slideStats")).map(|s| (s.cpu, s.ram)),
            next: self.prayer.as_ref().filter(|_| self.features.bool("slidePrayer")).map(|p| p.view(now_ms(), false)).map(|v| (v.name.to_string(), prayer::short(&v.left))),
        };
        if side != self.facts.side {
            (self.facts.side, self.dirty) = (side, true);
        }
    }

    fn toast(&mut self, now: Instant, t: Toast, ms: u64) {
        if self.trial.hidden {
            self.sent.push(format!("toast {} / {}", t.label, t.value));
        }
        self.party = t.matters().then_some(now);
        (self.facts.toast, self.dirty) = (t, true);
        self.toast_until = Some(now + Duration::from_millis(ms));
        self.act = None;
        // it comes with its glass
        if self.facts.toast.clear() && !self.glass_asked && !self.solid() && !self.covered && !self.away {
            self.ask_glass(now);
        }
    }

    // ---- recording the screen ----
    /// Starts with the choice of its part, or stops.
    fn record(&mut self, now: Instant) {
        if let Some(t) = &mut self.take {
            t.stop();
            (self.facts.rec, self.dirty) = (None, true);
            return;
        }
        let (tx, window) = (self.tx.clone(), self.hwnd.0 as isize);
        let tell = move |n| {
            let _ = tx.send(Event::Record(n));
            let _ = unsafe { PostMessageW(Some(HWND(window as *mut _)), WAKE, WPARAM(0), LPARAM(0)) };
        };
        match Take::start(tell) {
            Ok(t) => {
                // out of the video from its first picture
                grab::hide(self.hwnd, true);
                self.wings.iter().for_each(|v| v.hide());
                self.glide_stops();
                self.glide = None;
                self.take = Some(t);
            }
            Err(_) => self.recorded(now, record::News::Failed),
        }
    }
    fn recorded(&mut self, now: Instant, n: record::News) {
        if let record::News::On = n {
            if let Some(t) = self.take.as_mut().filter(|t| !t.stopped) {
                t.since = Some(now);
            }
            return;
        }
        grab::hide(self.hwnd, false);
        (self.facts.rec, self.dirty) = (None, true);
        let file = self.take.take().map(|t| t.file);
        match (n, file) {
            (record::News::Saved, Some(f)) => {
                self.toast(now, Toast { note: Note::Video, stays: true, label: "Video saved".into(), value: "Open".into(), ..Default::default() }, 9000);
                self.act = Some(Act::Video(f));
            }
            (record::News::Failed, _) => self.toast(now, Toast { note: Note::Words, label: "Couldn't record the screen".into(), ..Default::default() }, 4000),
            _ => {}
        }
    }
    /// The cursor is on the closed island's stop button (or right beside it).
    fn on_stop(&self, x: f32, y: f32) -> bool {
        let side = self.place.pose.side();
        self.mode == Mode::Compact && self.facts.rec.is_some() && stop_button(self.island(Instant::now()), side).inset(-6.0).has(x, y)
    }

    // ---- the timer ----
    /// Focus, break and long break, in minutes.
    fn lengths(&self) -> timer::Lengths {
        [("focusMin", 25.0), ("breakMin", 5.0), ("longBreakMin", 15.0)].map(|(k, d)| self.features.get()[k].as_f64().filter(|v| *v > 0.0).unwrap_or(d) as f32)
    }

    /// Something happens to the timer: its ring goes to the new place in .3s.
    fn change<T>(&mut self, now: Instant, f: impl FnOnce(&mut Timer, timer::Lengths) -> T) -> T {
        self.take_timer(now);
        let len = self.lengths();
        self.m.ring = Anim::new(self.facts.timer.part);
        let done = f(&mut self.timer, len);
        self.m.ring.go(now, self.part(now), 0.3, 0.0, [0.0, 0.0, 1.0, 1.0]);
        self.dirty = true;
        if self.trial.hidden {
            let t = &self.timer;
            self.sent.push(format!("timer {:.0} of {:.0} running {} {:?}", t.left(now), t.total, t.end.is_some(), t.phase));
        }
        done
    }

    fn part(&self, now: Instant) -> f32 {
        if self.timer.total > 0.0 { self.timer.left(now) / self.timer.total } else { 0.0 }
    }

    /// The timer as it is now, to what is drawn.
    fn take_timer(&mut self, now: Instant) {
        let part = if self.m.ring.moving(now) { self.m.ring.get(now) } else { self.part(now) };
        let (v, t) = (&mut self.facts.timer, &self.timer);
        (v.total, v.left, v.part, v.running, v.phase, v.round) = (t.total, t.left(now), part, t.end.is_some(), t.phase, t.round);
    }

    /// The timer's end, and the alarm it leaves.
    /// shortcut: the page's sparkles after a focus are left out (switched off in the settings), until Settings is brought over
    fn run_timer(&mut self, now: Instant) {
        if self.timer.end.is_some_and(|e| now >= e) {
            if let Some(done) = self.change(now, |t, len| t.tick(now, len)) {
                let (label, value, ms) = match done {
                    Done::Focus(min) => (format!("Focus {} done", self.timer.round), format!("Break {min:.0} min"), 4500),
                    Done::Break => ("Break over".into(), "Focus".into(), 30_000),
                    Done::Plain => ("Timer Done".into(), String::new(), 30_000),
                };
                self.toast(now, Toast { note: Note::Done, stays: done == Done::Break, label, value, ..Default::default() }, ms);
                self.alarm = Some(Alarm { until: now + ALARM, next: now, soft: matches!(done, Done::Focus(_)) });
            }
        }
        let Some(a) = &mut self.alarm else { return };
        if now >= a.until {
            self.stop_alarm();
        } else if now >= a.next {
            a.next = now + ALARM_EVERY;
            let soft = a.soft;
            self.shaken = Some(now);
            if self.trial.hidden {
                self.sent.push(format!("alarm {}", if soft { "soft" } else { "loud" }));
            } else if soft {
                prayer::play(&[(0.0, 784.0), (0.2, 988.0)], 0.2, 0.02, 0.6);
            } else {
                prayer::play(&[(0.0, 880.0), (0.22, 1108.0), (0.44, 1318.0)], 0.25, 0.02, 0.35);
            }
        }
    }

    /// Touched, or long enough: quiet, still, and the words that said so go too.
    fn stop_alarm(&mut self) {
        (self.alarm, self.shaken, self.dirty) = (None, None, true);
        if self.facts.toast.note == Note::Done {
            self.toast_until = None;
        }
    }

    // ---- sound ----
    /// Asks Windows to do it; a trial only notes it down.
    fn ask(&mut self, a: Ask) {
        if self.trial.hidden {
            match a {
                Ask::App(pid, v) => self.sent.push(format!("app {} {v:.2}", self.facts.sound.apps.iter().position(|a| a.pid == pid).unwrap_or(99))),
                Ask::Default(id) => self.sent.push(format!("default {}", self.facts.sound.devices.iter().flatten().position(|d| d.id == id).unwrap_or(99))),
                Ask::Mic => self.sent.push("mic".into()),
                Ask::Look => {
                    let _ = self.sound.send(a);
                }
            }
        } else {
            let _ = self.sound.send(a);
        }
    }

    /// What waits to be sent, and a new look at the apps while the tab is seen.
    fn run_sound(&mut self, now: Instant) {
        if now - self.vol_sent >= SEND_EVERY && (self.vol_due.is_some() || self.app_due.is_some()) {
            self.send_sound(now);
        }
        if self.facts.tab == 3 && self.mode == Mode::Open && now - self.sound_at >= LOOK_EVERY {
            self.sound_at = now;
            self.ask(Ask::Look);
        }
    }

    fn send_sound(&mut self, now: Instant) {
        self.vol_sent = now;
        if let Some(v) = self.vol_due.take() {
            self.command(format!("vol {v:.3}"));
        }
        if let Some((pid, v)) = self.app_due.take() {
            self.ask(Ask::App(pid, v));
        }
    }

    fn told(&mut self, now: Instant, t: Told) {
        match t {
            Told::Found(devices, apps) => {
                // a held app's slider keeps its place in the list
                if matches!(self.slide, Some(Target::App(_))) {
                    return;
                }
                let was = self.facts.sound.clone();
                self.facts.sound.take(devices, apps);
                self.dirty |= was != self.facts.sound && self.facts.tab == 3 && self.mode == Mode::Open;
            }
            Told::Mic(off, key) => {
                let changed = off != self.facts.mic_off;
                (self.facts.mic_off, self.dirty) = (off, true);
                if key || (changed && self.shown) {
                    let (note, label) = if off { (Note::MicOff, "Microphone muted") } else { (Note::MicOn, "Microphone on") };
                    self.toast(now, Toast { note, label: label.into(), value: "Ctrl+Alt+K".into(), ..Default::default() }, 2200);
                }
            }
        }
    }

    // ---- the Notes and Clipboard tabs ----
    fn show_lists(&mut self) {
        let v = &mut self.facts.lists;
        (v.notes, v.clips) = (self.lists.notes(), self.lists.clips());
        v.copied.clear();
        v.full = None;
        v.scroll = [v.scroll[0].min(v.notes.len().saturating_sub(3)), v.scroll[1].min(v.clips.len().saturating_sub(3))];
        self.dirty = true;
    }

    /// The keyboard to the island while a note is written, then back to where it was.
    fn type_here(&mut self, now: Instant, on: bool) {
        if on == self.facts.lists.typing {
            return;
        }
        (self.facts.lists.typing, self.facts.lists.caret, self.blinked, self.dirty) = (on, on, now, true);
        if self.trial.hidden {
            return;
        }
        unsafe {
            let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            let quiet = WS_EX_NOACTIVATE.0 as isize;
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, if on { ex & !quiet } else { ex | quiet });
            let front = GetForegroundWindow();
            if on {
                self.keys_from = front.0 as isize;
                let _ = SetForegroundWindow(self.hwnd);
                let _ = SetFocus(Some(self.hwnd));
            } else if front == self.hwnd {
                let _ = SetForegroundWindow(HWND(self.keys_from as *mut _));
            }
        }
    }

    fn done_noting(&mut self, now: Instant) {
        self.type_here(now, false);
        if std::mem::take(&mut self.noting) {
            (self.pinned, self.hover) = (false, false);
        }
    }

    fn put_copy(&mut self, text: &str) -> bool {
        if self.trial.hidden {
            self.sent.push(format!("copy {} letters", text.chars().count()));
            return true;
        }
        // its own copies are not news
        self.lists.known(text.into());
        copy_text(self.hwnd, text).is_ok()
    }

    /// A key while a note is written.
    fn key(&mut self, now: Instant, vk: VIRTUAL_KEY) {
        let held = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
        let (ctrl, shift) = (held(VK_CONTROL) && !held(VK_MENU), held(VK_SHIFT));
        let form = self.facts.tab == 2;
        if form && self.form_key(now, vk, shift) {
            (self.facts.lists.caret, self.blinked, self.dirty) = (true, now, true);
            return;
        }
        let (f, most) = if form { (&mut self.facts.timer.form.name, DAY_LENGTH) } else { (&mut self.facts.lists.write, NOTE_LENGTH) };
        let back = rtl(&f.text);
        match vk {
            VK_LEFT => f.key(if back { Key::Right } else { Key::Left }, shift),
            VK_RIGHT => f.key(if back { Key::Left } else { Key::Right }, shift),
            VK_HOME => f.key(Key::Home, shift),
            VK_END => f.key(Key::End, shift),
            VK_BACK => f.key(Key::Back, false),
            VK_DELETE => f.key(Key::Delete, false),
            VK_A if ctrl => f.all(),
            VK_V if ctrl => f.insert(&nova_sys::clip::read_text(), most),
            VK_C | VK_X if ctrl && !f.selected().is_empty() => {
                let text = f.text[f.selected()].to_string();
                if vk == VK_X {
                    f.insert("", most);
                }
                self.put_copy(&text);
            }
            VK_ESCAPE => return self.done_noting(now),
            VK_RETURN => {
                let text = f.text.trim().to_string();
                if text.is_empty() {
                    return;
                }
                *f = Default::default();
                self.lists.add(&text, now_ms());
                self.show_lists();
                if self.noting {
                    self.done_noting(now);
                }
            }
            _ => return,
        }
        (self.facts.lists.caret, self.blinked, self.dirty) = (true, now, true);
    }

    /// A key the new day's form takes itself: all but the writing of its name.
    /// shortcut: Tab goes round the name and the date, not to Add (Enter adds), as long as no other button takes keys
    fn form_key(&mut self, now: Instant, vk: VIRTUAL_KEY, shift: bool) -> bool {
        let f = &mut self.facts.timer.form;
        match vk {
            VK_ESCAPE => {
                *f = Default::default();
                self.type_here(now, false);
            }
            VK_RETURN => self.add_day(now),
            VK_TAB => f.go((f.at + if shift { 3 } else { 1 }) % 4),
            _ if f.at == 0 => return false,
            VK_LEFT => f.go((f.at - 1).max(1)),
            VK_RIGHT => f.go(f.at + 1),
            VK_UP | VK_DOWN => f.step(vk == VK_UP, unsafe { GetLocalTime() }.wYear as u32),
            VK_BACK | VK_DELETE => f.clear(),
            _ => {}
        }
        true
    }
    fn add_day(&mut self, now: Instant) {
        let Some(day) = self.facts.timer.form.day() else { return };
        self.days.push(day);
        self.days.sort_by(|a, b| a.1.cmp(&b.1));
        timer::save(&self.dir, &self.days);
        self.facts.timer.form = Default::default();
        self.type_here(now, false);
        self.show_times();
        self.dirty = true;
    }
    fn open_month(&mut self) {
        if self.month.is_some() {
            return self.close_month();
        }
        let ((x, y), k) = (form_month(Rect::new((WIN_W - OPEN.0) / 2.0, 0.0, OPEN.0, OPEN.1)), self.s.k);
        if !self.trial.hidden {
            let mut p = POINT { x: (x * k) as i32, y: (y * k) as i32 };
            let _ = unsafe { ClientToScreen(self.hwnd, &mut p) };
            let at = self.s.at.get();
            (p.x, p.y) = (p.x + at.0, p.y + at.1 - (self.card_up() * k) as i32);
            self.month = month::Month::open(self.hwnd, (p.x, p.y), k, self.facts.timer.form.date);
        }
    }
    /// The keys go back to the form.
    fn close_month(&mut self) {
        if self.month.take().is_some() && self.facts.lists.typing {
            unsafe {
                let _ = SetForegroundWindow(self.hwnd);
                let _ = SetFocus(Some(self.hwnd));
            }
        }
    }

    fn open_clip(&mut self, i: usize) {
        let Some((text, _)) = self.lists.clip(i) else { return };
        let chars = text.chars().count();
        // shortcut: only the first 4000 letters are shown (copying takes all), draw the seen lines alone if more is ever needed
        self.facts.lists.full = Some(lists::Full { at: i, text: text.chars().take(4000).collect::<String>().replace('\r', ""), chars, ..Default::default() });
        self.dirty = true;
    }

    // ---- the System tab ----
    fn run_numbers(&mut self, now: Instant) {
        let seen = (self.facts.tab == 4 && self.mode == Mode::Open && !self.covered, self.full, self.place.pose.side() && !self.covered && self.features.bool("slideStats"));
        if seen != self.seen_now {
            self.seen_now = seen;
            let _ = self.seen.send(seen);
        }
        if let Some(b) = self.bright_due.filter(|_| now - self.bright_sent >= BRIGHT_EVERY) {
            (self.bright_due, self.bright_sent) = (None, now);
            self.command(format!("bright {b}"));
        }
    }

    /// The System tab's bars are on their way to new numbers.
    fn gliding(&self, now: Instant) -> bool {
        self.mode == Mode::Open && self.facts.tab == 4 && self.m.loads.iter().any(|a| a.moving(now))
    }

    fn load(&mut self, now: Instant, i: usize, to: f32) {
        // shown as whole percents, as its number is
        self.m.loads[i].go(now, (to * 100.0).round() / 100.0, 0.8, 0.0, OUT);
    }

    fn number(&mut self, now: Instant, n: system::Told) {
        let was = self.facts.sys.clone();
        match n {
            system::Told::Stats(s) => {
                self.load(now, 0, s.cpu);
                self.load(now, 2, s.ram);
                self.facts.sys.stats = Some(s);
                self.show_side();
            }
            system::Told::Gpu(load, temp) => {
                self.load(now, 1, load);
                self.facts.sys.gpu = Some((load, temp));
                if temp >= HOT && self.hot_at.is_none_or(|t| now - t > HOT_AGAIN) {
                    self.hot_at = Some(now);
                    self.toast(now, Toast { note: Note::Hot, label: format!("The graphics card is hot: {}°C", temp.round()), value: format!("{}%", (load * 100.0).round()), ..Default::default() }, 6000);
                }
            }
            system::Told::Used(used) => {
                let new = |i: usize| used[i].iter().filter(|a| !was.used[i].contains(a)).cloned().collect::<Vec<_>>().join(", ");
                let (mic, cam) = (new(0), new(1));
                if !cam.is_empty() {
                    self.toast(now, Toast { note: Note::CamUsed, label: format!("{cam} is using the camera"), ..Default::default() }, 3200);
                } else if !mic.is_empty() {
                    self.toast(now, Toast { note: Note::MicUsed, label: format!("{mic} is using the microphone"), ..Default::default() }, 3200);
                }
                if !mic.is_empty() || !cam.is_empty() {
                    self.m.dot = Anim::new(0.0);
                    self.m.dot.go(now, 1.0, 0.5, 0.0, SPRING);
                }
                (self.facts.sys.used, self.dirty) = (used, true);
            }
        }
        self.dirty |= was != self.facts.sys && self.mode == Mode::Open && self.facts.tab == 4;
    }

    fn in_the_back(&self, work: impl FnOnce() -> Event + Send + 'static) {
        let (tx, window) = (self.tx.clone(), self.hwnd.0 as isize);
        std::thread::spawn(move || {
            let _ = tx.send(work());
            let _ = unsafe { PostMessageW(Some(HWND(window as *mut _)), WAKE, WPARAM(0), LPARAM(0)) };
        });
    }

    /// The Memory card's button.
    fn boost(&mut self) {
        if self.facts.sys.boost == system::Boost::Busy {
            return;
        }
        // a hidden trial cleans only a folder it was given, and leaves the programs alone
        let (folder, programs) = if self.trial.hidden { (std::env::var_os("NOTCHY_BOOST_DIR").map(Into::into), false) } else { (crate::boost::temp_folder(), true) };
        (self.facts.sys.boost, self.boost_until, self.dirty) = (system::Boost::Busy, None, true);
        self.in_the_back(move || Event::Boosted(crate::boost::run(folder, programs)));
    }

    fn boosted(&mut self, now: Instant, d: crate::boost::Done) {
        if self.trial.hidden {
            self.sent.push(format!("boosted {}", d.said));
        }
        self.load(now, 2, d.ram);
        if let Some(n) = &mut self.facts.sys.stats {
            n.ram = d.ram;
        }
        (self.facts.sys.boost, self.boost_until, self.dirty) = (system::Boost::Done { was: d.was, said: d.said }, Some(now + Duration::from_secs(10)), true);
    }

    /// The user's own change of the volume: shown at once, and what the system says is left aside for a moment.
    fn set_volume(&mut self, now: Instant, v: f32) {
        (self.facts.vol, self.facts.muted, self.dirty) = ((v.clamp(0.0, 1.0) * 100.0).round() / 100.0, false, true);
        self.vol_until = now + Duration::from_millis(900);
        self.vol_due = Some(self.facts.vol);
    }

    /// The volume's bar in the notch: it goes on from where it is.
    fn show_volume(&mut self, now: Instant) {
        let f = &self.facts;
        let (to, value) = if f.muted { (0.0, "Muted".into()) } else { (f.vol, format!("{:.0}%", f.vol * 100.0)) };
        self.m.level.go(now, to, 0.15, 0.0, OUT);
        let level = self.m.level.get(now);
        self.toast(now, Toast { note: Note::Volume, value, level, ..Default::default() }, 1600);
    }

    /// The held slider follows the mouse.
    fn slide_to(&mut self, now: Instant, x: f32) {
        let Some(t) = self.slide else { return };
        let v = self.bar_along(t, x).unwrap_or_else(|| along_slider(t, &self.facts.sound, x));
        if let Target::App(i) = t {
            if let Some(a) = self.facts.sound.apps.get_mut(i) {
                (a.vol, self.dirty) = (v, true);
                self.app_due = Some((a.pid, v));
            }
        } else if t == Target::Bright {
            self.set_level(now, t, v);
        } else {
            self.set_volume(now, v);
        }
    }

    /// Quiet hours may go past midnight.
    fn quiet(&self) -> bool {
        let f = self.features.get();
        let at = |k: &str, d: i64| f[k].as_i64().unwrap_or(d);
        let (t, from, to) = (unsafe { GetLocalTime() }, at("quietFrom", 1380), at("quietTo", 420));
        let m = t.wHour as i64 * 60 + t.wMinute as i64;
        f["quietHours"] == true && if from <= to { m >= from && m < to } else { m >= from || m < to }
    }

    /// The next reminder's time; one already set outlives a restart unless `anew`.
    fn schedule(&mut self, anew: bool) {
        let every = self.features.get()["remindEvery"].as_f64().filter(|v| *v > 0.0).unwrap_or(5.0) * 60e3;
        let (file, ms) = (self.dir.join("remind-at.txt"), now_ms());
        let kept = std::fs::read_to_string(&file).ok().and_then(|s| s.trim().parse::<f64>().ok()).filter(|t| !anew && *t > ms && *t - ms <= every);
        self.remind_at = kept.unwrap_or(ms + every);
        let _ = std::fs::write(file, format!("{:.0}", self.remind_at));
    }

    fn show_card(&mut self, now: Instant) -> Result<()> {
        let on = |i: &card::Item| self.features.bool(["remindAyah", "remindDhikr", "remindDua"][i.kind as usize]);
        self.bag.retain(on);
        if self.bag.is_empty() {
            let mut all = card::items();
            if all.iter().any(on) {
                all.retain(on);
            }
            // shuffled
            let mut r = now_ms() as u64 | 1;
            for i in (1..all.len()).rev() {
                r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                all.swap(i, (r >> 33) as usize % (i + 1));
            }
            self.bag = all;
        }
        let Some(item) = self.bag.pop() else { return Ok(()) };
        self.lay_card(item)?;
        let whole = self.features.get()["remindFor"].as_f64().filter(|v| *v > 0.0).unwrap_or(30.0) as f32;
        (self.card, self.card_cursor, self.counted) = (Some((whole, whole)), self.cursor(), now);
        (self.facts.copied, self.facts.paused, self.dirty) = (false, false, true);
        Ok(())
    }

    /// The card's words and its height, at the display's scale.
    fn lay_card(&mut self, item: card::Item) -> Result<()> {
        let k = self.place.k;
        let left = ((WIN_W - card::WIDTH) / 2.0 * k + 0.001).round() / k;
        let c = Card::new(self.kit_at_rest(), item, k, ((left + 22.0) * k).fract())?;
        self.card_h = c.h;
        self.scene.set_card(Some(c));
        Ok(())
    }

    fn hide_card(&mut self) {
        self.card = None;
        // it doesn't spring open under the cursor when the card leaves
        self.hover = false;
        self.schedule(true);
    }

    /// The card's time runs, but not while it is being read; alerts end.
    fn count_down(&mut self, now: Instant) {
        let dt = (now - std::mem::replace(&mut self.counted, now)).as_secs_f32();
        let reading = self.active && self.mode == Mode::Card && self.cursor() != self.card_cursor;
        if let Some((left, _)) = &mut self.card {
            if !reading {
                *left -= dt;
            }
            let over = *left <= 0.0;
            if reading != self.facts.paused {
                (self.facts.paused, self.dirty) = (reading, true);
            }
            if over {
                self.hide_card();
            }
        }
        if self.toast_until.is_some_and(|t| now >= t) {
            self.toast_until = None;
        }
        self.look_at_phone(now);
        if self.peek_until.is_some_and(|t| now >= t) {
            self.peek_until = None;
        }
        if self.vol_shown.is_some_and(|t| now >= t) {
            (self.vol_shown, self.dirty) = (None, true);
        }
        if self.oops_until.is_some_and(|t| now >= t) {
            (self.oops_until, self.facts.oops, self.dirty) = (None, None, true);
        }
        if self.boost_until.is_some_and(|t| now >= t) {
            (self.boost_until, self.facts.sys.boost, self.dirty) = (None, system::Boost::Idle, true);
        }
        if self.copied_until.is_some_and(|t| now >= t) {
            (self.copied_until, self.facts.copied, self.dirty) = (None, false, true);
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
            Event::Numbers(n) => self.number(Instant::now(), n),
            Event::Sound(t) => self.told(Instant::now(), t),
            Event::Matches(n) => {
                let g = self.matches.news(n, now_ms());
                self.show_goal(Instant::now(), g);
            }
            Event::Record(n) => self.recorded(Instant::now(), n),
            Event::Phone(n) => self.phoned(Instant::now(), n),
            Event::Files(l) => self.to_phone(Instant::now(), l),
            Event::Update(n) => self.update_news(Instant::now(), n),
            Event::Boosted(d) => self.boosted(Instant::now(), d),
            Event::Service(what, v) => self.service(Instant::now(), &what, &v),
            Event::Copied(text) => self.copied(Instant::now(), text),
            Event::Shot(p, tall) => self.shot(Instant::now(), p, tall),
            Event::Glass(g) => {
                self.glass_asked = false;
                if let Some(mut all) = g {
                    let g = all.remove(0);
                    self.wing_glass(all);
                    if let Some(g) = &mut self.glide {
                        (g.fresh[0], g.wings) = (false, [false; 2]);
                    }
                    if self.scene.no_glass() || !self.clear() {
                        self.fade = 0;
                        self.scene.set_glass(Some(g));
                        self.dirty |= self.clear() || (theme::now().is_some() && !theme::black_closed());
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
        let first = !self.song.has;
        (self.song, self.song_at) = (m, now);
        if changed {
            self.lines.clear();
            if !first && self.song.has && !self.song.title.is_empty() && !self.song.front && self.features.bool("trackPeek") && !(self.goal_shown() && self.peek_until.is_some()) {
                if let Some(m) = &mut self.facts.matches {
                    m.goal = None;
                }
                // it comes with its glass
                self.peek_until = Some(now + Duration::from_millis(3200));
                if !self.glass_asked && !self.solid() {
                    self.ask_glass(now);
                }
            }
            if self.song.has {
                self.scene.set_art(Art::placeholder(&self.kit, &format!("{}{}", self.song.title, self.song.app), self.place.k)?);
                // no lyrics in the Store's package: they are their owners'
                if !self.song.title.is_empty() && !startup::store() {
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
                let (vol, muted) = (vol as f32, v["muted"] == true);
                let changed = self.vol_known && ((vol - self.facts.vol).abs() > 0.004 || muted != self.facts.muted);
                self.dirty |= vol != self.facts.vol || muted != self.facts.muted;
                (self.facts.vol, self.facts.muted, self.vol_known) = (vol, muted, true);
                if changed && !(self.mode == Mode::Open && (self.facts.tab == 0 || self.facts.wide)) && self.features.bool("hudVolume") {
                    self.show_volume(now);
                }
            }
        }
        if let Some(b) = v["bright"].as_i64() {
            let b = (b >= 0).then_some(b);
            if b.is_none() || now >= self.bright_until {
                let changed = b.is_some() && self.facts.sys.bright.is_some() && b != self.facts.sys.bright;
                self.dirty |= b != self.facts.sys.bright && self.mode == Mode::Open && (self.facts.tab == 4 || self.facts.wide || self.facts.bar.is_some());
                self.facts.sys.bright = b;
                if changed && self.mode != Mode::Open && self.features.bool("hudBrightness") {
                    let to = b.unwrap_or(0);
                    self.m.level.go(now, to as f32 / 100.0, 0.15, 0.0, OUT);
                    self.toast(now, Toast { note: Note::Bright, value: format!("{to}%"), level: self.m.level.get(now), ..Default::default() }, 1600);
                }
            }
        }
        if let Some(p) = v["bat"].as_i64() {
            let bat = (p >= 0).then_some((p, v["ac"] == true));
            let was = self.facts.sys.bat;
            if bat != was {
                self.dirty |= self.mode == Mode::Open && self.facts.tab == 4;
                self.facts.sys.bat = bat;
            }
            self.load(now, 3, bat.map_or(1.0, |b| b.0 as f32 / 100.0));
            self.battery(now, was, bat);
        }
        let px = |k: &str| v["browser"][k].as_i64().unwrap_or(0) as i32;
        // (hidden, only a made-up one: what is really in front doesn't count)
        self.browser = if self.trial.hidden { self.browser } else { v["browser"].is_object().then(|| RECT { left: px("x"), top: px("y"), right: px("x") + px("w"), bottom: px("y") + px("h") }) };
        if let Some(n) = v["clip"].as_f64() {
            // private copies (from password managers) are never read, and a trial reads none
            let new = self.copies.replace(n).is_some_and(|was| was != n) && v["clipPriv"] != true && !self.trial.hidden;
            if new {
                self.read_copy();
            }
        }
        self.keyboard(now, v);
        self.share_keys();
        self.full = v["fs"] == true && self.features.bool("hideFullscreen") && !self.trial.hidden;
        // a film on the second display leaves the island on the first
        self.screened = v["fs"] == true && v["fsOn"].as_i64() == Some(unsafe { MonitorFromPoint(POINT { x: self.place.left, y: self.place.top }, MONITOR_DEFAULTTONEAREST) }.0 as i64);
        self.covered = self.full && self.screened;
        let rec = v["rec"] == true;
        self.dirty |= rec != self.recording;
        self.recording = rec;
        self.take_song();
        self.keep_on_top();
        Ok(())
    }

    /// On a keyboard that writes with one of the shortcuts, that one is let go: the letter comes first.
    fn share_keys(&mut self) {
        let layout = unsafe { GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None)) };
        if layout.is_invalid() || std::mem::replace(&mut self.layout, layout) == layout {
            return;
        }
        for (id, key) in KEYS.into_iter().take(if self.trial.hidden { 1 } else { 4 }) {
            // one that is held already stays
            let _ = unsafe { if writes(key, layout) { UnregisterHotKey(Some(self.hwnd), id) } else { RegisterHotKey(Some(self.hwnd), id, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, key as u32) } };
        }
    }

    /// The song's words and state to what is drawn.
    fn take_song(&mut self) {
        let now = Instant::now();
        let (f, s) = (&mut self.facts, &self.song);
        let next = Facts { app: song::app_name(&s.app), has: s.has, title: if s.title.is_empty() { "Unknown".into() } else { s.title.clone() }, artist: s.artist.clone(), playing: s.playing, dur: s.dur, browser: s.in_browser(), ..f.clone() };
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
            self.dirty |= self.mode == Mode::Open && self.facts.tab == 0;
        }
    }

    /// Another app came to the front: a full-screen viewer can take the topmost place (island.rs).
    fn keep_on_top(&mut self) {
        let fg = unsafe { GetForegroundWindow() }.0 as isize;
        if std::mem::replace(&mut self.front, fg) != fg && self.shown && !self.trial.hidden && self.month.is_none() {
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
        let (p, own) = (self.mouse.unwrap_or(p), self.spot());
        self.inward(p.x - own.x(), p.y - own.y())
    }
    /// A device pixel of the window in the island's own px, as its words are placed.
    fn inward(&self, x: i32, y: i32) -> (f32, f32) {
        let now = Instant::now();
        let (at, unit) = (self.s.at.get(), self.unit(now));
        // moved by Windows, it isn't where this window's own picture is
        if let Some((left, top)) = self.glide_at(now) {
            return ((x as f32 - left) / unit + self.island(now).x, (y as f32 - top) / unit);
        }
        ((x as f32 - at.0 as f32 - WIN_W / 2.0 * self.s.k) / unit + WIN_W / 2.0, (y - at.1) as f32 / unit)
    }

    // ---- the open island's scale ----
    /// How big the open island is beside the closed one's scale. All of it goes by this: its three
    /// pieces, their places, the mouse and the glass. The bar over a browser goes with the closed notch.
    fn open_zoom(&self) -> f32 {
        if self.bar_on() { 1.0 } else { rest(sizes(self.home.is_some())) }
    }
    /// How much bigger the island is now for the mouse on it.
    fn swollen(&self, now: Instant) -> f32 {
        let rest = self.open_zoom();
        1.0 + (grown(rest) / rest - 1.0) * self.m.grow.get(now)
    }
    /// Device pixels in one px of what the island shows now.
    fn unit(&self, now: Instant) -> f32 {
        self.place.k * if self.mode == Mode::Open { self.open_zoom() * self.swollen(now) } else { 1.0 }
    }
    /// For what is made once and shown at the closed island's scale.
    fn kit_at_rest(&self) -> &Kit {
        self.kit.at(self.place.k);
        &self.kit
    }

    /// Its place now: as the thin line over a browser's tabs it is on the screen's top edge.
    fn spot(&self) -> Place {
        if self.line && !self.place.pose.side() { Place { down: 0.0, pose: Pose::Top, ..self.place } } else { self.place }
    }

    fn island(&self, now: Instant) -> Rect {
        let by = self.swollen(now) * self.place.k / self.unit(now);
        let w = self.m.w.get(now) * by;
        Rect::new(WIN_W / 2.0 - w / 2.0, 0.0, w, self.m.h.get(now) * by)
    }

    /// core.rs poll_cursor and update_line
    fn poll(&mut self, now: Instant) {
        if self.press.is_some() {
            // let go of where this window didn't hear it
            if unsafe { GetCapture() } == self.hwnd {
                return;
            }
            self.drop(now);
        }
        self.update_line(now);
        if !self.shown {
            return;
        }
        let (x, y) = self.cursor();
        // another window took the keyboard
        let front = unsafe { GetForegroundWindow() };
        if self.facts.lists.typing && !self.trial.hidden && front != self.hwnd && self.month.as_ref().is_none_or(|m| m.0 != front) {
            self.type_here(now, false);
            self.month = None;
        }
        self.aside = self.facts.kept && !self.trial.hidden && unsafe { FindWindowW(settings::CLASS, None) }.is_ok_and(|h| h == front);
        // out of a browser's way it waits as the line does, but a press on it is meant for it
        let (docked, slow) = (self.home.is_some(), self.is_line() || self.home.is_some());
        let line = self.is_line() && !docked;
        let moved = self.pace.see(now, (x, y), if slow { STILL } else { CALM });
        let r = self.with_card(self.with_wings(self.island(now)));
        let (fx, fy) = ((r.x - x).max(x - r.x - r.w).max(0.0), (r.y - y).max(y - r.y - r.h).max(0.0));
        self.far = fx.hypot(fy) > 400.0;
        // a mouse on its way here is seen at the display's own pace; one that rests costs nothing more
        if moved && !self.active && fx.hypot(fy) < 120.0 {
            self.look = now + Duration::from_millis(16);
        }
        // the eyes look to the side the mouse is on: a new picture only when that changes
        if self.facts.face == Face::Eyes && self.mode == Mode::Idle {
            let gaze = ((x - r.x - r.w / 2.0) / 150.0).clamp(-1.0, 1.0).round() as i8;
            self.dirty |= gaze != std::mem::replace(&mut self.facts.gaze, gaze);
        }
        // an alert or a card is there to be clicked: it takes the mouse at once
        let clickable = self.mode == Mode::Card || (self.mode == Mode::Toast && self.facts.toast.stays);
        let pad = if self.active { 8.0 } else if self.is_line() { 6.0 } else { 2.0 };
        if fx > pad || fy > pad || (self.trial.hidden && self.mouse.is_none()) {
            if !self.active && self.inside.is_some() {
                self.warm(0);
            }
            (self.inside, self.leave, self.rest) = (None, false, None);
            self.set_touch(false);
            self.set_active(now, false);
        } else if self.on_stop(x, y) {
            // it is there to be pressed: the island stays shut
            self.inside = None;
            self.set_touch(true);
        } else if !self.leave {
            let arrived = self.inside.is_none();
            let since = *self.inside.get_or_insert(now);
            // what it saw at the last visit may be gone
            if arrived {
                self.glass_at = None;
            }
            // a click (or a drag) on the tab under the line: the mouse is there for that
            if line && !self.active && pressed(arrived) {
                (self.inside, self.leave) = (None, true);
                return;
            }
            // it slipped off for a moment: the island is still open, or on its way closed
            let back = !self.active && (self.out_at.is_some() || (self.closing && self.mode <= Mode::Compact && self.m.w.get(now) > 260.0));
            let resting = !clickable && self.rest.is_some_and(|t| now < t);
            let click = !line && !self.touch && unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } as u16 & 0x8000 != 0;
            self.set_touch(!line);
            let opens = self.pace.opens(since, slow);
            if let Some(t) = opens.filter(|t| !self.active && *t > now) {
                // the last stretch of the wait: the line by a browser's tabs waits longer than the notch
                if t - now <= HOVER_INTENT {
                    self.warm((t - now).as_millis() as u64 + MOVE_MS);
                }
                self.look = self.look.min(t);
            }
            if let Some(t) = self.rest.filter(|t| !self.active && *t > now) {
                self.look = self.look.min(t);
            }
            if !self.active && (back || (!resting && (clickable || click || opens.is_some_and(|t| now >= t)))) {
                self.set_active(now, true);
            }
        }
        // it answers the mouse at once (not while recording: its Stop button would move away)
        self.m.touched = self.touch && self.inside.is_some() && !self.active && self.facts.rec.is_none();
        let over = if self.active && self.mode >= Mode::Card { self.hit(x, y) } else { None };
        self.set_over(now, over);
        // shortcut: a moving theme's effect is made for one size, so the middle piece doesn't grow under it; make the effect at both sizes for that
        let on = self.wings.is_some() && self.active && !theme::moving() && self.mode == Mode::Open && self.island(now).has(x, y);
        self.m.grow.go(now, on as u8 as f32, if self.mode == Mode::Open { 0.32 } else { 0.28 }, 0.0, QUART);
        self.wing_poll(now);
        if self.inside.is_some() || self.mode == Mode::Open {
            self.hatch();
        }
        if self.inside.is_some() && self.mode <= Mode::Compact {
            self.glide_ready(now, self.mode);
        } else {
            self.glide_rests();
        }
        // the glass is taken as the cursor arrives, so it is ready when the island opens
        // (closed, only another theme lets it through: less often)
        let seen = self.clear() || self.inside.is_some();
        if (seen || (theme::now().is_some() && !theme::black_closed() && !self.is_line())) && !self.solid() && !self.glass_asked && self.glass_at.is_none_or(|t| now - t >= if seen { GLASS_EVERY } else { 3 * GLASS_EVERY }) {
            self.ask_glass(now);
        }
        // a moving theme's first picture is ready too
        if seen && self.scene.fx.is_none() {
            self.stage(now);
        }
    }

    /// On battery the processor has slowed down by the time the island is to open or close, and its
    /// frames took 30 to 60 ms instead of 4. One core kept busy for the way brings it back to speed.
    /// 0 lets it rest at once.
    fn warm(&self, ms: u64) {
        // kept open, it goes nowhere as the mouse comes and leaves
        if ms > 0 && self.mode == Mode::Open && self.kept_open() {
            return;
        }
        static UNTIL: AtomicU64 = AtomicU64::new(0);
        let now = unsafe { GetTickCount64() };
        let to = if ms == 0 { 0 } else { now + ms };
        let was = UNTIL.swap(to, Relaxed);
        if was > now || to == 0 || !self.facts.sys.bat.is_some_and(|b| !b.1) {
            return;
        }
        // at normal priority: below it Windows keeps the core slow, as for work that can wait
        std::thread::spawn(|| {
            while unsafe { GetTickCount64() } < UNTIL.load(Relaxed) {
                std::hint::spin_loop();
            }
        });
    }

    fn hit(&self, x: f32, y: f32) -> Option<Target> {
        let r = Rect::new((WIN_W - OPEN.0) / 2.0, 0.0, OPEN.0, OPEN.1);
        match self.mode {
            Mode::Card => Scene::card_hit(x, y),
            Mode::Open if self.facts.bar.is_some() => self.bar_hit(x, y),
            Mode::Open => Places::new(&self.kit, r, &self.facts, &tab_looks(self.facts.tab)).hit(&self.kit, &self.facts, x, y),
            _ => None,
        }
    }

    fn set_active(&mut self, now: Instant, on: bool) {
        if on == self.active {
            return;
        }
        self.active = on;
        self.warm(if on { MOVE_MS } else { HOVER_OUT.as_millis() as u64 + MOVE_MS });
        self.take_mouse();
        if on {
            (self.hover, self.out_at) = (true, None);
        } else {
            self.out_at = Some(now);
            // it closes in a moment: nothing is left to draw then
            if self.mode == Mode::Open {
                self.glide_ready(now, self.mode);
            }
            self.slide = None;
            (self.seek, self.down) = (None, None);
        }
    }

    fn set_touch(&mut self, on: bool) {
        if std::mem::replace(&mut self.touch, on) != on {
            self.take_mouse();
        }
    }
    /// The mouse to the island, or through it to what is behind.
    fn take_mouse(&self) {
        unsafe {
            let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            let t = WS_EX_TRANSPARENT.0 as isize;
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, if self.active || self.touch { ex & !t } else { ex | t });
        }
    }

    fn set_over(&mut self, now: Instant, over: Option<Target>) {
        // the bar stays grown while it is dragged
        let over = if self.seek.is_some() { Some(Target::Seek) } else { self.slide.or(over) };
        if over == self.over {
            return;
        }
        self.over = over;
        let on = over.map(Target::index);
        for (i, a) in self.m.hover.iter_mut().enumerate() {
            // lit at once, let go softly
            a.go(now, (on == Some(i)) as u8 as f32, if on == Some(i) { 0.08 } else { 0.15 }, 0.0, if i == Target::Seek.index() || i == Target::Volume.index() || i == Target::Bright.index() || (Target::App(0).index()..Target::Device(0).index()).contains(&i) { OUT } else { EASE });
        }
        self.m.gear.go(now, (over == Some(Target::Settings)) as u8 as f32, 0.5, 0.0, SPRING);
    }

    /// The thin line over a browser's tabs.
    fn update_line(&mut self, now: Instant) {
        // it is where it belongs that counts, not where it went
        let p = self.home.unwrap_or(self.place);
        if self.held() || p.pose.side() {
            return;
        }
        let k = p.k;
        let (w, h, _) = if self.mode == Mode::Compact { COMPACT } else { IDLE };
        let (x, y) = (p.x() as f32 + (p.anchor().0 - w / 2.0) * k, p.top as f32 + p.down * k);
        let want = self.facts.rec.is_none() && self.features.bool("browserLine") && self.browser.is_some_and(|b| x < b.right as f32 && x + w * k > b.left as f32 && y < b.top as f32 + TAB_BAND * k && y + h * k > b.top as f32);
        let there = self.hop.map_or(self.line || self.home.is_some(), |h| h.away);
        if !self.steady.due(now, want, there) || self.hop.is_some() {
            return;
        }
        // not seen, or the notch on the edge only gets thin: nothing goes anywhere
        if !self.shown || self.covered || (p.pose == Pose::Top && self.over_browser(p).is_none() && self.home.is_none()) {
            return self.change_places(want);
        }
        self.glide_make();
        self.hop = Some(Hop { away: want, gone: false, there: false });
        self.near.go(now, 0.0, OUT_FOR, 0.0, LEAVE);
    }

    /// It is used, or says something: it stays where it is.
    fn held(&self) -> bool {
        self.active || self.mode >= Mode::Toast || self.press.is_some()
    }

    /// Where it goes from there while a browser is under it; none when it only becomes the thin line.
    fn over_browser(&self, p: Place) -> Option<Place> {
        let at = POINT { x: p.left + p.width / 2, y: p.top };
        match self.features.get()["browserSpot"].as_str() {
            Some("line") => None,
            Some("side") => Some(Place::docked(at, Pose::Left)),
            _ => Some(Place::docked(at, Pose::Low)),
        }
    }

    fn change_places(&mut self, away: bool) {
        self.dirty = true;
        let p = self.home.unwrap_or(self.place);
        match self.over_browser(p) {
            Some(to) if away => {
                self.home = Some(p);
                self.line = to.pose.side();
                self.go_to(to);
                if self.line {
                    // it comes as the handle it is, not as a notch that shrinks to one
                    (self.m.w, self.m.h, self.m.r) = (Anim::new(EDGE.0), Anim::new(EDGE.1), Anim::new(EDGE.2));
                }
            }
            _ => {
                self.line = away;
                if let Some(home) = self.home.take() {
                    self.go_to(home);
                }
                self.come();
            }
        }
    }

    /// One picture of its way to the browser's place or back; true while there is more.
    fn hop_on(&mut self, now: Instant) -> bool {
        let Some(h) = self.hop else {
            self.shift = hop_look(self.spot().pose, self.near.get(now));
            return self.near.moving(now);
        };
        if !h.there && self.held() {
            // opened, or something to say, before it was away: back where it was
            self.hop = None;
            self.steady = Steady::default();
            self.near.go(now, 1.0, OUT_FOR, 0.0, GLIDE);
        } else if h.there {
            if !self.near.moving(now) {
                self.hop = None;
            }
        } else if h.gone {
            self.change_places(h.away);
            self.hop = Some(Hop { there: true, ..h });
            self.near = Anim::new(0.0);
            self.near.go(now, 1.0, IN_FOR, 0.0, GLIDE);
        } else if !self.near.moving(now) {
            self.hop = Some(Hop { gone: true, ..h });
        }
        self.shift = hop_look(self.spot().pose, self.near.get(now));
        true
    }

    /// No longer on its way: it is where it is.
    fn land(&mut self) {
        (self.hop, self.near, self.steady) = (None, Anim::new(1.0), Steady::default());
    }

    /// Settings has another size: everywhere it is, or belongs, at once.
    /// shortcut: a song's cover keeps the pixels it had until the next song
    fn resize(&mut self) {
        self.land();
        match self.home.map(|h| h.sized()) {
            Some(home) => (self.home, self.place) = (Some(home), self.over_browser(home).unwrap_or(home)),
            None => self.place = self.place.sized(),
        }
        self.keep_place();
        self.scene.forget_names();
        // (settle makes the window's picture again; a card needs its words made too)
        if self.card.is_some() {
            let _ = self.rescale();
        }
        self.come();
    }

    fn input(&mut self, m: &MSG) -> Result<()> {
        let now = Instant::now();
        if m.message == WM_LBUTTONDOWN && self.alarm.is_some() {
            self.stop_alarm();
            // "Break over": the press starts the next focus (in the page it only stops the alarm)
            if self.mode == Mode::Toast && self.facts.toast.note == Note::Done && self.facts.toast.stays {
                self.change(now, |t, len| t.begin(now, timer::Phase::Focus, len));
            }
        }
        let spot = self.inward((m.lParam.0 & 0xffff) as i16 as i32, (m.lParam.0 >> 16 & 0xffff) as i16 as i32);
        let at = || spot;
        match m.message {
            WM_LBUTTONDOWN if (self.active || self.touch) && self.hit(at().0, at().1).is_none() => {
                let mut p = POINT::default();
                unsafe {
                    let _ = GetCursorPos(&mut p);
                    SetCapture(self.hwnd);
                }
                self.press = Some((p, false));
            }
            WM_MOUSEMOVE if self.drag()? => return Ok(()),
            WM_LBUTTONUP if self.drop(now) => return Ok(()),
            WM_LBUTTONUP if self.on_stop(at().0, at().1) => {
                self.record(now);
                return Ok(());
            }
            // pressed while shut: it opens
            WM_LBUTTONUP if self.touch && !self.active => {
                self.rest = None;
                self.set_active(now, true);
            }
            _ => {}
        }
        match m.message {
            WM_MOUSEMOVE if self.active || self.slide.is_some() => {
                let (x, y) = at();
                if self.seek.is_some() {
                    self.seek = Some(self.along(x));
                    self.dirty = true;
                }
                self.slide_to(now, x);
                let over = self.hit(x, y);
                self.set_over(now, over);
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if self.mode >= Mode::Card => {
                let (x, y) = at();
                self.down = self.hit(x, y);
                if let Some(t) = self.down {
                    self.m.press[t.index()].go(now, 1.0, 0.25, 0.0, SPRING);
                }
                if self.down != Some(Target::FormMonth) {
                    self.close_month();
                }
                if let Some(t @ (Target::Write | Target::FormName)) = self.down {
                    self.type_here(now, true);
                    self.facts.timer.form.go(0);
                    let (f, line) = if t == Target::Write { (&mut self.facts.lists.write, &WRITE) } else { (&mut self.facts.timer.form.name, &DAY) };
                    if m.message == WM_LBUTTONDBLCLK {
                        f.all();
                    } else {
                        f.at = letter_at(&self.kit, line, f, x);
                        f.from = f.at;
                    }
                    (self.facts.lists.caret, self.blinked, self.dirty) = (true, now, true);
                } else if let Some(Target::FormDate(i)) = self.down {
                    self.type_here(now, true);
                    self.facts.timer.form.go(i);
                    self.dirty = true;
                } else if self.facts.lists.typing && !matches!(self.down, Some(Target::FormMonth | Target::FormAdd)) {
                    self.done_noting(now);
                }
                if matches!(self.down, Some(Target::Volume | Target::App(_) | Target::Bright)) {
                    unsafe { SetCapture(self.hwnd) };
                    self.slide = self.down;
                    self.slide_to(now, x);
                }
                if self.down == Some(Target::Seek) {
                    unsafe { SetCapture(self.hwnd) };
                    self.seek = Some(self.along(x));
                    self.dirty = true;
                }
            }
            WM_LBUTTONUP if self.mode == Mode::Toast && self.facts.toast.note == Note::Update => {
                self.press_update(now, at());
            }
            WM_LBUTTONUP if self.mode == Mode::Toast && self.facts.toast.note == Note::Phone => {
                self.press_phone(now, at());
            }
            WM_LBUTTONUP if self.mode == Mode::Toast && (self.facts.toast.note == Note::Prayer || self.act.is_some()) => {
                (self.toast_until, self.hover) = (None, false);
                if self.facts.toast.note == Note::Prayer {
                    self.adhan = None;
                }
                if let Some(Act::Video(f)) = &self.act {
                    if !self.place.pose.side() && video_buttons(&self.kit, self.island(now))[1].has(at().0, at().1) {
                        let said = if self.trial.hidden || record::copy(self.hwnd, std::slice::from_ref(f)).is_ok() { "Video copied" } else { "Couldn't copy it" };
                        self.toast(now, Toast { note: Note::Video, label: said.into(), ..Default::default() }, 1600);
                        return Ok(());
                    }
                }
                if let Some(a) = self.act.take() {
                    self.act(now, a);
                }
            }
            WM_LBUTTONUP => {
                let (x, y) = at();
                self.m.press.iter_mut().for_each(|a| a.go(now, 0.0, 0.25, 0.0, SPRING));
                let down = self.down.take();
                if self.slide.take().is_some() {
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                    self.send_sound(now);
                } else if let Some(v) = self.seek.take() {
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
            WM_MOUSEWHEEL if self.bar_wheel(now, (m.wParam.0 >> 16) as i16 as i32) => {}
            WM_MOUSEWHEEL if self.active && self.mode == Mode::Open && self.facts.tab == 2 && self.facts.timer.chips.len() > 3 && over_days(self.over_tab().0, self.over_tab().1) => {
                // a day a notch, as the page's row settles
                let v = &mut self.facts.timer;
                let down = ((m.wParam.0 >> 16) as i16) < 0;
                v.scroll = if down { (v.scroll + 1).min(v.chips.len() - 3) } else { v.scroll.saturating_sub(1) };
                self.dirty = true;
            }
            WM_MOUSEWHEEL if self.active && self.mode == Mode::Open && self.facts.tab == 3 && apps_over(&self.facts.sound, self.over_tab().0, self.over_tab().1) > 0.0 => {
                let most = apps_over(&self.facts.sound, self.over_tab().0, self.over_tab().1);
                let v = &mut self.facts.sound;
                // 100 px a notch, as the browser
                v.scroll = (v.scroll - (m.wParam.0 >> 16) as i16 as f32 / 1.2).clamp(0.0, most);
                self.dirty = true;
            }
            WM_MOUSEWHEEL if self.active && self.mode == Mode::Open && self.facts.tab == ALERTS => {
                if let Some(v) = &mut self.facts.inbox {
                    v.scroll((m.wParam.0 >> 16) as i16 <= 0);
                    self.dirty = true;
                }
            }
            WM_MOUSEWHEEL if self.active && self.mode == Mode::Open && self.facts.tab == 6 && self.facts.lists.missed_open => {
                let v = &mut self.facts.lists;
                v.missed_at = if (m.wParam.0 >> 16) as i16 > 0 { v.missed_at.saturating_sub(2) } else { (v.missed_at + 2).min(v.missed.len().saturating_sub(6)) };
                self.dirty = true;
            }
            WM_MOUSEWHEEL if self.active && self.mode == Mode::Open && self.facts.tab == 6 && self.facts.lists.full.is_some() => {
                let f = self.facts.lists.full.as_mut().unwrap();
                f.scroll = (f.scroll - (m.wParam.0 >> 16) as i16 as f32 / 1.2).clamp(0.0, whole_over(&self.kit, &f.text));
                self.dirty = true;
            }
            WM_MOUSEWHEEL if self.active && self.mode == Mode::Open && self.facts.tab == MATCHES && self.over_tab().1 >= 54.0 && self.facts.matches.as_ref().is_some_and(|v| v.game.is_some()) => {
                if let Some(g) = self.facts.matches.as_ref().and_then(|v| v.game.as_ref()).filter(|g| !g.lineups) {
                    self.matches.scroll_game(g, (m.wParam.0 >> 16) as i16 <= 0);
                }
                self.show_matches();
            }
            WM_MOUSEWHEEL if self.active && self.mode == Mode::Open && self.facts.tab == MATCHES && self.over_tab().1 >= 54.0 && self.facts.matches.as_ref().is_some_and(|v| v.table.is_some()) => {
                let t = self.facts.matches.as_ref().and_then(|v| v.table.clone()).unwrap_or_default();
                self.matches.scroll(&t, (m.wParam.0 >> 16) as i16 <= 0);
                self.show_matches();
            }
            WM_MOUSEWHEEL if self.active && self.mode == Mode::Open && self.facts.tab == MATCHES && self.over_tab().1 >= 168.0 && self.facts.matches.as_ref().is_some_and(|v| v.rows.len() > MATCH_ROWS) => {
                let v = self.facts.matches.as_mut().unwrap();
                v.at = if (m.wParam.0 >> 16) as i16 > 0 { v.at.saturating_sub(1) } else { (v.at + 1).min(v.rows.len() - MATCH_ROWS) };
                self.dirty = true;
            }
            WM_MOUSEWHEEL if self.active && self.mode == Mode::Open && matches!(self.facts.tab, 5 | 6) && rows_over(self.facts.tab == 6, &self.facts.lists, self.over_tab().0, self.over_tab().1) > 0 => {
                // the page's 100 px a notch settle on the second row on
                let clips = self.facts.tab == 6;
                let most = rows_over(clips, &self.facts.lists, self.over_tab().0, self.over_tab().1);
                let row = &mut self.facts.lists.scroll[clips as usize];
                *row = if (m.wParam.0 >> 16) as i16 > 0 { row.saturating_sub(2) } else { (*row + 2).min(most) };
                self.dirty = true;
            }
            WM_KEYDOWN if self.facts.lists.typing => self.key(now, VIRTUAL_KEY(m.wParam.0 as u16)),
            WM_CHAR if self.facts.lists.typing => {
                // letters outside the first plane come in two halves
                let unit = m.wParam.0 as u16;
                if (0xD800..0xDC00).contains(&unit) {
                    self.half = unit;
                } else if unit >= 32 && unit != 127 {
                    let text = String::from_utf16_lossy(&[std::mem::take(&mut self.half), unit][if unit >> 10 == 0x37 { 0 } else { 1 }..]);
                    let form = &mut self.facts.timer.form;
                    if self.facts.tab != 2 {
                        self.facts.lists.write.insert(&text, NOTE_LENGTH);
                    } else if form.at == 0 {
                        form.name.insert(&text, DAY_LENGTH);
                    } else if let Some(d) = text.chars().next().and_then(|c| c.to_digit(10)) {
                        form.digit(d);
                    } else if text == "/" || text == "-" {
                        form.go(form.at + 1);
                    }
                    (self.facts.lists.caret, self.blinked, self.dirty) = (true, now, true);
                }
            }
            WM_MOUSEHWHEEL if self.active || self.touch => {
                let next = self.roll.add(now, (m.wParam.0 >> 16) as i16 as i32);
                if let Some(next) = next.filter(|_| self.can_swipe()) {
                    self.skip(now, next);
                }
            }
            WM_MOUSEWHEEL if self.active || self.touch => {
                // one notch is 3%
                if !self.turn(now, Target::Volume, (m.wParam.0 >> 16) as i16 as i32) {
                    return Ok(());
                }
                if self.mode == Mode::Open {
                    // the Sound tab has its own bar
                    self.vol_shown = Some(now + Duration::from_millis(1600)).filter(|_| self.facts.tab != 3);
                } else {
                    // it opens after the bar was seen
                    self.rest = Some(now + Duration::from_millis(600));
                    self.show_volume(now);
                }
            }
            WM_RBUTTONUP => self.menu(),
            WM_HOTKEY if m.wParam.0 == 4 => self.record(now),
            WM_HOTKEY if m.wParam.0 == 3 => self.ask(Ask::Mic),
            WM_HOTKEY if m.wParam.0 == 2 => {
                (self.noting, self.pinned) = (true, true);
                self.select(now, 5);
                self.type_here(now, true);
            }
            WM_HOTKEY => {
                self.keep_open();
                self.warm(MOVE_MS);
            }
            settings::TELL if m.wParam.0 == 0 => self.settle(now),
            settings::TELL if m.wParam.0 == 2 || m.wParam.0 == 3 => self.away = m.wParam.0 == 3,
            settings::TELL if m.wParam.0 == 4 => self.go_home(),
            settings::TELL if m.wParam.0 == 7 => self.show_widgets(),
            settings::TELL if m.wParam.0 == 8 => self.open_settings(),
            settings::TELL if m.wParam.0 == 9 => self.update_now(),
            settings::TELL if m.wParam.0 >= 5 => self.stand(m.wParam.0 == 5),
            settings::TELL => {
                self.ask_glass(now);
                self.show_card(now)?;
            }
            PICKED => {
                let v = m.wParam.0 as u32;
                self.facts.timer.form.date = [v >> 8 & 255, v & 255, v >> 16];
                self.dirty = true;
                self.close_month();
            }
            TRY if self.trial.hidden => match m.wParam.0 {
                1 => {
                    self.ask_glass(now);
                    self.show_card(now)?;
                }
                2 => self.toast(now, Toast { note: Note::Prayer, stays: true, label: "حان الآن موعد صلاة العشاء".into(), value: "6:24 PM".into(), ..Default::default() }, 1500),
                10 => {
                    self.change(now, |t, _| t.end = t.end.map(|_| now + Duration::from_millis(m.lParam.0 as u64)));
                }
                11 => self.told(now, Told::Mic(m.lParam.0 != 0, true)),
                // seven made-up apps play
                13 => self.told(now, Told::Found(self.facts.sound.devices.clone(), (1..8).map(|i| sound::App { pid: i, name: format!("App {i}"), vol: 0.5 }).collect())),
                // the system says the volume is lParam %
                12 => {
                    let line = json!({ "has": self.song.has, "vol": m.lParam.0 as f64 / 100.0, "muted": false });
                    self.system_line(&line)?;
                }
                14 => self.number(now, system::Told::Used([m.lParam.0 & 1, m.lParam.0 & 2].map(|on| if on != 0 { vec!["An app".into()] } else { vec![] }))),
                15 => self.number(now, system::Told::Gpu(0.9, m.lParam.0 as f32)),
                16 => {
                    // made-up copies
                    for i in 0..5 {
                        self.lists.copied(format!("Copy {i}\nand its second line"));
                    }
                    self.show_lists();
                }
                17 => {
                    let body = if m.lParam.0 == 1 { "This message is much longer than the island is wide, so it moves slowly from its start to its end while it is read" } else { "See you at seven" };
                    self.service(now, "app-notify", &json!({ "id": 1, "app": "WhatsApp", "title": "Sara", "body": body, "more": 0, "icon": "", "rgb": [37, 211, 102] }));
                }
                18 => self.system_line(&json!({ "has": true, "title": format!("Song {}", m.lParam.0), "artist": "Someone", "app": "Spotify.exe", "playing": true, "dur": 200.0 }))?,
                19 => self.service(now, "network", &json!({ "link": "wifi", "internet": m.lParam.0 != 0, "prev": { "link": "wifi", "internet": m.lParam.0 == 0 } })),
                20 => self.system_line(&json!({ "has": self.song.has, "title": self.song.title, "artist": self.song.by, "app": self.song.app, "kl": m.lParam.0 }))?,
                21 => {
                    if let Ok(Some(v)) = nova_services::smartclip::classify(["https://example.com/page", "12*4+1", "#ff7a59"][m.lParam.0 as usize % 3]) {
                        self.smart(now, &v);
                    }
                }
                22 => self.call_to_prayer(now, "العشاء", "6:24 PM".into()),
                // a made-up match, Barcelona with lParam goals
                23 => {
                    let g = self.matches.made_up(now_ms(), m.lParam.0 as u32);
                    self.show_goal(now, g);
                }
                24 => self.select(now, MATCHES),
                29 => self.select(now, ALERTS),
                31 => self.click(now, Target::Hush),
                // lParam notifications at once
                30 => {
                    let one = |i: isize| json!({ "id": 100 + i, "app": (["WhatsApp", "Outlook"][i as usize % 2]), "title": (["Sara", "Weekly report"][i as usize % 2]), "body": format!("Message {i}"), "more": 0, "icon": "", "rgb": [37, 211, 102] });
                    let mut v = one(m.lParam.0);
                    v["others"] = (1..m.lParam.0).map(one).collect();
                    self.service(now, "app-notify", &v);
                }
                // the screen is recorded since lParam seconds, or was (-1)
                25 if m.lParam.0 >= 0 => {
                    self.take = Some(Take { file: PathBuf::new(), since: Some(now - Duration::from_secs(m.lParam.0 as u64)), go: None, stopped: false });
                }
                25 => self.recorded(now, record::News::Saved),
                // "Send and receive" is pressed (0), and made-up things come: a photo (1), a text (2), a link (3)
                // Claude works (1), waits (2), is done (3), for 134 s and on
                27 => {
                    let state = [ai::State::Working, ai::State::Waiting, ai::State::Done].get((m.lParam.0 - 1) as usize % 100).copied();
                    self.say_ai(state.map(|state| ai::View { state, secs: 134 + m.lParam.0 as u32 / 100 }));
                }
                // the figures of the process with this id, off the screen; 0: none again
                28 => self.game.1 = (m.lParam.0 != 0).then(|| game::Over::new(self.kit_at_rest(), self.place.k, (-3000, 0), m.lParam.0 as u32).unwrap()),
                26 if m.lParam.0 == 0 => self.from_phone(now),
                // the settings and the film's own files go to the phone
                26 if m.lParam.0 == 4 => {
                    let l = std::fs::read_dir(&self.dir).map_or(vec![], |d| d.flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e == "json")).take(2).collect());
                    self.to_phone(now, l);
                }
                26 => self.phoned(now, match m.lParam.0 {
                    1 => phone::News::File("IMG_2041.jpg".into(), 2_400_000),
                    2 => phone::News::Text("See you at the station at six".into()),
                    _ => phone::News::Text("https://example.com/recipe".into()),
                }),
                // a browser fills the display (1) or is gone (0); the mouse at x + 65536 y on the screen, or nowhere (-1)
                32 => {
                    let p = self.home.unwrap_or(self.place);
                    self.browser = (m.lParam.0 != 0).then(|| RECT { left: p.left, top: p.top, right: p.left + p.width, bottom: p.top + (p.work.1 * p.k) as i32 });
                }
                33 => self.mouse = (m.lParam.0 >= 0).then(|| POINT { x: (m.lParam.0 & 0xffff) as i32, y: (m.lParam.0 >> 16) as i32 }),
                n => self.select(now, n - 3),
            },
            MOVED => {
                (self.place, self.home, self.line, self.wings) = (Place::load(&self.dir), None, false, None);
                self.land();
                self.reshape();
                self.rescale()?;
            }
            WM_DROPFILES => {
                let files = dropped(m.wParam);
                self.to_phone(now, files);
            }
            MENU => self.menu(),
            WOKE => self.catch_up(),
            TASKBAR if !self.trial.hidden => tray::add(self.hwnd, &self.dir),
            _ => {}
        }
        Ok(())
    }

    /// Everything again at the display's scale.
    fn rescale(&mut self) -> Result<()> {
        self.glide = None;
        self.kit = Kit::new(self.place.k)?;
        self.s = Surface::new(&self.kit, self.place.size().0, self.place.size().1, self.place.k)?;
        let (card, glass, art) = (self.scene.take_card(), self.scene.take_glass(), self.scene.take_art());
        self.scene = Scene::new();
        self.scene.set_glass(glass);
        // the cover at the new scale comes with the song, asked for as new: until then the song is drawn with this one
        self.scene.set_art(art);
        self.song = Song::default();
        (self.dirty, self.shown) = (true, false);
        // a card that is there stays, its words made for the new scale
        if let Some(c) = card {
            self.lay_card(c.item)?;
        }
        Ok(())
    }

    // ---- dragging it ----
    /// The cursor moved with the island pressed; true once it is a drag.
    fn drag(&mut self) -> Result<bool> {
        // (out of a browser's way it stays where it is)
        let Some((from, dragging)) = self.press.filter(|_| self.home.is_none()) else { return Ok(false) };
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        let (dx, dy) = ((p.x - from.x) as f32 / self.place.k, (p.y - from.y) as f32 / self.place.k);
        if !dragging {
            if dx.hypot(dy) < 5.0 {
                return Ok(false);
            }
            // sideways is another song, down takes it off the edge
            if self.swipe.is_some() || (self.can_swipe() && dx.abs() > dy.abs()) {
                self.swipe = Some(dx);
                self.m.pull = Anim::new(12.0 * (dx / 60.0).tanh());
                self.dirty = true;
                return Ok(true);
            }
            // held near where it was pressed, on the closed island it becomes
            let (p, a) = (self.place, self.place.anchor());
            let (x, y) = ((from.x - p.x()) as f32 / p.k - a.0, (from.y - p.y()) as f32 / p.k - a.1);
            self.grab = (x.clamp(16.0 - IDLE.0 / 2.0, IDLE.0 / 2.0 - 16.0), if p.pose.side() { y.clamp(20.0 - HALF.1, HALF.1 - 20.0) } else { y.clamp(4.0, 28.0) });
            self.press = Some((from, true));
            (self.hover, self.pinned, self.out_at) = (false, false, None);
        }
        let on = Place::at(p, 0.0, 0.0, Pose::Top);
        let (x, y) = ((p.x - on.left) as f32 / on.k - on.width as f32 / on.k / 2.0, (p.y - on.top) as f32 / on.k);
        // on a side it slides along it; past the screen's middle it goes to the other
        let pose = if !self.place.pose.side() { Pose::Low } else if x < 0.0 { Pose::Left } else { Pose::Right };
        self.go_to(Place::at(p, x - self.grab.0, y - self.grab.1, pose));
        Ok(true)
    }

    /// The window to the island's place.
    fn come(&self) {
        unsafe {
            let _ = SetWindowPos(self.hwnd, None, self.spot().x(), self.spot().y(), 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    /// Let go of; true when it was dragged.
    fn drop(&mut self, now: Instant) -> bool {
        let Some((_, dragged)) = self.press.take() else { return false };
        unsafe {
            let _ = ReleaseCapture();
        }
        if let Some(dx) = self.swipe.take() {
            self.m.pull.go(now, 0.0, 0.35, 0.0, SPRING);
            self.dirty = true;
            if dx.abs() >= SWIPE {
                self.skip(now, dx < 0.0);
            }
            return true;
        }
        if dragged {
            self.keep_place();
            // it doesn't open under the cursor that brought it, until that leaves
            self.set_active(now, false);
            (self.hover, self.out_at, self.inside, self.leave) = (false, None, None, true);
        }
        dragged
    }

    /// A swipe is for the song: on the Media tab, or on the shut island at the screen's top.
    /// shortcut: on the screen's sides, and where it floats, dragging still only moves it, until that is asked for
    fn can_swipe(&self) -> bool {
        self.song.has && self.place.pose == Pose::Top && if self.mode == Mode::Open { self.facts.tab == 0 } else { !self.facts.toast.stays || self.toast_until.is_none() }
    }
    fn skip(&mut self, now: Instant, next: bool) {
        self.command(if next { "next" } else { "prev" }.into());
        if self.mode != Mode::Open {
            // time to see it change, and to swipe again
            self.rest = Some(now + Duration::from_millis(1200));
        }
    }

    fn go_home(&mut self) {
        // (beside a browser it was a handle, not the line)
        self.line &= self.home.take().is_none();
        self.land();
        self.go_to(Place::at(POINT::default(), 0.0, 0.0, Pose::Top));
        self.keep_place();
    }

    /// On the nearest side of its display, or off it again (core.rs set_vertical).
    fn stand(&mut self, on: bool) {
        self.line &= self.home.is_none();
        let p = self.home.take().unwrap_or(self.place);
        self.land();
        if on == p.pose.side() {
            self.go_to(p);
            return;
        }
        let half = p.width as f32 / p.k / 2.0;
        let (mid, down, pose) = match p.pose {
            Pose::Left => (260.0 - half, p.down - HALF.1, Pose::Low),
            Pose::Right => (half - 260.0, p.down - HALF.1, Pose::Low),
            _ => (p.mid, p.down + HALF.1, if p.mid < 0.0 { Pose::Left } else { Pose::Right }),
        };
        self.go_to(Place::at(POINT { x: p.left + p.width / 2, y: p.top }, mid, down, pose));
        self.keep_place();
    }

    fn go_to(&mut self, to: Place) {
        let was = std::mem::replace(&mut self.place, to);
        if was.k != to.k {
            // to or from a browser on the same display only the size is another: the song stays
            // shortcut: its cover keeps the pixels it had until the next song
            let size = to.size();
            let made = if was.left == to.left && was.width == to.width && self.card.is_none() { Kit::new(to.k).and_then(|kit| Surface::new(&kit, size.0, size.1, to.k).map(|s| (kit, s))).ok() } else { None };
            match made {
                Some((kit, s)) => {
                    (self.kit, self.s, self.dirty, self.shown) = (kit, s, true, false);
                    (self.wings, self.glide, self.under) = (None, None, None);
                    self.scene.renew();
                }
                None => {
                    let _ = self.rescale();
                }
            }
        }
        if was.pose != to.pose {
            // another shape: at once, as the window jumps with it
            self.reshape();
            self.dirty = true;
        }
        self.come();
    }
    /// On a side it has another shape, and starts closed.
    fn reshape(&mut self) {
        let side = self.place.pose.side();
        if self.m.side != side {
            self.m = Moves { side, ..Moves::new() };
            (self.mode, self.active, self.hover, self.pinned) = (Mode::Idle, false, false, false);
            self.show_side();
        }
    }

    fn keep_place(&self) {
        let p = &self.home.unwrap_or(self.place);
        let _ = Store::new(self.dir.clone()).save("place.json", &json!({ "x": p.left + p.width / 2, "y": p.top, "mid": p.mid, "down": p.down, "side": match p.pose { Pose::Left => Some("left"), Pose::Right => Some("right"), _ => None } }));
    }

    // ---- the mini player ----
    /// The video out of its browser tab, into the mini player; the tab goes on from there when it closes.
    fn pop_out(&mut self, now: Instant) {
        if cfg!(feature = "store") {
            return;
        }
        let app = self.song.app.clone();
        let Some(proc) = mini::browser(&app) else { return self.oops(now, "Works with YouTube in Chrome, Edge or Brave") };
        if std::mem::replace(&mut self.popping, true) {
            return;
        }
        let (at, playing, title) = (self.song.now(self.song_at).max(0.0), self.song.playing, self.song.title.clone());
        // paused first, so the tab stops where the mini player goes on
        self.command(format!("pauseapp {app}"));
        if self.trial.hidden {
            return;
        }
        let (tx, system, dir, window) = (self.tx.clone(), self.system.clone(), self.dir.clone(), self.hwnd.0 as isize);
        std::thread::spawn(move || {
            use std::io::BufRead;
            let short: String = title.chars().take(200).collect();
            let found: Value = serde_json::from_str(&nova_sys::yturl::yt_url(proc, &short)).unwrap_or_default();
            let child = mini::youtube_id(found["url"].as_str().unwrap_or("")).and_then(|id| {
                // one video at a time
                if let Ok(h) = unsafe { FindWindowW(mini::CLASS, None) } {
                    let _ = unsafe { PostMessageW(Some(h), mini::REPLACED, WPARAM(0), LPARAM(0)) };
                }
                let exe = std::env::current_exe().ok()?;
                std::process::Command::new(exe).args(["--mini", id, &at.to_string(), &title]).arg(&dir).stdout(std::process::Stdio::piped()).spawn().ok()
            });
            let _ = tx.send(Event::Service("mini".into(), json!(child.is_some())));
            let _ = unsafe { PostMessageW(Some(HWND(window as *mut _)), WAKE, WPARAM(0), LPARAM(0)) };
            // it says where it is every second; gone without a last word, the tab goes on from there
            let (mut t, mut go_on) = (at as f64, child.is_some() || playing);
            if let Some(mut c) = child {
                for line in std::io::BufReader::new(c.stdout.take().unwrap()).lines().map_while(|l| l.ok()) {
                    let mut w = line.split(' ');
                    t = w.next().and_then(|s| s.parse().ok()).unwrap_or(t);
                    go_on = w.next() != Some("stop");
                }
                let _ = c.wait();
                let _ = system.send(format!("seekapp {app} {t:.2}"));
                std::thread::sleep(Duration::from_millis(250));
            }
            if go_on {
                let _ = system.send(format!("playapp {app}"));
            }
        });
    }

    /// Red words in the artist's place for a moment.
    fn oops(&mut self, now: Instant, what: &'static str) {
        (self.facts.oops, self.oops_until, self.dirty) = (Some(what), Some(now + Duration::from_millis(3500)), true);
    }

    fn along(&self, x: f32) -> f32 {
        let b = Places::new(&self.kit, Rect::new((WIN_W - OPEN.0) / 2.0, 0.0, OPEN.0, OPEN.1), &self.facts, &tab_looks(0)).bar;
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
            Target::Tab(i) if self.facts.bar.is_some() => self.press_tool(now, i),
            Target::Tab(i) => self.select(now, i),
            Target::Keep => {
                // let go, it closes once the mouse leaves
                (self.facts.kept, self.pinned, self.dirty) = (!self.facts.kept, false, true);
            }
            Target::Hush => self.hush(),
            Target::Preset(i) => self.change(now, |t, _| t.set(PRESETS[i] as f32, None)),
            Target::Focus => self.change(now, |t, len| t.focus(now, len)),
            Target::Reset => self.change(now, |t, _| *t = Timer::default()),
            Target::Minus => self.change(now, |t, _| t.step(now, false)),
            Target::Plus => self.change(now, |t, _| t.step(now, true)),
            Target::Start => self.change(now, |t, _| t.toggle(now)),
            Target::Add => {
                self.facts.timer.form.open = true;
                self.facts.timer.form.go(0);
                self.type_here(now, true);
            }
            Target::FormAdd => self.add_day(now),
            Target::FormMonth => {
                self.facts.timer.form.go(1);
                self.type_here(now, true);
                self.open_month();
            }
            Target::Drop(i) if i < self.days.len() => {
                self.days.remove(i);
                timer::save(&self.dir, &self.days);
                self.show_times();
            }
            Target::Pick(i) => {
                (self.facts.sound.menu, self.dirty) = (Some(i), true);
                self.ask(Ask::Look);
            }
            Target::Device(i) => {
                if let Some(d) = self.facts.sound.menu.take().and_then(|m| self.facts.sound.devices[m].get(i)) {
                    let id = d.id.clone();
                    self.ask(Ask::Default(id));
                }
                self.dirty = true;
            }
            Target::Bell => {
                self.facts.alerts = !self.facts.alerts;
                self.features.set(&json!({ "prayerAlerts": self.facts.alerts }));
                self.dirty = true;
            }
            Target::Boost => self.boost(),
            Target::Close => self.hide_card(),
            Target::Copy => {
                let text = self.scene.card_text();
                if self.trial.hidden {
                    self.sent.push(format!("copy {} letters", text.chars().count()));
                } else if copy_text(self.hwnd, &text).is_err() {
                    return;
                }
                (self.facts.copied, self.copied_until, self.dirty) = (true, Some(now + Duration::from_millis(1600)), true);
            }
            Target::Row(i) if self.facts.tab == ALERTS => {
                if let Some(id) = self.facts.inbox.as_ref().and_then(|v| v.items.get(i)).map(|i| i.id) {
                    self.act(now, Act::App(id));
                    // out of the app's way
                    (self.pinned, self.hover) = (false, false);
                }
            }
            Target::Clear if self.facts.tab == ALERTS => {
                self.facts.inbox = Some(Default::default());
                self.scene.keep_apps(&Default::default());
                self.dirty = true;
            }
            Target::Row(i) if self.facts.tab == 5 => {
                if let Some(t) = self.facts.lists.notes.get(i).cloned() {
                    if self.put_copy(&t) {
                        self.facts.lists.copied.push(i);
                    }
                    self.dirty = true;
                }
            }
            Target::RowEnd(i) if self.facts.tab == 5 => {
                self.lists.remove(i);
                self.show_lists();
            }
            Target::Phone => self.from_phone(now),
            Target::Row(i) if self.lists.file(i).is_some() => self.copy_files(now, &[self.lists.file(i).unwrap()]),
            // from the full view too, the copy goes to the top of the list, which shows again as in the page
            Target::Row(_) | Target::FullCopy => {
                let i = if let Target::Row(i) = t { i } else { self.facts.lists.full.as_ref().map_or(0, |f| f.at) };
                if let Some((text, pinned)) = self.lists.clip(i) {
                    if self.put_copy(&text) && !pinned {
                        self.lists.first(text);
                    }
                    self.show_lists();
                }
            }
            Target::RowEnd(i) if self.lists.file(i).is_some() => self.act(now, Act::Video(self.lists.file(i).unwrap())),
            Target::RowEnd(i) => {
                self.lists.pin(i);
                self.show_lists();
            }
            Target::RowWhole(i) => self.open_clip(i),
            Target::Clear => {
                self.lists.clear();
                self.show_lists();
            }
            Target::Missed => {
                let v = &mut self.facts.lists;
                (v.missed_open, v.missed_at, self.dirty) = (!v.missed_open, 0, true);
            }
            Target::MissedClear => {
                let v = &mut self.facts.lists;
                v.missed.clear();
                (v.missed_open, self.dirty) = (false, true);
            }
            Target::Back => (self.facts.lists.full, self.dirty) = (None, true),
            Target::FullPin => {
                if let Some(f) = self.facts.lists.full.take() {
                    self.lists.pin(f.at);
                    self.show_lists();
                }
            }
            Target::Game(i) => {
                if let Some(v) = self.facts.matches.as_ref().filter(|_| i < 3) {
                    self.matches.open(v, if i == 0 { 0 } else { v.at + i });
                } else {
                    self.matches.turn(i == 3);
                }
                self.show_matches();
            }
            Target::Table(i) => {
                self.matches.press(i);
                self.show_matches();
            }
            Target::Settings => self.open_settings(),
            Target::PopOut => self.pop_out(now),
            _ => {}
        }
    }

    /// What was new in the Alerts tab was seen.
    fn leave_alerts(&mut self) {
        if let Some(v) = self.facts.inbox.as_mut().filter(|_| self.facts.tab == ALERTS && self.mode == Mode::Open) {
            v.old();
            v.at = 0;
        }
    }

    fn select(&mut self, now: Instant, tab: usize) {
        let tab = if !self.bar_on() { tab } else if let Some(t) = self.tool(now, Some(tab).filter(|t| *t != 0)) { t } else { return };
        if tab != self.facts.tab {
            self.leave_alerts();
            (self.facts.tab, self.dirty) = (tab, true);
            self.facts.sound.menu = None;
            if tab != 5 {
                self.type_here(now, false);
            }
            self.month = None;
            self.m.tab(now, tab);
            self.sound_at = now - LOOK_EVERY;
            self.show_times();
        }
    }

    /// Other apps' notifications come without an alert, or with one again.
    fn hush(&mut self) {
        (self.facts.hush, self.dirty) = (!self.facts.hush, true);
        self.features.set(&json!({ "notifyMuted": self.facts.hush }));
        if self.facts.hush && self.facts.toast.note == Note::App {
            self.toast_until = None;
        }
    }

    fn menu(&mut self) {
        match tray::menu(self.hwnd, !self.away, self.place.pose.side(), self.facts.rec.is_some(), self.facts.kept, self.facts.hush) {
            Some(Pick::Mute) => self.hush(),
            Some(Pick::Vertical) => self.stand(!self.place.pose.side()),
            Some(Pick::Show) => self.away = !self.away,
            Some(Pick::Reset) => self.go_home(),
            Some(Pick::Startup) => startup::set(!startup::on()),
            Some(Pick::Toggle) => {
                let _ = unsafe { PostMessageW(Some(self.hwnd), WM_HOTKEY, WPARAM(1), LPARAM(0)) };
            }
            Some(Pick::Settings) => self.open_settings(),
            Some(Pick::Record) => self.record(Instant::now()),
            Some(Pick::Quit) => {
                let _ = unsafe { DestroyWindow(self.hwnd) };
            }
            None => {}
        }
    }

    // ---- the shape ----
    /// No glass: a screen recorder runs, or the theme has none.
    fn solid(&self) -> bool {
        self.recording || theme::now().is_some_and(|t| !t.glass)
    }

    /// Its glass is seen: open, or a notification.
    fn clear(&self) -> bool {
        self.mode >= Mode::Peek || (self.mode == Mode::Toast && self.facts.toast.clear())
    }

    fn is_line(&self) -> bool {
        self.line && self.mode < Mode::Toast
    }

    /// The user's pin holds it open: not over a game or a film, under Settings, or while it is dragged.
    /// It opens again after these.
    fn kept_open(&self) -> bool {
        self.facts.kept && !self.screened && !self.aside && !self.press.is_some_and(|p| p.1)
    }

    /// Ctrl+Alt+I: open, and it stays so; or closed.
    fn keep_open(&mut self) {
        if self.covered {
            return;
        }
        let on = !(self.kept_open() || self.pinned);
        if self.screened {
            // over a full screen only for now: it is not to come back over the next game
            self.pinned = on;
        } else {
            (self.facts.kept, self.pinned) = (on, false);
        }
        self.hover &= on;
        self.dirty = true;
    }

    fn set_mode(&mut self, now: Instant) {
        // (a notification waits a moment for its glass)
        let ready = !self.facts.toast.clear() || self.m.tint.to > 0.0 || self.solid() || !self.glass_asked;
        let (kept, toast) = (self.kept_open(), self.toast_until.is_some() && ready);
        // it closes only for what must not be missed, for that moment, and not over a note being written
        let t = &self.facts.toast;
        let news = t.matters() || t.note == Note::Done || (t.stays && !matches!(t.note, Note::Link | Note::Math));
        let held = self.pinned || (kept && (self.facts.lists.typing || (toast && !news)));
        let goal = kept && !held && !self.hover && self.peek_until.is_some() && self.goal_shown() && self.facts.tab != MATCHES;
        // renderer.js currentMode: an alert and a card stay under the cursor, to be clicked and read
        let timing = self.timer.active();
        let song = self.song.has && self.song.playing && !self.song.front && self.features.bool("mediaPill");
        // while it only works, the song keeps the notch
        let ai = self.ai_view.filter(|v| !song || v.state != ai::State::Working);
        (self.m.low, self.m.three, self.m.zoom) = (self.home.is_some(), self.three, self.open_zoom());
        self.m.bar = self.bar_on().then(|| crate::scene::bar::size(&self.facts));
        let next = if !held && toast && (self.facts.toast.stays || self.card.is_some() || (kept && !self.hover)) {
            Mode::Toast
        } else if !held && self.card.is_some() {
            Mode::Card
        } else if self.hover || self.pinned || (kept && !goal) || self.month.is_some() {
            Mode::Open
        } else if toast {
            Mode::Toast
        } else if self.peek_until.is_some() && (self.goal_shown() || !self.song.front) && (self.solid() || !self.glass_asked || matches!(self.mode, Mode::Peek | Mode::Open)) {
            Mode::Peek
        } else if self.facts.rec.is_some() || timing || self.facts.matches.as_ref().is_some_and(|m| m.live()) || song || ai.is_some() {
            Mode::Compact
        } else {
            Mode::Idle
        };
        if next != Mode::Open {
            self.glass_wait = None;
        }
        let next = if next == Mode::Open && self.mode <= Mode::Compact && self.glass_late(now) { self.mode } else { next };
        let now = if next > Mode::Compact && self.mode <= Mode::Compact {
            if next == Mode::Open {
                self.hatch();
            }
            // (under a full-screen game none of it is seen)
            if self.shown {
                self.glide_ready(now, next);
            }
            // what that took is not taken from the move
            Instant::now()
        } else { now };
        if next != self.mode {
            self.shrinking = (next as u8) < self.mode as u8;
            self.closing = self.mode == Mode::Open;
            if next == Mode::Peek && self.goal_shown() {
                self.party = Some(now);
            } else if next == Mode::Toast && self.facts.toast.clear() {
                // its glass is here: from now on it is on its way
                self.party = Some(now);
            } else if next != Mode::Toast {
                self.party = None;
            }
            self.leave_alerts();
            self.mode = next;
            self.dirty = true;
            self.show_times();
            // the list closes with the island; the devices are looked at as it opens
            self.facts.sound.menu = None;
            if next != Mode::Open {
                self.noting = false;
                self.facts.lists.missed_open = false;
                self.facts.timer.form.open = false;
                self.month = None;
                self.type_here(now, false);
            }
            if next == Mode::Open {
                self.sound_at = now - LOOK_EVERY;
            }
        }
        if next == Mode::Compact && self.facts.timer.notch != timing {
            (self.facts.timer.notch, self.dirty) = (timing, true);
        }
        if next == Mode::Compact {
            self.dirty |= ai.map(|v| v.state) != self.facts.ai.map(|v| v.state);
            self.facts.ai = ai;
            if std::mem::take(&mut self.ai_rings) && self.facts.ai_shown().is_some() {
                self.party = Some(now);
            }
        }
        if next > Mode::Compact && next != Mode::Open {
            self.alert = Some(self.big_of(next));
        }
        let own = self.own_size(next);
        self.m.shape(now, next, self.shrinking, self.is_line(), self.song.has || (next == Mode::Peek && self.goal_shown()), own, (self.facts.toast.note == Note::Prayer || self.facts.toast.lost(), self.facts.toast.clear()), (self.facts.marks(), self.facts.sys.used.iter().any(|u| !u.is_empty())));
        // the dot comes once the notch has closed, so it is seen to come
        let dot = self.news && next < Mode::Toast;
        self.m.news.go(now, dot as u8 as f32, if dot { 0.4 } else { 0.16 }, if dot { 0.25 } else { 0.0 }, if dot { SPRING } else { OUT });
    }

    /// The alert's or the card's.
    fn own_size(&self, mode: Mode) -> (f32, f32, f32) {
        if mode == Mode::Card { (card::WIDTH, self.card_h, CARD_R) } else if self.m.side && !matches!(self.facts.toast.note, Note::Phone | Note::Update) { SIDE_TOAST } else { self.facts.toast.room() }
    }

    /// Its glass isn't there yet: it opens with it, a moment later, and is never seen black first.
    fn glass_late(&mut self, now: Instant) -> bool {
        let through = self.bar_on() && self.features.bool("barClear");
        let missing = self.scene.no_glass() || self.wings.as_ref().is_some_and(|v| v.no_glass());
        // (or the one it has is from the mouse's last visit)
        let old = self.glass_asked && self.inside.is_some();
        if !self.three || self.solid() || through || !(missing || old) {
            self.glass_wait = None;
            return false;
        }
        if self.glass_wait.is_none() {
            self.hatch();
        }
        let since = *self.glass_wait.get_or_insert(now);
        if !self.glass_asked && self.glass_at.is_none_or(|t| t < since) {
            self.ask_glass(now);
        }
        let late = now - since < GLASS_WAIT;
        if late { self.look = self.look.min(since + GLASS_WAIT) } else { self.glass_wait = None }
        late
    }
    fn ask_glass(&mut self, now: Instant) {
        let p = &self.spot();
        let wide = p.width as f64 / p.k as f64;
        let k = (wide / 3.0).round() / wide;
        let (w, h) = p.size();
        let r = RECT { left: p.x(), top: p.y(), right: p.x() + w, bottom: p.y() + h };
        let (small, big) = (|v: f32| (v as f64 * k).round() as i32, grown(self.open_zoom()));
        let wings = self.wing_areas().into_iter().map(|(h, r)| (h.0 as isize, r, (small(crate::scene::wings::WIN.0 * big), small(crate::scene::wings::WIN.1 * big)))).collect();
        self.glass_asked = self.glass.send(Shot { wings, seen: self.clear() || self.inside.is_some(), r, origin: (p.left, p.top), k: k / p.k as f64, size: (small(p.win.0), small(p.win.1)) }).is_ok();
        self.glass_at = Some(now);
    }

    // ---- a moving theme ----
    /// Its effect as it is now, in the scene; true when that is a new picture.
    fn stage(&mut self, now: Instant) -> bool {
        let Some(kind) = theme::now().and_then(|t| t.live).filter(|_| !self.bar_on()) else {
            (self.over_fx, self.lifting, self.fx_first) = (None, None, None);
            (self.scene.fx, self.scene.fx_bmp) = (None, None);
            return false;
        };
        let k = self.place.k * self.open_zoom();
        let fits = |f: &fx::Fx| f.is(kind, k);
        if !self.scene.fx.as_ref().is_some_and(fits) {
            // the first picture takes as long as a few frames: made beside them, and black until then
            (self.fx.age, self.fx.rate, self.fx.at) = (0.0, 1.0, now);
            match self.fx_first.take() {
                Some(made) if made.is_finished() => self.scene.fx = made.join().ok().filter(fits),
                Some(made) => self.fx_first = Some(made),
                None => {
                    let (pose, n) = (self.spot().pose, fx::Now { t: self.fx.t, media: self.facts.tab == 0 && self.song.has, open: true, lower: Places::lower(&self.kit, &self.facts), ..Default::default() });
                    self.fx_first = std::thread::Builder::new().spawn(move || Scene::first(kind, k, pose, n)).ok();
                }
            }
            self.scene.fx_bmp = None;
            if self.scene.fx.is_none() {
                return false;
            }
        }
        let open = self.mode == Mode::Open || self.mode < Mode::Peek;
        let n = fx::Now { t: self.fx.t, hit: self.fx.beat.hit, loud: self.fx.beat.loud, age: self.fx.age, media: open && self.facts.tab == 0 && self.song.has, open, lower: Places::lower(&self.kit, &self.facts) };
        self.scene.stage(kind, k, self.spot().pose, n)
    }
    /// It moves: the island is open, and a song plays or it has just opened.
    fn fx_runs(&self) -> bool {
        !self.bar_on() && self.mode == Mode::Open && (self.song.playing || self.fx.age < FX_ENTRY || self.fx.rate > 0.02) && theme::now().is_some_and(|t| t.live.is_some())
    }
    fn fx_step(&self) -> Duration {
        if self.facts.sys.bat.is_some_and(|b| !b.1) { FX_SPARING } else { FX_EVERY }
    }
    /// Its clock goes on, by the song, once a step.
    fn fx_goes(&mut self, now: Instant) -> bool {
        if !self.fx_runs() || now - self.fx.at < self.fx_step() {
            return false;
        }
        let dt = (now - self.fx.at).as_secs_f32().min(0.1);
        self.fx.at = now;
        self.fx.beat.hear(if self.song.playing { nova_sys::audio::peak().unwrap_or(0.0) } else { 0.0 }, dt);
        let to = if self.song.playing || self.fx.age < 1.2 { 1.0 } else { 0.0 };
        self.fx.rate += (to - self.fx.rate) * (1.0 - (-dt / 0.35).exp());
        self.fx.t = (self.fx.t + dt * self.fx.rate) % 36000.0;
        self.fx.age += dt;
        self.stage(now)
    }

    // ---- drawing ----
    /// Draws what is due.
    fn step(&mut self, now: Instant) -> Result<Due> {
        let hops = self.hop_on(now);
        if self.covered || self.away {
            if std::mem::take(&mut self.shown) {
                self.set_touch(false);
                self.set_active(now, false);
                (self.hover, self.pinned, self.out_at) = (false, false, None);
                // nothing is kept for its moves while a game runs
                self.glide_stops();
                self.glide = None;
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                }
            }
            return Ok(Due::Later);
        }
        self.take_timer(now);
        self.facts.toast.level = self.m.level.get(now);
        self.facts.dot = self.m.news.get(now);
        let shaken = self.shaken.map_or(0.0, |t| shake((now - t).as_secs_f32()));
        if self.shaken.is_some_and(|t| (now - t).as_secs_f32() >= SHAKE) {
            (self.shaken, self.dirty) = (None, true);
        }
        if self.party.is_some_and(|t| (now - t).as_secs_f32() >= if self.mode == Mode::Peek { CHEER } else if self.mode == Mode::Toast && self.facts.toast.clear() { COMES } else { RINGS }) {
            self.party = None;
        }
        let tool = self.bar_step(now);
        if self.glides {
            return self.glide(now);
        }
        // over a browser there is only the whole picture: no part of it is put back alone
        let bar_up = self.facts.bar.is_some() && self.mode == Mode::Open;
        let travels = tool || hops || self.m.moving(now) || self.fade > 0 || self.shaken.is_some();
        let moving = travels || self.party.is_some();
        // an alert that stands still, with only its rings or its icon on their way: sixty pictures a second show it
        if !travels && moving && self.shown && !self.dirty && self.mode != Mode::Peek && now - self.drawn_at < PARTY_EVERY {
            self.look = self.look.min(self.drawn_at + PARTY_EVERY);
            return Ok(Due::Later);
        }
        // Landing is a frame of its own: the last one drawn on the move was still on its way, far from
        // the end after a stall, and would stay on the screen.
        let landed = std::mem::replace(&mut self.moved, moving) && !moving;
        // the closed island and the open one have scales of their own; one that grows is drawn at the end's
        let rest = self.open_zoom();
        let big = self.m.grow.to > 0.0 || self.m.grow.moving(now);
        let k = self.place.k * if self.mode != Mode::Open { 1.0 } else if big { grown(rest) } else { rest };
        if k != self.s.k {
            self.s.set_k(k);
            self.dirty = true;
        }
        // where in the window it is drawn
        let (x, y) = self.spot().anchor();
        let (x, y) = (x * self.place.k / k, y * self.place.k / k);
        let at = spot_in_window(&self.s, &self.frame(now, None), x, y);
        if self.s.at.replace(at) != at {
            self.dirty = true;
        }
        // the bar and its times move on their own
        self.facts.pos = match self.seek {
            Some(v) => v * self.song.dur,
            None => self.song.now(self.song_at),
        };
        let bar = if bar_up && self.facts.tab == 0 { (0, 0) } else if self.mode == Mode::Open && self.facts.tab == 0 && self.song.dur > 0.0 { (self.facts.pos as u32, (self.facts.pos / self.song.dur * 244.0 * self.s.k).round() as i32) } else if self.timer.active() && (self.mode == Mode::Compact || (self.mode == Mode::Open && self.facts.tab == 2)) {
            // its seconds, and its ring by half pixels
            let v = &self.facts.timer;
            (v.left.ceil() as u32, if self.mode == Mode::Open { (v.part * 707.0 * self.s.k) as i32 } else { 0 })
        } else if let Some(v) = self.facts.ai_shown().filter(|_| self.mode == Mode::Compact) {
            (v.secs, 0)
        } else if self.mode == Mode::Open && self.facts.tab == 4 {
            self.facts.sys.bars = self.m.loads.map(|a| a.get(now));
            if self.gliding(now) && now - self.drawn_at < BARS_EVERY {
                self.drawn_bar
            } else {
                let [a, b, c, d] = self.facts.sys.bars.map(|v| (v * 207.0 * self.s.k) as u32);
                (a << 16 | b, (c << 16 | d) as i32)
            }
        } else { (0, 0) };
        let wave = match self.mode {
            Mode::Card => !self.facts.paused,
            Mode::Peek => self.song.playing && !self.goal_shown(),
            Mode::Compact => !self.is_line() && !self.facts.timer.notch && !self.facts.taken(),
            Mode::Open => self.song.playing && self.facts.tab == 0 && !bar_up,
            _ => false,
        };
        let meters = self.mode == Mode::Open && self.facts.tab == 4 && !bar_up;
        // where only a button's light landed, its own place is enough
        let light = landed && self.lit_only && (self.under.is_some() || !(wave || meters));
        self.dirty |= landed && !light;
        // a moving theme goes on under all of it
        let live = self.fx_runs();
        if self.fx_first.as_ref().is_some_and(|f| f.is_finished()) && self.mode >= Mode::Peek {
            self.dirty = true;
        }
        if moving || light || self.dirty || !self.shown {
            self.lifting = None;
        } else if self.lifting.is_some() {
            if now - self.drawn_at >= WAVE_STEP {
                self.lift(now)?;
            }
            return Ok(Due::Wave);
        } else if self.over_fx.is_some() && bar != self.drawn_bar && !meters {
            self.relift(now)?;
            self.drawn_bar = bar;
            return Ok(if wave || live { Due::Wave } else { Due::Later });
        }
        if meters && !moving && !light && self.shown && !self.dirty && bar != self.drawn_bar && self.under.is_some() {
            self.draw_wave(now);
            self.drawn_bar = bar;
            return Ok(Due::Later);
        }
        if !moving && !light && self.shown && !self.dirty && bar == self.drawn_bar {
            if (wave || live) && now - self.drawn_at >= self.wave_step() {
                self.draw_wave(now);
            }
            // the bars moved less than a pixel: look again after the same wait, not at once
            if self.gliding(now) && now - self.drawn_at >= BARS_EVERY {
                self.drawn_at = now;
            }
            return Ok(if wave || live { Due::Wave } else { Due::Later });
        }
        if self.fade > 0 {
            let last = self.fade == 1;
            let mut glass = self.scene.take_glass();
            for (a, b) in glass.iter_mut().flatten().zip(&self.next_glass) {
                *a = if last { *b } else { ((*a as u16 + *b as u16 + 1) / 2) as u8 };
            }
            self.fade -= 1;
            if last {
                self.next_glass = Vec::new();
            }
            self.scene.set_glass(glass);
        }
        if self.mode == Mode::Open {
            // the light box follows the open tab while it widens
            let looks = self.m.looks(now);
            let to = Places::new(&self.kit, Rect::new(0.0, 0.0, OPEN.0, OPEN.1), &self.facts, &looks).thumb(self.facts.tab);
            self.m.thumb[0].go(now, to.0, 0.42, 0.0, SPRING);
            self.m.thumb[1].go(now, to.1, 0.42, 0.0, SPRING);
        }
        if let Some(g) = &mut self.glide {
            // its words are others now, and the pieces' when all is drawn again
            g.fresh[1] = false;
            g.wings = g.wings.map(|w| w && !self.dirty);
        }
        let fr = Frame { cx: WIN_W / 2.0 + shaken + self.m.pull.get(now), left: if moving || !wave { self.time_left() } else { None }, ..self.frame(now, if moving || bar_up { Some(self.clock(now)) } else { None }) };
        self.s.zoom.set((self.shift.2, fr.rect().center()));
        let t = Touch { hover: self.m.hover.map(|a| a.get(now)), press: self.m.press.map(|a| a.get(now)) };
        // a second of the timer in a still picture: only its own box, in the picture and on the screen
        let still = !bar_up && !moving && !light && self.over_fx.is_none() && self.shown && !self.dirty && !wave && !meters && (self.timer.active() || (self.mode == Mode::Compact && self.facts.ai_shown().is_some())) && self.facts.rec.is_none() && self.facts.face != Face::Ring;
        // a button that lights up: only its own place, the rest of the picture stays
        let button = (!bar_up && (moving || light) && self.mode == Mode::Open && self.shown && !self.dirty && bar == self.drawn_bar && self.fade == 0 && self.shaken.is_none() && self.party.is_none() && !self.m.travels(now) && self.over_fx.is_none() && self.scene.fx.is_none()).then(|| {
            let p = Places::new(&self.kit, fr.room(), &self.facts, &fr.tabs);
            let b = self.m.lit(now).chain(self.lit_last.iter().copied()).map(|i| p.area(i)).reduce(|a, b| a.with(b))?;
            // what moves on its own over the picture is not in it: a box across that is the whole picture's
            let apart = self.under.as_ref().is_none_or(|(rc, _)| {
                let (l, t, r, b) = on_screen(b, at, self.s.k);
                r <= rc.left || l >= rc.right || b <= rc.top || t >= rc.bottom
            });
            apart.then_some(b)
        }).flatten();
        (self.lit_last, self.lit_only) = (self.m.lit(now).collect(), button.is_some());
        let fr = if button.is_some() { Frame { wave: None, ..fr } } else { fr };
        let only = button.or_else(|| still.then(|| self.scene.timer_box(&fr, &self.facts)));
        let clock = self.say_volume();
        // (while the island grows its effect stands still: nothing more to draw then)
        if self.mode >= Mode::Peek || moving {
            if fr.open == Layer::IN && fr.w >= 0.97 * OPEN.0 && fr.h >= 0.97 * OPEN.1 {
                self.fx_goes(now);
            }
            if self.mode >= Mode::Peek {
                self.stage(now);
            }
        }
        if self.facts.face != Face::Sound && self.mode == Mode::Compact && self.facts.played == Played::Full {
            self.facts.beat = self.hear_closed();
        }
        self.over_fx = None;
        let drawn = self.scene.draw_in(&self.kit, &self.s, &fr, &self.facts, &t, only);
        if !moving && only.is_none() && self.mode == Mode::Open && self.scene.over_box(&self.s, &fr).is_some() {
            self.lifting = Some(Lifting::White);
        }
        if let Some(c) = clock {
            (self.facts.time, self.facts.temp) = c;
        }
        drawn?;
        if let Some(b) = only {
            let (left, top, right, bottom) = on_screen(b, at, self.s.k);
            self.put(Some(RECT { left: left.max(0), top: top.max(0), right: right.min(self.s.w), bottom: bottom.min(self.s.h) }));
            if button.is_some() {
                if wave && self.under.is_some() && now - self.drawn_at >= self.wave_step() {
                    self.draw_wave(now);
                }
                self.film(now, now.elapsed().as_secs_f32() * 1000.0, true)?;
                return Ok(Due::Now);
            }
            (self.drawn_bar, self.drawn_at) = (bar, now);
            self.film(now, 0.0, false)?;
            return Ok(Due::Later);
        }
        self.under = None;
        if !moving {
            self.scene.settle(!self.clear() && self.inside.is_none());
            // one that is only covered, by an alert or the island opened over it, comes back with its words
            if self.card.is_none() {
                self.scene.set_card(None);
            }
            self.kit.trim();
            if wave || meters {
                let r = if meters { self.scene.bars(&self.s, &fr, &Facts { sys: Default::default(), ..self.facts.clone() }) } else if self.mode == Mode::Card { self.scene.time_bar(&self.s, &fr, None) } else { self.scene.wave(&self.kit, &self.s, &fr, &self.facts, None) };
                let k = self.s.k;
                let (left, top) = ((at.0 + (r.x * k) as i32 - 1).clamp(0, self.s.w - 1), (at.1 + (r.y * k) as i32 - 1).clamp(0, self.s.h - 1));
                // never past the picture's edge
                let rc = RECT { left, top, right: (at.0 + ((r.x + r.w) * k) as i32 + 2).clamp(left + 1, self.s.w), bottom: (at.1 + ((r.y + r.h) * k) as i32 + 2).clamp(top + 1, self.s.h) };
                self.under = Some((rc, self.rows(rc).flat_map(|r| self.s.pixels()[r].to_vec()).collect()));
                self.tick(now, &fr);
            }
        }
        (self.dirty, self.drawn_bar, self.drawn_at) = (false, bar, now);
        // the island and its shadow, now and in the picture before: the rest is empty in both
        // (a card's shadow goes further than the island's: what it leaves unpainted stays on the screen)
        let (r, k, m) = (fr.rect(), self.s.k, 32.0 + 80.0 * fr.carded);
        let now_at = RECT { left: (at.0 + ((r.x - m) * k) as i32).max(0), top: 0, right: (at.0 + ((r.x + r.w + m) * k) as i32).min(self.s.w), bottom: (at.1 + ((r.h + m) * k) as i32).min(self.s.h) };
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
        self.film(now, t_draw.as_secs_f32() * 1000.0, moving)?;
        Ok(if moving { Due::Now } else if wave || live || self.lifting.is_some() || self.fx_first.is_some() { Due::Wave } else { Due::Later })
    }

    /// The wheel's volume, for a moment where the clock is; what was there before.
    fn say_volume(&mut self) -> Option<(String, Option<String>)> {
        self.vol_shown?;
        let vol = if self.facts.muted { "Muted".into() } else { format!("{:.0}%", self.facts.vol * 100.0) };
        Some((std::mem::replace(&mut self.facts.time, vol), self.facts.temp.replace("Volume".into())))
    }
    /// The still picture, or a box of it, over one grey in the effect's place. It stays off the screen.
    fn draw_on(&mut self, grey: f32, now: Instant, only: Option<Rect>) -> Result<()> {
        let fr = self.frame(now, None);
        let t = Touch { hover: self.m.hover.map(|a| a.get(now)), press: self.m.press.map(|a| a.get(now)) };
        let clock = self.say_volume();
        let drawn = self.scene.draw_on(grey, &self.kit, &self.s, &fr, &self.facts, &t, only);
        if let Some(c) = clock {
            (self.facts.time, self.facts.temp) = c;
        }
        drawn
    }
    /// The next part of taking the still picture apart; after the last one only the effect is drawn.
    fn lift(&mut self, now: Instant) -> Result<()> {
        match self.lifting.take() {
            Some(Lifting::White) => {
                let Some(at) = self.scene.over_box(&self.s, &self.frame(now, None)) else { return Ok(()) };
                self.draw_on(255.0, now, None)?;
                self.lifting = Some(Lifting::Black(at, Over::cut(&self.s, at)));
                self.drawn_at = now;
            }
            Some(Lifting::Black(at, white)) => {
                self.draw_on(0.0, now, None)?;
                self.over_fx = Some(Over::new(at, &white, Over::cut(&self.s, at)));
                self.scene.fx_bmp = None;
                self.draw_wave(now);
                self.kit.trim();
            }
            None => {}
        }
        Ok(())
    }
    /// A second went by over a moving theme: only its box is taken apart again.
    fn relift(&mut self, now: Instant) -> Result<()> {
        let (fr, k, at) = (self.frame(now, None), self.s.k, self.s.at.get());
        let Some((b, all)) = self.scene.ticking(&self.kit, &fr, &self.facts).zip(self.over_fx.as_ref().map(|o| o.at)) else {
            self.dirty = true;
            return Ok(());
        };
        // two pixels less than what is drawn, on each side: a clip's own edge is never taken
        let r = RECT {
            left: (at.0 + (b.x * k) as i32).max(all.left),
            top: (at.1 + (b.y * k) as i32).max(all.top),
            right: (at.0 + ((b.x + b.w) * k) as i32).min(all.right),
            bottom: (at.1 + ((b.y + b.h) * k) as i32).min(all.bottom),
        };
        let more = Some(b.inset(-2.0));
        self.draw_on(255.0, now, more)?;
        let white = Over::cut(&self.s, r);
        self.draw_on(0.0, now, more)?;
        let over = Over::cut(&self.s, r);
        if let Some(o) = &mut self.over_fx {
            o.patch(r, &white, &over);
        }
        self.draw_wave(now);
        Ok(())
    }

    /// A trial's frame: its times, and its picture where asked.
    fn film(&mut self, now: Instant, drawn: f32, moving: bool) -> Result<()> {
        let Some(dir) = &self.trial.film else { return Ok(()) };
        if self.shift != ((0.0, 0.0), 1.0, 1.0) || self.hop.is_some() {
            let (p, ((dx, dy), alpha, big)) = (self.spot(), self.shift);
            self.sent.push(format!("hop {:.3} {:?} {dx:.1} {dy:.1} {alpha:.2} {big:.2} w {:.0}", (now - self.start).as_secs_f32(), p.pose, self.m.w.get(now)));
        }
        self.times.push(((now - self.start).as_secs_f32(), drawn, now.elapsed().as_secs_f32() * 1000.0));
        if std::env::var_os("NT_PICTURES").is_some_and(|v| moving || v == "all" || self.times.len() < 4) {
            let p = Pixels { w: self.s.w as usize, h: self.s.h as usize, px: self.s.pixels().to_vec() };
            self.kit.write_png(&format!("{dir}/{:07.0}.png", (now - self.start).as_secs_f32() * 1000.0), &p)?;
        }
        Ok(())
    }

    /// What moves on its own over a still picture: the wave, the System tab's bars, or the card's time.
    fn tick(&self, now: Instant, fr: &Frame) {
        if self.mode == Mode::Card {
            self.scene.time_bar(&self.s, fr, self.time_left());
        } else if self.mode == Mode::Open && self.facts.tab == 4 {
            self.scene.bars(&self.s, fr, &self.facts);
        } else {
            self.scene.wave(&self.kit, &self.s, fr, &self.facts, Some(self.clock(now)));
        }
    }

    /// The card's time as the page shows it: a quarter of a second behind (its bar's transition).
    fn time_left(&self) -> Option<f32> {
        Some(self.card.map_or(0.0, |(left, whole)| ((left + 0.25) / whole).clamp(0.0, 1.0)))
    }

    /// The wave's own clock (an hour at most: finer steps than a day's seconds have).
    fn clock(&self, now: Instant) -> f32 {
        ((now - self.start).as_secs_f64() % 3600.0) as f32
    }

    fn frame(&self, now: Instant, wave: Option<f32>) -> Frame {
        let m = &self.m;
        let (by, k) = (self.swollen(now), self.place.k / self.s.k);
        Frame {
            pose: self.spot().pose,
            cx: WIN_W / 2.0,
            w: near(m.w.get(now) * by * k, OPEN.0),
            h: near(m.h.get(now) * by * k, OPEN.1),
            r: near(m.r.get(now).max(0.0) * by * k, OPEN.2),
            outer: near(k, 1.0),
            inner: near(self.open_zoom() * by * k, 1.0),
            whole: self.three && !self.bar_on(),
            is_line: self.is_line(),
            shadow: m.shadow.get(now),
            tint: m.tint.get(now),
            look: self.look_of(self.mode),
            carded: m.carded.get(now),
            glow: m.glow.get(now),
            info: m.info.get(now),
            compact: m.compact.get(now),
            toast: m.toast.get(now),
            card: m.card.get(now),
            open: m.open.get(now),
            peek: m.peek.get(now),
            tabs: m.looks(now),
            thumb: (m.thumb[0].get(now), m.thumb[1].get(now)),
            view: m.view.get(now),
            left: None,
            art: m.art.get(now),
            art_glow: m.art_glow.get(now),
            wave,
            gear: m.gear.get(now),
            solid: self.recording,
            dots: match self.mode {
                _ if self.is_line() => Dots::None,
                Mode::Toast => Dots::Toast,
                Mode::Open | Mode::Card | Mode::Peek => Dots::Open,
                _ => Dots::Closed,
            },
            dot: m.dot.get(now),
            party: self.party.map(|t| (now - t).as_secs_f32()),
            mark: self.facts.marks() > 0 && self.mode < Mode::Toast && !self.is_line() && !self.m.side,
        }
    }

    fn look_of(&self, mode: Mode) -> Look {
        match mode {
            Mode::Open | Mode::Peek => Look::Open,
            Mode::Toast if self.facts.toast.clear() => Look::Note,
            Mode::Toast if self.facts.toast.lost() => Look::Lost,
            Mode::Card => Look::Card,
            Mode::Toast if self.facts.toast.note == Note::Prayer => Look::Alert,
            _ => Look::Closed,
        }
    }

    fn rows(&self, r: RECT) -> impl Iterator<Item = std::ops::Range<usize>> {
        let w = self.s.w;
        (r.top.max(0)..r.bottom).map(move |y| ((y * w + r.left) * 4) as usize..((y * w + r.right) * 4) as usize)
    }

    /// Only the wave moves: its little box is put back and drawn again.
    /// The sound line moves half as often as the wave: it is wider.
    fn wave_step(&self) -> Duration {
        if self.lifting.is_some() || self.fx_first.is_some() {
            return WAVE_STEP;
        }
        if self.over_fx.is_some() {
            return self.fx_step();
        }
        if self.mode == Mode::Compact && self.facts.played == Played::Full && self.facts.face.has_room() && !self.m.side {
            return WAVE_STEP * 2;
        }
        if self.facts.face == Face::Sound && self.mode == Mode::Compact { WAVE_STEP * 2 } else { WAVE_STEP }
    }

    /// How loud the song is on the closed notch: up at once, down softly.
    fn hear_closed(&mut self) -> f32 {
        let dt = self.fx.at.elapsed().as_secs_f32().min(0.1);
        self.fx.at = Instant::now();
        self.fx.beat.hear(nova_sys::audio::peak().unwrap_or(0.0), dt);
        (0.75 * self.fx.beat.loud + 0.45 * self.fx.beat.hit).min(1.0)
    }

    fn draw_wave(&mut self, now: Instant) {
        if self.over_fx.is_some() {
            self.fx_goes(now);
            if let Some((over, fx)) = self.over_fx.as_ref().zip(self.scene.fx.as_ref()) {
                over.lay(&self.s, fx);
            }
            if (self.facts.tab == 0 && self.song.playing) || self.facts.tab == 4 {
                self.tick(now, &self.frame(now, None));
            }
            self.put(self.over_fx.as_ref().map(|o| o.at));
            self.drawn_at = now;
            return;
        }
        if self.mode == Mode::Compact && self.facts.played == Played::Full && self.facts.face.has_room() && !self.m.side {
            self.facts.beat = self.hear_closed();
        }
        if self.facts.face == Face::Sound && self.mode == Mode::Compact {
            self.facts.beat = nova_sys::audio::peak().unwrap_or(0.0);
        }
        let Some((rc, px)) = &self.under else {
            self.dirty = true;
            return;
        };
        let line = ((rc.right - rc.left) * 4) as usize;
        for (to, from) in self.rows(*rc).zip(px.chunks_exact(line)) {
            self.s.pixels_mut()[to].copy_from_slice(from);
        }
        self.tick(now, &self.frame(now, None));
        self.put(Some(*rc));
        self.drawn_at = now;
    }

    /// The picture to the screen, or the part of it that changed.
    fn put(&self, part: Option<RECT>) {
        let size = SIZE { cx: self.s.w, cy: self.s.h };
        let ((dx, dy), alpha, _) = self.shift;
        let px = |v: f32| (v * self.place.k).round() as i32;
        let (at, zero) = (POINT { x: self.spot().x() + px(dx), y: self.spot().y() + px(dy) }, POINT::default());
        // (while Windows moves its pictures it is only there for the mouse)
        let alpha = if self.glide.as_ref().is_some_and(|g| g.on) { 1 } else { (alpha * self.bar.alpha as f32).round() as u8 };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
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

    #[test]
    fn a_browser_that_comes_and_goes_fast_moves_nothing() {
        let t = Instant::now();
        let at = |ms: u64| t + Duration::from_millis(ms);
        let mut s = Steady::default();
        // up, and a browser every 200 ms for 200 ms: it stays up
        assert!((0..100).all(|i| !s.due(at(i * 40), i / 5 % 2 == 0, false)));
        // one that stays: once, a moment later
        assert!(!s.due(at(5000), true, false));
        assert!(!s.due(at(5200), true, false));
        assert!(s.due(at(5250), true, false));
        // down, and the browser away for 500 ms at a time: it stays down
        assert!((0..100).all(|i| !s.due(at(6000 + i * 100), i % 6 == 0, true)));
        assert!(!s.due(at(19000), true, true));
        assert!(!s.due(at(20000), false, true));
        assert!(!s.due(at(20599), false, true));
        assert!(s.due(at(20600), false, true));
    }
    #[test]
    fn the_window_holds_the_open_island_at_any_size() {
        for classic in [true, false] {
            theme::set_classic(classic);
            for c in [70.0, 100.0, 130.0] {
                for o in [70.0, 100.0, 130.0] {
                    // the pieces with the mouse on them too
                    let (zoom, by) = (if classic { rest((c, o)) } else { grown(rest((c, o))) }, window_grows((c, o)));
                    assert!(OPEN.0 * zoom + 64.0 <= WIN_W * by && OPEN.1 * zoom + 32.0 <= WIN_H * by, "{c} {o}");
                }
            }
        }
        assert_eq!(window_grows((100.0, 100.0)), 1.0);
    }
    #[test]
    fn a_swipe_is_one_song() {
        let t = Instant::now();
        let mut r = Roll(0, t);
        // little steps, then what the touchpad sends after the fingers left it
        let said: Vec<_> = (0..60).filter_map(|i| r.add(t + Duration::from_millis(i * 10), 30)).collect();
        assert_eq!(said, [true]);
        assert_eq!((r.add(t + Duration::from_secs(2), -100), r.add(t + Duration::from_millis(2010), -20)), (None, Some(false)));
    }

    #[test]
    fn shakes_twice() {
        assert_eq!([-0.1, 0.0, 0.1125, 0.3375, 0.5625, 0.9].map(|t| shake(t).round()), [0.0, 0.0, -6.0, 6.0, -6.0, 0.0]);
    }

    /// The page's own values while it opens, closes and turns back half way (ref.mjs motion).
    #[test]
    fn tabs_switch_like_the_page() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let text = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/ref/out/tabs.txt"));
        let rows: Vec<Vec<f32>> = text.lines().map(|l| l.split(' ').map(|v| v.parse().unwrap()).collect()).collect();
        let kit = Kit::new(1.25).unwrap();
        let facts = Facts { tab: 1, ..Default::default() };
        let t = Instant::now();
        let mut m = Moves::new();
        m.tab(t, 1);
        let mut far = [0f32; 10];
        for row in &rows {
            let at = t + Duration::from_secs_f32((row[0] - rows[0][0]) / 1000.0);
            let looks = m.looks(at);
            let room = |i: usize| looks[i].room.min(kit.measure(TAB_NAMES[i], tab_font(i == 1)));
            let view = m.view.get(at);
            let ours = [m.thumb[0].get(at), m.thumb[1].get(at), room(0), looks[0].name, looks[0].gap, room(1), looks[1].name, looks[1].gap, view.clamp(0.0, 1.0), 8.0 * (1.0 - view)];
            for (i, (a, b)) in ours.iter().zip(&row[1..]).enumerate() {
                far[i] = far[i].max((a - b).abs());
            }
            let to = Places::new(&kit, Rect::new(0.0, 0.0, OPEN.0, OPEN.1), &facts, &looks).thumb(1);
            m.thumb[0].go(at, to.0, 0.42, 0.0, SPRING);
            m.thumb[1].go(at, to.1, 0.42, 0.0, SPRING);
        }
        println!("farthest: {far:?}");
        // the box is a frame late in the page at times: in one it runs 3 px and narrows 2 (and a name's
        // room ends with its own width, in Notchy's font)
        assert!(rows.len() > 100 && far.iter().zip([3.5, 2.1, 2.5, 0.04, 0.3, 2.5, 0.04, 0.3, 0.04, 0.3]).all(|(f, most)| *f <= most), "{far:?}");
    }

    #[test]
    fn moves_like_the_page() {
        let text = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/ref/out/motion.txt"));
        let rows: Vec<Vec<&str>> = text.lines().map(|l| l.split(' ').collect()).collect();
        assert_eq!(rows.len(), 31);
        let t = Instant::now();
        let mut far = Vec::new();
        for name in ["open", "close", "back"] {
            let mut m = Moves::new();
            m.shape(t, Mode::Compact, false, false, true, TOAST, (false, false), (0, false));
            let mut from = t + Duration::from_secs(2);
            m.shape(from, Mode::Open, false, false, true, TOAST, (false, false), (0, false));
            if name != "open" {
                from += Duration::from_millis(if name == "close" { 2000 } else { 200 });
                m.shape(from, Mode::Compact, true, false, true, TOAST, (false, false), (0, false));
            }
            for row in rows.iter().filter(|r| r[0] == name) {
                let mut n: Vec<f32> = row[1..].iter().map(|v| v.parse().unwrap()).collect();
                // the page's closed notch is 170 wide, and goes to the same open card
                n[1] = OPEN.0 - (OPEN.0 - n[1]) * (OPEN.0 - COMPACT.0) / (OPEN.0 - 170.0);
                let at = from + Duration::from_millis(n[0] as u64);
                let (c, o) = (m.compact.get(at), m.open.get(at));
                let tint = TINT_CLOSED.mix(TINT_OPEN, m.tint.get(at).clamp(0.0, 1.0)).3;
                let ours = [m.w.get(at), m.h.get(at), m.r.get(at), m.shadow.get(at), tint, m.glow.get(at), c.opacity, c.blur, c.scale, o.opacity, o.blur, o.scale];
                // on the way in our words are sooner than the page's, on purpose: opens_sooner_than_the_page()
                let same = if name == "close" { 12 } else { 9 };
                for (i, (a, b)) in ours.iter().zip(&n[1..]).take(same).enumerate() {
                    if (a - b).abs() > if i < 3 { 0.6 } else { 0.03 } {
                        far.push(format!("{name} {} ms, value {i}: {a:.3} here, {b:.3} in the page", n[0]));
                    }
                }
            }
        }
        assert!(far.is_empty(), "{}", far.join("\n"));
    }

    #[test]
    fn opens_without_passing_its_size() {
        let t = Instant::now();
        let at = |ms: u64| t + Duration::from_millis(ms);
        let mut m = Moves::new();
        (m.three, m.zoom) = (true, 0.88);
        let go = |m: &mut Moves, at, mode, less| m.shape(at, mode, less, false, false, TOAST, (false, false), (0, false));
        go(&mut m, t, Mode::Open, false);
        let w: Vec<f32> = (0..=50).map(|i| m.w.get(at(i * 10))).collect();
        assert!(w.windows(2).all(|p| p[0] <= p[1]) && w[0] == IDLE.0 && w[50] == OPEN.0 * 0.88, "{w:?}");
        // most of the way in a third of the time
        assert!(w[17] > IDLE.0 + 0.75 * (w[50] - w[0]), "{w:?}");
        go(&mut m, at(1000), Mode::Idle, true);
        // the pieces beside it go first; and it closes sooner than it opens
        let w: Vec<f32> = (0..=43).map(|i| m.w.get(at(1000 + i * 10))).collect();
        assert!(w.windows(2).all(|p| p[0] >= p[1]) && w[9] == w[0] && w[43] == IDLE.0, "{w:?}");
    }

    #[test]
    fn the_glass_follows_a_change_but_not_a_film() {
        let mut b = Behind::default();
        let mut see = |v: u8, title: u16| b.changed(Some(vec![v]), (1, vec![title]));
        // the first looks: a new window in front, and nothing to compare the strips with
        assert_eq!((0..30).filter(|_| see(1, 0)).count(), 9);
        assert!(!see(1, 0) && see(2, 0) && see(2, 0) && see(2, 0) && !see(2, 0));
        // a film: a second of looks, then only as often as before
        assert_eq!((3..63).filter(|v| see(*v, 0)).count(), 17);
        // another tab, the film still playing: followed at once
        assert!(see(63, 1));
        // it stops: followed again
        assert!((0..30).filter(|_| see(63, 1)).count() < 12);
        assert!(!see(63, 1) && see(1, 1) && see(1, 1) && see(1, 1) && !see(1, 1));
        // another tab that looks the same around the island: looked at until it is drawn
        assert_eq!((0..30).filter(|_| see(1, 2)).count(), 9);
    }
    #[test]
    fn opens_sooner_than_the_page() {
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        let (mut ours, mut page) = (Fade::new(Layer::OUT), Fade::new(Layer::OUT));
        ours.show_open(t, true, SPRING);
        page.show(t, true);
        assert!(ours.get(at(170)).opacity > 0.9 && page.get(at(170)).opacity < 0.5);
        assert_eq!(ours.get(at(500)), Layer::IN);
    }

    /// The mouse at 16 ms steps from x 0, each step `by` px; when it opens, in ms.
    fn opens_after(line: bool, by: impl Fn(u64) -> f32) -> Option<u64> {
        let (t, mut p, mut x) = (Instant::now(), Pace::default(), -50.0);
        for ms in (0..3000).step_by(16) {
            let now = t + Duration::from_millis(ms);
            p.see(now, (x, 5.0), if line { STILL } else { CALM });
            if p.opens(t, line).is_some_and(|o| now >= o) {
                return Some(ms);
            }
            x += by(ms);
            // out at the notch's other side
            if x > 158.0 {
                return None;
            }
        }
        None
    }

    #[test]
    fn a_mouse_that_stops_opens_it_soon() {
        assert!((120..=160).contains(&opens_after(false, |_| 0.0).unwrap()), "stopped at once");
        // 60 ms of braking, then still
        assert!((150..=220).contains(&opens_after(false, |ms| if ms < 60 { 12.0 } else { 0.0 }).unwrap()));
        assert_eq!(opens_after(false, |_| 16.0), None, "passing, 1000 px a second");
        assert!((280..=296).contains(&opens_after(false, |_| 5.0).unwrap()), "slowly over it: as before");
        // over a browser's tabs only a still one
        assert!((1000..=1040).contains(&opens_after(true, |_| 0.0).unwrap()));
        assert_eq!(opens_after(true, |_| 2.0), None);
    }

    #[test]
    fn the_closed_notch_answers_the_mouse() {
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        let go = |m: &mut Moves, now, mode, shrinking| m.shape(now, mode, shrinking, false, false, TOAST, (false, false), (0, false));
        let mut m = Moves::new();
        go(&mut m, t, Mode::Idle, false);
        assert!(!m.moving(t));
        m.touched = true;
        go(&mut m, t, Mode::Idle, false);
        assert!((m.w.get(at(50)) - IDLE.0) > 4.0 && !m.moving(at(161)));
        assert_eq!((m.w.get(at(200)), m.h.get(at(200))), (IDLE.0 + SWELL.0, IDLE.1 + SWELL.1));
        m.touched = false;
        go(&mut m, at(200), Mode::Idle, false);
        assert_eq!((m.w.get(at(400)), m.moving(at(361))), (IDLE.0, false));
        // as the thin line it stays as it is
        m.touched = true;
        m.shape(at(400), Mode::Idle, false, true, false, TOAST, (false, false), (0, false));
        assert_eq!(m.w.to, LINE.0);
    }
}
