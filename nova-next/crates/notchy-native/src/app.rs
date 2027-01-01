// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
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

mod reminders;
mod goals;
mod match_alerts;
mod faces;
mod notices;
mod recording;
mod timing;
mod volume;
mod notes;
mod between;
mod boosting;
mod numbers;
mod player;
mod places;
mod mouse;
mod press;
mod input;
mod shape;
mod glass;
mod effects;
mod draw;
mod alerts;
mod bar;
mod from_phone;
mod drag;
mod glide;
mod new_version;
mod month;
mod tall;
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
/// Settings' sizes, percent: the closed notch's (all that isn't open goes with it) and the open island's, and
/// the same two over a browser.
static SIZES: [std::sync::atomic::AtomicU32; 4] = [const { std::sync::atomic::AtomicU32::new(100) }; 4];
/// The closed notch's and the open island's, docked out of a browser's way or not.
fn sizes(docked: bool) -> (f32, f32) {
    let at = |i: usize| SIZES[i].load(std::sync::atomic::Ordering::Relaxed) as f32;
    if docked { (at(2), at(3)) } else { (at(0), at(1)) }
}
/// True when Settings has others than before.
fn set_sizes(f: &Features) -> bool {
    let was = (sizes(false), sizes(true));
    for (to, key) in SIZES.iter().zip(["closedSize", "openSize", "browserSize", "browserOpenSize"]) {
        to.store(f.get()[key].as_f64().unwrap_or(100.0).clamp(70.0, 130.0) as u32, std::sync::atomic::Ordering::Relaxed);
    }
    (sizes(false), sizes(true)) != was
}
/// How much bigger than WIN_W x WIN_H the window is: a big open island over a small closed notch needs it,
/// and over a browser the bar with a tool open.
fn window_grows(sizes: (f32, f32), docked: bool) -> f32 {
    if docked { sizes.1 / sizes.0 } else { rest(sizes) }.max(1.0)
}
/// How high the window is for the highest tab of the three pieces, with the mouse on it.
fn highest(sizes: (f32, f32)) -> f32 {
    crate::scene::HIGH * grown(rest(sizes)) + 32.0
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
    /// how high it opens as the wide island: more for some tabs
    high: f32,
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
        Moves { side: false, low: false, bar: None, high: OPEN.1, three: false, zoom: 1.0, grow: z, fold: z, touched: false, w: Anim::new(IDLE.0), h: Anim::new(IDLE.1), r: Anim::new(IDLE.2), shadow: z, tint: z, glow: z, info: Fade::new(Layer::IN), compact: Fade::new(Layer::OUT), toast: Fade::new(Layer::OUT), card: Fade::new(Layer::OUT), open: Fade::new(Layer::OUT), peek: Fade::new(Layer::OUT), carded: z, tabs: tab_looks(0).map(|l| [l.gap, l.room, l.name, l.ink].map(Anim::new)), thumb: [Anim::new(3.0), Anim::new(86.0)], view: Anim::new(1.0), art: z, art_glow: z, gear: z, pull: z, ring: z, level: z, loads: [z; 4], news: z, dot: Anim::new(1.0), hover: [z; TARGETS], press: [z; TARGETS] }
    }
    /// Where everything goes for this mode (style.css's transitions). `own`: the alert's or the card's size.
    fn shape(&mut self, now: Instant, mode: Mode, shrinking: bool, line: bool, song: bool, own: (f32, f32, f32), (alert, clear): (bool, bool), (marks, dots): (u8, bool)) {
        let open = mode >= Mode::Peek || (mode == Mode::Toast && clear);
        let touched = self.touched && mode <= Mode::Compact && !line;
        let size = match mode {
            // (the page keeps another size here, wider and lower: this one is what its tabs were made for)
            Mode::Open => self.bar.unwrap_or((OPEN.0 * self.zoom, self.high * self.zoom, OPEN.2 * self.zoom)),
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
/// is in the surface's own px, whatever scale it draws at, and so is `edge`: one px of the closed notch's.
pub fn spot_in_window(s: &Surface, fr: &Frame, x: f32, y: f32, edge: f32) -> (i32, i32) {
    let r = Frame { cx: WIN_W / 2.0, ..fr.clone() }.rect();
    let px = |v: f32| (v * s.k).round() as i32;
    let b = s.snap_rect(r);
    let (wide, tall) = (s.w as f32 / s.k, s.h as f32 / s.k);
    match fr.pose {
        Pose::Left => (-px(b.x), px((y - r.h / 2.0).clamp(4.0 * edge, (tall - r.h - 4.0 * edge).max(4.0 * edge)))),
        Pose::Right => (s.w - px(b.x + b.w), px((y - r.h / 2.0).clamp(4.0 * edge, (tall - r.h - 4.0 * edge).max(4.0 * edge)))),
        p => {
            let left = (x - r.w / 2.0).clamp(4.0 * edge, (wide - r.w - 4.0 * edge).max(4.0 * edge));
            (px(left - r.x), if p == Pose::Top { 0 } else { px(y.clamp(0.0, (tall - r.h - 6.0 * edge).max(0.0))) })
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
        Place::sized_at(p, mid, down, pose, false)
    }
    /// The same, out of a browser's way: on the display's bottom or its left side.
    fn docked(p: POINT, pose: Pose) -> Place {
        let at = |down| Place::sized_at(p, 0.0, down, pose, true);
        let (from, to) = at(0.0).work;
        at(if pose.side() { (from + to) / 2.0 } else { to })
    }
    fn sized_at(p: POINT, mid: f32, down: f32, pose: Pose, docked: bool) -> Place {
        let sizes = sizes(docked);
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
            // (on a side it opens higher than wide, and some tabs of the wide one are higher)
            let least = if pose.side() && !theme::classic() { tall::window(docked).1 } else if !docked && !theme::classic() { highest(sizes) } else { 0.0 };
            Place { left: mi.rcMonitor.left, top: mi.rcMonitor.top, width, k, mid: if pose == Pose::Top && mid.abs() < 40.0 { 0.0 } else { mid.clamp(-room, room) }, down, pose, work, win: (WIN_W * window_grows(sizes, docked), (WIN_H * window_grows(sizes, docked)).max(least)) }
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
        // one that floats close to the top still floats, and one at the bottom stays there
        let end = self.work.1 - 40.0 - self.down < 1.0;
        Place::at(p, self.mid * by, if self.pose == Pose::Low && end { f32::MAX } else if self.pose == Pose::Low { (self.down * by).max(28.0) } else { self.down * by }, self.pose)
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
    /// let go of, on its way to the edge
    slip: Option<drag::Slip>,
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
    between: between::Between,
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
    /// goals not shown yet: two at once come one after the other
    goals: std::collections::VecDeque<(matches::Match, matches::Goal)>,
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
    pull: boosting::Pull,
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
        // a hidden trial does not take the lock: the user's own Notchy would not start while it runs
        let _one = if trial.hidden { None } else { Some(CreateMutexW(None, true, w!("NotchyNative.one"))?) };
        if _one.is_some() && GetLastError() == ERROR_ALREADY_EXISTS {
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
        if !trial.hidden {
            let _ = RegisterHotKey(Some(hwnd), 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 'I' as u32);
        }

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
        known.alerts = crate::match_alerts::Alerts::load(&Store::new(dir.clone()));
        known.follow(matches::Follow::load(&Store::new(dir.clone())));
        // a new version is looked for a minute after start
        let first_look = Duration::from_secs(if trial.hidden { 2 } else { 60 });
        let mut app = App {
            hwnd, trial, times: Vec::new(), sent: Vec::new(), place, kit, s, scene: Scene::new(), m: Moves::new(), tx, system, glass, sound, sound_at: now, vol_due: None, app_due: None, vol_sent: now, slide: None,
            seen, seen_now: (false, true, false), bright_due: None, bright_sent: now, bright_until: now, hot_at: None,
            lists: Lists::load(Store::new(dir.clone()), Store::new(theirs())), copies: None, blinked: now, half: 0, month: None, noting: false, keys_from: 0,
            song: Song::default(), song_at: now, play_lock: None, between: Default::default(), facts, vol_until: now, vol_known: false, lines: Vec::new(), seek: None, down: None, over: None,
            mode: Mode::Idle, shrinking: false, active: false, hover: false, out_at: None, pinned: false, screened: false, aside: false, inside: None, pace: Pace::default(), lit_last: Vec::new(), lit_only: false, look: now, closing: false, far: true, line: false, steady: Steady::default(), hop: None, near: Anim::new(1.0), shift: ((0.0, 0.0), 1.0, 1.0), browser: None, full: true, covered: true, recording: false, take: None, phone: None, front: 0, shown: false,
            days: timer::load(&dir), timer: Timer::default(), alarm: None, shaken: None, party: None, ai: ai::Ai::new(), ai_view: None, ai_rings: false, game: (0, None),
            dir, features, prayer: None, looked: now_ms() - 60e3, toast_until: None, adhan: None, cal_url: String::new(), calendar: None, meetings: Meetings::default(), matches: known, goals: Default::default(), zone: nova_prayer::icu::default_zone(), times_file: None, act: None, note_h: 0.0, heard: Heard::default(), focused: false, held_back: 0, count: Default::default(), news: false, notes: None, ctx, weather, dots, peek_until: None, bag: Vec::new(), remind_at: 0.0, card: None, card_h: 140.0, card_cursor: (0.0, 0.0), counted: now, copied_until: None, oops_until: None, popping: false, away: false, press: None, touch: false, swipe: None, roll: Roll(0, now), rest: None, vol_shown: None, grab: (0.0, 0.0), leave: false,
            three, slip: None, wings: None, glide: None, alert: None, glides: false, no_glide: None, glass_wait: None, home: None, bar: bar::Bar::new(), turned: (0, None), mouse: None,
            glass_asked: false, glass_at: None, next_glass: Vec::new(), fade: 0,
            start: now, dirty: true, moved: false, update: None, update_at: now + first_look, ask_at: now, updating: false, install_now: false, boost_until: None, pull: Default::default(), under: None, fx: Moving { t: 3.0, age: 0.0, rate: 0.0, beat: fx::Beat::default(), at: now }, over_fx: None, fx_first: None, lifting: None, drawn_bar: (0, 0), drawn_at: now, reach: RECT::default(), layout: HKL::default(), failed: 0,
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
            if self.facts.sys.pull.is_some() {
                until = until.min(self.drawn_at + PARTY_EVERY);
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
        let spot = |f: &Features| ((f.bool("browserLine"), f.bool("lineAlways")), f.get()["browserSpot"].clone());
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
            if spot(&self.features).1 != was.1 {
                self.forget_browser_place();
            }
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
        self.next_goal(now);
        self.tell_matches(now, ms);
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

    // ---- the System tab ----

    fn in_the_back(&self, work: impl FnOnce() -> Event + Send + 'static) {
        let (tx, window) = (self.tx.clone(), self.hwnd.0 as isize);
        std::thread::spawn(move || {
            let _ = tx.send(work());
            let _ = unsafe { PostMessageW(Some(HWND(window as *mut _)), WAKE, WPARAM(0), LPARAM(0)) };
        });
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
                let l = self.matches.news(n, now_ms());
                self.show_goals(Instant::now(), l);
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
        m = self.between.song(now, &self.song, self.song_at, m);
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
        // the notch is back at once: the figures don't stay over it until the next second
        if !self.full && !self.trial.hidden {
            self.game = (0, None);
        }
        let rec = v["rec"] == true;
        self.dirty |= rec != self.recording;
        self.recording = rec;
        self.take_song();
        self.keep_on_top();
        Ok(())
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

    // ---- the mini player ----

    /// Red words in the artist's place for a moment.
    fn oops(&mut self, now: Instant, what: &'static str) {
        (self.facts.oops, self.oops_until, self.dirty) = (Some(what), Some(now + Duration::from_millis(3500)), true);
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
                    let zoom = if classic { rest((c, o)) } else { grown(rest((c, o))) };
                    for by in [window_grows((c, o), false), window_grows((c, o), true)] {
                        assert!(OPEN.0 * zoom + 64.0 <= WIN_W * by && OPEN.1 * zoom + 32.0 <= WIN_H * by, "{c} {o}");
                    }

                    // and the bar over a browser, with a tool above it
                    let (z, by) = (o / c, window_grows((c, o), true));
                    assert!(OPEN.0 * z + 64.0 <= WIN_W * by && (crate::scene::bar::LIFT + crate::scene::bar::H) * z + 6.0 <= WIN_H * by, "{c} {o}");
                }
            }
        }
        assert_eq!(window_grows((100.0, 100.0), false), 1.0);
        // the highest tab makes no bigger window for those who changed nothing
        assert!(highest((100.0, 100.0)) <= WIN_H);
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
