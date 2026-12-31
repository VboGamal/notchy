// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! What Notchy looks like: the closed notch, the thin line, and the open island with its Media tab.
//! Every number is the page's own (style.css, style-2.css, theme "liquid"); ref/ref.mjs pictures the
//! page and `--shots` compares. Coordinates are CSS px inside the 640 x 360 window.
use windows::{core::Result, Win32::{Foundation::RECT, Graphics::Direct2D::ID2D1Bitmap}};
use windows_numerics::{Matrix3x2, Vector2};

mod icons;
mod tab_matches;
mod schedule;
mod next_match;
mod pitch;
mod tab_prayer;
mod tab_timer;
mod tab_sound;
mod pull;
mod tab_system;
mod tab_notes;
mod tab_alerts;
mod shut;
mod toasts;
mod cards;
mod skin;
use icons::*;
use tab_matches::*;
pub use schedule::*;
pub use next_match::*;
pub use tab_timer::*;
pub use tab_sound::*;
use shut::*;
pub use toasts::*;
use tab_system::*;
pub use pull::AFTER as PULL_AFTER;
use tab_alerts::*;
pub use tab_notes::*;
pub mod bar;
pub mod tall;
pub mod wings;

use crate::{ai, fx::{self, Fx}, closed, closed::{Face, Mood}, inbox, theme, blur, card, card::Card, paint::*, lists::{self, Kind}, matches::{self, Stage}, names, prayer, qr, sound, system, timer::{self, Phase}};

pub const WIN_W: f32 = 640.0;
pub const WIN_H: f32 = 360.0;
pub const OPEN: (f32, f32, f32) = (500.0, 260.0, 34.0); // width, height, corner radius
// as wide on the screen as a MacBook's notch on its own (Ahmad's choice; the page's are 150 and 170)
pub const IDLE: (f32, f32, f32) = (188.0, 30.0, 12.0);
pub const COMPACT: (f32, f32, f32) = (208.0, 30.0, 12.0);
/// How much wider the closed notch is with the muted microphone's mark, and with the dots of the
/// microphone and camera in use.
/// Closed on the screen's side: idle, with a song or the timer, with an alert.
pub const SIDE_IDLE: (f32, f32, f32) = (44.0, 244.0, 22.0);
pub const SIDE_COMPACT: (f32, f32, f32) = (44.0, 136.0, 22.0);
pub const SIDE_TOAST: (f32, f32, f32) = (44.0, 168.0, 22.0);
pub fn wider(idle: bool, marks: u8, dots: bool) -> f32 {
    22.0 * if idle { marks + dots as u8 } else { marks.max(dots as u8) } as f32
}
pub const TOAST: (f32, f32, f32) = (340.0, 34.0, 17.0);
pub const CARD_R: f32 = 30.0;
pub const PEEK: (f32, f32, f32) = (400.0, 78.0, 28.0);
pub const LINE: (f32, f32, f32) = (120.0, 4.0, 2.0);
/// How much of a thin line (or a handle on a side) an island this big is: 1 is all of it.
pub fn thin(w: f32, h: f32) -> f32 {
    1.0 - ((w.min(h) - 6.0) / 22.0).clamp(0.0, 1.0)
}

const MINT: Rgba = Rgba(126.0, 240.0, 200.0, 1.0);
const WHITE: Rgba = Rgba(255.0, 255.0, 255.0, 1.0);
const SOFT: Rgba = Rgba(255.0, 255.0, 255.0, 0.72); // --text-2 of the theme
const DIM: Rgba = Rgba(235.0, 235.0, 245.0, 0.45); // --text-3
const FILL_1: Rgba = Rgba(255.0, 255.0, 255.0, 0.10);
const INK: Rgba = Rgba(29.0, 29.0, 31.0, 1.0); // the active tab
const PLAY_INK: Rgba = Rgba(16.0, 32.0, 27.0, 1.0);
pub const TINT_CLOSED: Rgba = Rgba(0.0, 0.0, 0.0, 1.0);
pub const TINT_OPEN: Rgba = Rgba(16.0, 18.0, 30.0, 0.52);
pub const TINT_CARD: Rgba = Rgba(10.0, 10.0, 16.0, 0.64);
const ORANGE: Rgba = Rgba(255.0, 159.0, 10.0, 1.0);
const RED: Rgba = Rgba(255.0, 107.0, 107.0, 1.0); // focus
const ALARM: Rgba = Rgba(255.0, 69.0, 58.0, 1.0); // --red
const YELLOW: Rgba = Rgba(255.0, 214.0, 10.0, 1.0);
// a number: good, not so good, bad
const GOOD: Rgba = Rgba(74.0, 222.0, 128.0, 1.0);
const FAIR: Rgba = Rgba(250.0, 204.0, 21.0, 1.0);
const BAD: Rgba = Rgba(248.0, 113.0, 113.0, 1.0);
const GREEN: Rgba = Rgba(48.0, 209.0, 88.0, 1.0);
const SKY: Rgba = Rgba(138.0, 180.0, 255.0, 1.0);
const AMBER: Rgba = Rgba(251.0, 191.0, 36.0, 1.0);
const GOLD: Rgba = Rgba(255.0, 212.0, 121.0, 1.0);
const fn white(a: f32) -> Rgba {
    Rgba(255.0, 255.0, 255.0, a)
}
const fn black(a: f32) -> Rgba {
    Rgba(0.0, 0.0, 0.0, a)
}

pub const TABS: usize = 9;
pub const TAB_NAMES: [&str; TABS] = ["Media", "Prayer", "Timer", "Sound", "System", "Notes", "Clipboard", "Matches", "Alerts"];
/// The Matches tab: second in the row, once the matches are known.
pub const MATCHES: usize = 7;
/// Other apps' notifications: last in the row, unless Settings has it off.
pub const ALERTS: usize = 8;
const ROW: [usize; TABS] = [0, MATCHES, 1, 2, 3, 4, 5, 6, ALERTS];
/// A tab's name: one that is closing is smaller at once.
pub fn tab_font(open: bool) -> Font {
    font(if open { 14.0 } else { 12.0 }, 600)
}

/// The cover, ready to draw: at its size in the tab, in the notch, and its blurred glow.
#[derive(Default, Clone)]
pub struct Art {
    pub big: Pixels,
    pub small: Pixels,
    glow: Pixels,
    /// the banner's
    mid: Pixels,
}

const GLOW_M: usize = 54; // room for blur(18px) around the 132 px cover, CSS px

impl Art {
    pub fn from_bytes(kit: &Kit, bytes: &[u8], k: f32) -> Result<Art> {
        let side = |v: f32| (v * k).round() as u32;
        Ok(Self::finish(kit.decode_square(bytes, side(132.0))?, kit.decode_square(bytes, side(20.0))?, kit.decode_square(bytes, side(54.0))?, &kit.decode_square(bytes, 132)?))
    }

    /// renderer.js placeholderArt: a gradient with a note, its hue from the song's name.
    pub fn placeholder(kit: &Kit, seed: &str, k: f32) -> Result<Art> {
        let hue = seed.chars().fold(210u32, |h, c| (h * 31 + c.encode_utf16(&mut [0; 2])[0] as u32) % 360);
        let draw = |side: f32| -> Result<Pixels> {
            let s = Surface::new(kit, side as i32, side as i32, side / 160.0)?;
            s.begin();
            s.linear(Rect::new(0.0, 0.0, 160.0, 160.0), 0.0, Rect::new(0.0, 0.0, 160.0, 160.0), 135.0, &[(0.0, hsl(hue, 0.70, 0.58)), (1.0, hsl((hue + 45) % 360, 0.65, 0.28))])?;
            s.icon(kit, COVER_NOTE, Rect::new(32.0, 32.0, 96.0, 96.0), None, white(0.88))?;
            s.end()?;
            Ok(Pixels { w: side as usize, h: side as usize, px: s.pixels().to_vec() })
        };
        Ok(Self::finish(draw((132.0 * k).round())?, draw((20.0 * k).round())?, draw((54.0 * k).round())?, &draw(132.0)?))
    }

    /// .m-art-glow: the cover, its corners rounded, blur(18px) saturate(1.6)
    fn finish(big: Pixels, small: Pixels, mid: Pixels, one: &Pixels) -> Art {
        let side = one.w + 2 * GLOW_M;
        let mut f = vec![0f32; side * side * 4];
        for y in 0..one.h {
            for x in 0..one.w {
                let (dx, dy) = ((18.0 - x as f32 - 0.5).max(x as f32 + 0.5 - (one.w as f32 - 18.0)).max(0.0), (18.0 - y as f32 - 0.5).max(y as f32 + 0.5 - (one.h as f32 - 18.0)).max(0.0));
                let a = (18.5 - dx.hypot(dy)).clamp(0.0, 1.0);
                for c in 0..4 {
                    f[((y + GLOW_M) * side + x + GLOW_M) * 4 + c] = one.px[(y * one.w + x) * 4 + c] as f32 * a;
                }
            }
        }
        blur::blur::<4>(&mut f, side, side, 18.0);
        f.chunks_exact_mut(4).for_each(|p| blur::saturate(p, 1.6));
        Art { big, small, mid, glow: Pixels { w: side, h: side, px: f.iter().map(|v| v.round() as u8).collect() } }
    }
}

fn hsl(h: u32, s: f32, l: f32) -> Rgba {
    let f = |n: f32| {
        let k = (n + h as f32 / 30.0) % 12.0;
        255.0 * (l - s * l.min(1.0 - l) * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0))
    };
    Rgba(f(0.0), f(8.0), f(4.0), 1.0)
}

/// The song and the small facts the open island shows.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Facts {
    /// it is at the bottom, over a browser, and opens as a bar
    pub bar: Option<bar::View>,
    /// it is on a side of the screen, and opens as an upright panel
    pub tall: Option<tall::View>,
    /// the player's name
    pub app: String,
    pub time: String,
    pub temp: Option<String>,
    /// the pieces beside it have the tabs and the time: its top row says only where it is
    pub wide: bool,
    /// how a song shows on the closed notch
    pub played: Played,
    pub side: Side,
    pub has: bool,
    pub title: String,
    pub artist: String,
    /// said in the artist's place for a moment, in red
    pub oops: Option<&'static str>,
    /// the user keeps the island open: its pin is lit
    pub kept: bool,
    pub playing: bool,
    pub pos: f32,
    pub dur: f32,
    pub browser: bool,
    pub lyric: Option<String>,
    pub vol: f32,
    pub muted: bool,
    /// the microphone is muted
    pub mic_off: bool,
    /// other apps' notifications are muted
    pub hush: bool,
    /// the look of the closed notch, and what some of them show
    pub face: Face,
    /// where the mouse is, to the eyes: -1, 0, 1
    pub gaze: i8,
    /// nobody has touched the computer for a while
    pub asleep: bool,
    /// the ring: how much of it, its colour, and its words (none: the time)
    pub ring: Option<(f32, Rgba, String)>,
    /// today's match of the team, and its colours
    pub today: Option<(String, [Rgba; 2])>,
    /// how loud the sound is now, for the sound line
    pub beat: f32,
    pub sound: sound::View,
    pub sys: system::View,
    pub lists: lists::View,
    /// None: not known yet, and no tab for them
    pub matches: Option<matches::View>,
    /// None: turned off, and no tab for them
    pub inbox: Option<inbox::View>,
    /// the dot of the notifications not seen yet: 0 is none, 1 is there
    pub dot: f32,
    /// the open tab, 0 Media .. 6 Clipboard, 7 Matches, 8 Alerts
    pub tab: usize,
    /// None: the times are not known yet
    pub prayer: Option<prayer::View>,
    pub alerts: bool,
    pub timer: timer::View,
    pub toast: Toast,
    /// the screen is recorded: for how many seconds
    pub rec: Option<u32>,
    /// what Claude is doing, on the closed notch when nothing else has it
    pub ai: Option<ai::View>,
    /// the card's text was just copied
    pub copied: bool,
    /// it is being read: its time stands
    pub paused: bool,
}
impl Facts {
    /// How many marks the closed notch has at its start: the microphone's and the notifications'.
    pub fn marks(&self) -> u8 {
        self.mic_off as u8 + self.hush as u8
    }
    /// The closed island is a recording's, or Barcelona's match's (a running timer comes before that).
    pub fn taken(&self) -> bool {
        self.rec.is_some() || !self.timer.notch && (self.ai.is_some() || self.matches.as_ref().is_some_and(|m| m.live()))
    }
    /// The closed notch is Claude's.
    pub fn ai_shown(&self) -> Option<ai::View> {
        self.ai.filter(|_| self.rec.is_none() && !self.timer.notch && !self.matches.as_ref().is_some_and(|m| m.live()))
    }
}

/// What an alert in the notch is about.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub enum Note {
    /// a prayer soon
    #[default]
    Soon,
    /// a prayer's time (gold)
    Prayer,
    /// the timer's end
    Done,
    Volume,
    MicOff,
    MicOn,
    Bright,
    /// an app started to use the microphone, the camera
    MicUsed,
    CamUsed,
    /// the graphics card is hot
    Hot,
    Charging,
    Battery,
    Low,
    /// the keyboard's language
    Keys,
    Caps,
    CapsOff,
    NetOn,
    NetOff,
    /// a meeting soon, and one that starts
    Meet,
    MeetNow,
    /// a followed match soon, and who plays in it is known
    Kickoff,
    Lineup,
    /// a copied address, colour, sum, long text, picture
    Link,
    Color,
    Math,
    Words,
    Shot,
    /// a recording was saved
    Video,
    /// the code for the phone, and what came from it
    Phone,
    /// a newer version of Notchy
    Update,
    /// another app's notification, or how many waited while the user focused
    App,
}
/// Where the dots of the microphone and camera in use are.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub enum Dots {
    #[default]
    None,
    Closed,
    Toast,
    Open,
}
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Toast {
    pub note: Note,
    /// it stays under the cursor
    pub stays: bool,
    pub label: String,
    pub value: String,
    /// the volume's or the brightness's bar on its way, or the battery's
    pub level: f32,
    /// the copied colour, or the app's
    pub color: Option<Rgba>,
    /// a notification: who it is from, what it says, and as much of that as two lines hold
    pub title: String,
    pub body: String,
    pub short: String,
    /// its size, without an icon, and shown whole
    pub size: (f32, f32),
    pub plain: bool,
    pub full: bool,
    /// the address for the phone's camera
    pub code: Option<qr::Code>,
    /// the two teams of a line-up
    pub ids: [String; 2],
    /// what came from the phone
    pub kind: Kind,
}
/// How far an alert's icon is turned as it rings, `t` seconds after it came.
fn bell(t: Option<f32>) -> f32 {
    t.map(|t| t - 0.35).filter(|t| *t > 0.0).map_or(0.0, |t| (t * 26.0).sin() * 0.3 * (-3.0 * t).exp())
}
/// The code for the phone, and what came from it.
const CODE_CARD: (f32, f32, f32) = (400.0, 146.0, 30.0);
const CAME: (f32, f32, f32) = (400.0, 66.0, 26.0);
/// A notification: its size, where its words start and how far its button is from the end.
const NOTE_SIZE: (f32, f32) = (410.0, 92.0);
const NOTE_X: f32 = 90.0;
const NOTE_END: f32 = 18.0;
const NOTE_NAME: Font = Font { size: 17.0, weight: 700, spacing: -0.1, tabular: false, mono: false };
const NOTE_TEXT: Font = Font { size: 14.5, weight: 500, spacing: 0.0, tabular: false, mono: false };
const NOTE_LINE: f32 = 19.5;
/// How long the parts of a notification are on their way.
pub const COMES: f32 = 0.65;
const PILL: Font = Font { size: 13.0, weight: 700, spacing: 0.0, tabular: true, mono: false };
impl Toast {
    /// Width, height, corner radius.
    pub fn room(&self) -> (f32, f32, f32) {
        match self.note {
            Note::App => (self.size.0, self.size.1, 28.0),
            Note::Phone if self.code.is_some() => CODE_CARD,
            Note::Phone | Note::Update | Note::Lineup => CAME,
            _ => TOAST,
        }
    }
    /// Rings go out from the notch with it.
    pub fn matters(&self) -> bool {
        matches!(self.note, Note::App | Note::Low | Note::Hot | Note::MeetNow)
    }
    /// The internet is gone: a red light with it.
    pub fn lost(&self) -> bool {
        self.note == Note::NetOff && self.value.is_empty()
    }
    /// A notification and a line-up are made of the open island's glass; the other alerts are black.
    pub fn clear(&self) -> bool {
        matches!(self.note, Note::App | Note::Lineup)
    }
    fn arabic(&self) -> bool {
        rtl(if self.body.is_empty() { &self.title } else { &self.body })
    }
    /// All of a notification's width but its words'.
    pub fn around(&self, kit: &Kit) -> f32 {
        NOTE_X + 14.0 + self.pill(kit) + NOTE_END
    }
    fn pill(&self, kit: &Kit) -> f32 {
        kit.measure(&self.value, PILL) + 32.0
    }
    /// The size that fits its words, and the height that holds all of them.
    pub fn fit(&mut self, kit: &Kit) -> f32 {
        let around = self.around(kit);
        let lines = |w: f32| kit.lines(&self.body, NOTE_TEXT, w - around);
        let w = if lines(NOTE_SIZE.0) > 2 { NOTE_SIZE.0 + 90.0 } else { NOTE_SIZE.0 };
        self.size = (w, NOTE_SIZE.1);
        self.short = kit.cut(&self.body, NOTE_TEXT, w - around, 2);
        NOTE_SIZE.1 + (lines(w) as f32 - 2.0).clamp(0.0, 7.0) * NOTE_LINE
    }
}
/// A copied colour, as CSS writes them (what smartclip.rs lets through).
pub fn css_color(t: &str) -> Option<Rgba> {
    if let Some(h) = t.strip_prefix('#') {
        let d: Vec<f32> = h.chars().filter_map(|c| c.to_digit(16)).map(|v| v as f32).collect();
        let v: Vec<f32> = if d.len() < 6 { d.iter().map(|v| v * 17.0).collect() } else { d.chunks_exact(2).map(|p| p[0] * 16.0 + p[1]).collect() };
        return (v.len() >= 3).then(|| Rgba(v[0], v[1], v[2], v.get(3).map_or(1.0, |a| a / 255.0)));
    }
    let v: Vec<(f32, bool)> = t.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '%')).filter(|p| !p.is_empty()).filter_map(|p| Some((p.trim_end_matches('%').parse().ok()?, p.ends_with('%')))).collect();
    let part = |(v, percent): (f32, bool), of: f32| if percent { v / 100.0 * of } else { v };
    let [a, b, c] = *v.get(..3)? else { return None };
    let o = v.get(3).map_or(1.0, |o| part(*o, 1.0)).clamp(0.0, 1.0);
    let to = if t.to_ascii_lowercase().starts_with("hsl") { hsl(a.0 as u32 % 360, (b.0 / 100.0).min(1.0), (c.0 / 100.0).min(1.0)) } else { let f = |v| part(v, 255.0).min(255.0); Rgba(f(a), f(b), f(c), 1.0) };
    Some(to.alpha(o))
}

/// A tab button on its way: the gap, the name's room and its opacity, and its colour.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct TabLook {
    pub gap: f32,
    pub room: f32,
    pub name: f32,
    pub ink: f32,
}
pub fn tab_looks(open: usize) -> [TabLook; TABS] {
    std::array::from_fn(|i| if i == open { TabLook { gap: 7.0, room: 90.0, name: 1.0, ink: 1.0 } } else { TabLook::default() })
}

/// What the island is just now: its light and its sheen follow at once.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look {
    Closed,
    Open,
    /// a notification: the open island's glass, thicker
    Note,
    Alert,
    Card,
    /// the internet is gone
    Lost,
}

/// Under the mouse, 0..1 each (they fade as in the page).
#[derive(Clone, Copy, Debug)]
pub struct Touch {
    pub hover: [f32; TARGETS],
    pub press: [f32; TARGETS],
}
impl Default for Touch {
    fn default() -> Self {
        Self { hover: [0.0; TARGETS], press: [0.0; TARGETS] }
    }
}
pub const TARGETS: usize = 107;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Tab(usize), // 0 Media .. 6 Clipboard, 7 Matches
    Settings,
    /// the pin beside it: the island stays open
    Keep,
    Hush,
    PopOut,
    Prev,
    Toggle,
    Next,
    Seek,
    Bell,
    Copy,
    Close,
    Preset(usize),
    Focus,
    Reset,
    Minus,
    Plus,
    Start,
    Add,
    /// one of the user's own days
    Drop(usize),
    Volume,
    /// the button that opens a list: 0 speakers, 1 microphones
    Pick(usize),
    /// an app's volume
    App(usize),
    /// a device in the open list
    Device(usize),
    Bright,
    Boost,
    /// the line a note is written in
    Write,
    /// a note or a clip, its button on the right, and the one that shows it whole
    Row(usize),
    RowEnd(usize),
    RowWhole(usize),
    Clear,
    /// "Send and receive", with the phone
    Phone,
    /// 0 the upright panel's big match, 1 its bell; in an opened one 3 back, 4 its lineups
    Game(usize),
    Back,
    FullPin,
    FullCopy,
    /// what came while the user focused, and its cross
    Missed,
    MissedClear,
    /// the new day's form: its name, a part of its date (1 to 3), the calendar and Add
    FormName,
    FormDate(usize),
    FormMonth,
    FormAdd,
    /// the Matches tab's buttons, as matches.rs numbers them
    Table(usize),
    /// whose matches the list shows, as matches::View counts them
    Chip(usize),
}
impl Target {
    pub fn index(self) -> usize {
        match self {
            Target::Tab(MATCHES) => 75,
            Target::Tab(ALERTS) => 93,
            Target::Tab(i) => i,
            Target::Settings => 7,
            Target::PopOut => 8,
            Target::Prev => 9,
            Target::Toggle => 10,
            Target::Next => 11,
            Target::Seek => 12,
            Target::Bell => 13,
            Target::Copy => 14,
            Target::Close => 15,
            Target::Preset(i) => 16 + i,
            Target::Focus => 20,
            Target::Reset => 21,
            Target::Minus => 22,
            Target::Plus => 23,
            Target::Start => 24,
            Target::Add => 25,
            // no more than four are in sight at once
            Target::Drop(i) => 26 + i % 6,
            Target::Volume => 32,
            Target::Pick(i) => 33 + i,
            Target::App(i) => 35 + i % 8,
            Target::Device(i) => 43 + i % 8,
            Target::Bright => 51,
            Target::Write => 52,
            Target::Row(i) => 53 + i % 4,
            Target::RowEnd(i) => 57 + i % 4,
            Target::RowWhole(i) => 61 + i % 4,
            Target::Clear => 65,
            Target::Back => 66,
            Target::FullPin => 67,
            Target::FullCopy => 68,
            Target::Missed => 69,
            Target::MissedClear => 70,
            Target::FormName => 71,
            Target::FormDate(_) => 72,
            Target::FormMonth => 73,
            Target::FormAdd => 74,
            Target::Table(i) => 76 + i.min(7),
            Target::Phone => 84,
            Target::Game(i) => 87 + i.min(4),
            Target::Boost => 85,
            Target::Keep => 92,
            Target::Hush => 94,
            Target::Chip(i) => 95 + i.min(11),
        }
    }
}

/// A layer on its way in or out: opacity, blur (CSS px), scale.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Layer {
    pub opacity: f32,
    pub blur: f32,
    pub scale: f32,
}
impl Layer {
    pub const IN: Layer = Layer { opacity: 1.0, blur: 0.0, scale: 1.0 };
    pub const OUT: Layer = Layer { opacity: 0.0, blur: 6.0, scale: 0.92 };
}

/// What the island touches: its corners there are square.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub enum Pose {
    #[default]
    Top,
    /// lower on the screen: nothing
    Low,
    Left,
    Right,
}
impl Pose {
    pub fn side(self) -> bool {
        matches!(self, Pose::Left | Pose::Right)
    }
    /// The island's box, going on past the edge it touches.
    fn body(self, r: Rect) -> Rect {
        match self {
            Pose::Top => Rect { y: -60.0, h: r.y + r.h + 60.0, ..r },
            Pose::Low => r,
            Pose::Left => Rect { x: r.x - 60.0, w: r.w + 60.0, ..r },
            Pose::Right => Rect { w: r.w + 60.0, ..r },
        }
    }
}

/// What the island says closed on the screen's side, beside the time.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Side {
    /// "24 Thu"
    pub day: String,
    pub sky: Option<&'static [&'static str]>,
    /// the processor and the memory, 0..1
    pub load: Option<(f32, f32)>,
    /// the next prayer, and how long until it
    pub next: Option<(String, String)>,
}

/// One picture of the island, every moving value already worked out.
#[derive(Clone, Debug)]
pub struct Frame {
    pub pose: Pose,
    pub cx: f32,
    pub w: f32,
    pub h: f32,
    pub r: f32,
    pub is_line: bool,
    /// closed (0) to open (1) shadows; may pass 1 on the way
    pub shadow: f32,
    pub tint: f32,
    pub look: Look,
    /// 0: the open island's tint and shadows, 1: the card's
    pub carded: f32,
    pub glow: f32,
    pub info: Layer,
    pub compact: Layer,
    pub toast: Layer,
    pub card: Layer,
    pub open: Layer,
    /// the next song's banner
    pub peek: Layer,
    pub tabs: [TabLook; TABS],
    /// the light box behind the open tab: from the row's left, and how wide
    pub thumb: (f32, f32),
    /// the open tab arriving: 0..1 (it springs)
    pub view: f32,
    /// how much of the card's time is left; None: left out (time_bar() puts it on top)
    pub left: Option<f32>,
    /// the cover: playing 1, paused 0
    pub art: f32,
    pub art_glow: f32,
    /// the wave's clock, seconds; None: left out (draw_wave() puts it on top)
    pub wave: Option<f32>,
    /// the gear's turn, 0..1 (it springs, so not the same as its hover)
    pub gear: f32,
    /// a screen recorder runs: the solid look
    pub solid: bool,
    /// the marks of the muted microphone and of the muted notifications are on the notch
    pub mark: bool,
    pub dots: Dots,
    /// the dots growing in, 0..1 (they spring)
    pub dot: f32,
    /// seconds since a goal, or since an alert that matters
    pub party: Option<f32>,
    /// how big the closed island's words (and the alerts'), and the open one's, are in this picture: only
    /// what is on its way isn't 1
    pub outer: f32,
    pub inner: f32,
    /// the open island's words stay in their places while it opens round them: no line of them wraps anew
    pub whole: bool,
}
/// How long they last: a goal's band and its score, an alert's rings.
pub const CHEER: f32 = 2.6;
pub const RINGS: f32 = 1.5;

impl Frame {
    pub fn rect(&self) -> Rect {
        Rect::new(self.cx - self.w / 2.0, 0.0, self.w, self.h)
    }
    /// The open island's own part of it: what is in it stays where it is while it grows under the mouse.
    pub fn room(&self) -> Rect {
        let (w, h) = (self.w.min(OPEN.0), self.h.min(OPEN.1));
        Rect::new(self.cx - w / 2.0, 0.0, w, h)
    }
}

/// What lies over a moving theme's effect: where, the picture over black, and how much shows through.
pub struct Over {
    pub at: RECT,
    over: Vec<u8>,
    through: Vec<u8>,
}
impl Over {
    /// From the pixels of `at` over white and over black.
    pub fn new(at: RECT, white: &[u8], over: Vec<u8>) -> Over {
        Over { at, through: Self::through(white, &over).collect(), over }
    }
    fn through<'a>(white: &'a [u8], over: &'a [u8]) -> impl Iterator<Item = u8> + 'a {
        white.chunks_exact(4).zip(over.chunks_exact(4)).map(|(w, b)| w[1].saturating_sub(b[1]))
    }
    /// Only the box `r` of it anew (inside `at`).
    pub fn patch(&mut self, r: RECT, white: &[u8], over: &[u8]) {
        let (all, w) = ((self.at.right - self.at.left) as usize, (r.right - r.left) as usize);
        for (y, (white, over)) in white.chunks_exact(w * 4).zip(over.chunks_exact(w * 4)).enumerate() {
            let at = ((r.top - self.at.top) as usize + y) * all + (r.left - self.at.left) as usize;
            self.over[at * 4..][..w * 4].copy_from_slice(over);
            self.through[at..at + w].iter_mut().zip(Self::through(white, over)).for_each(|(to, v)| *to = v);
        }
    }
    /// The pixels of a box of the picture.
    pub fn cut(s: &Surface, r: RECT) -> Vec<u8> {
        let mut all = Vec::with_capacity(((r.right - r.left) * (r.bottom - r.top) * 4) as usize);
        Self::rows(s, r).for_each(|r| all.extend_from_slice(&s.pixels()[r]));
        all
    }
    fn rows(s: &Surface, r: RECT) -> impl Iterator<Item = std::ops::Range<usize>> {
        let w = s.w;
        (r.top..r.bottom).map(move |y| ((y * w + r.left) * 4) as usize..((y * w + r.right) * 4) as usize)
    }
    /// The effect with it on top, into the window's picture: all of it at every step, so four pixels at once.
    pub fn lay(&self, s: &Surface, fx: &Fx) {
        use std::arch::x86_64::*;
        let w = (self.at.right - self.at.left) as usize;
        let px = s.pixels_mut();
        for (((row, over), through), fx) in Self::rows(s, self.at).zip(self.over.chunks_exact(w * 4)).zip(self.through.chunks_exact(w)).zip(fx.px.chunks_exact(fx.w * 4)) {
            let row = &mut px[row];
            let mut mixed = |x: usize| {
                let (to, o, t, f) = (&mut row[x * 4..][..16], &over[x * 4..][..16], &through[x..][..4], &fx[x * 4..][..16]);
                let t = i32::from_ne_bytes([t[0], t[1], t[2], t[3]]);
                // SAFETY: SSE2 is part of every x86-64, and each slice is just sixteen bytes long.
                unsafe {
                    let o = _mm_loadu_si128(o.as_ptr() as *const _);
                    let v = if t == 0 { o } else {
                        // the effect's light through it, with the fourth byte left out: the picture has its own
                        let f = _mm_and_si128(_mm_loadu_si128(f.as_ptr() as *const _), _mm_set1_epi32(0x00ff_ffff));
                        let t = _mm_cvtsi32_si128(t);
                        let t = _mm_unpacklo_epi8(t, t);
                        let t = _mm_unpacklo_epi16(t, t);
                        let no = _mm_setzero_si128();
                        let part = |f: __m128i, t: __m128i| {
                            let v = _mm_add_epi16(_mm_mullo_epi16(f, t), _mm_set1_epi16(128));
                            _mm_srli_epi16::<8>(_mm_add_epi16(v, _mm_srli_epi16::<8>(v)))
                        };
                        let lit = _mm_packus_epi16(part(_mm_unpacklo_epi8(f, no), _mm_unpacklo_epi8(t, no)), part(_mm_unpackhi_epi8(f, no), _mm_unpackhi_epi8(t, no)));
                        _mm_adds_epu8(o, lit)
                    };
                    _mm_storeu_si128(to.as_mut_ptr() as *mut _, v);
                }
            };
            (0..w / 4).for_each(|i| mixed(i * 4));
            if w % 4 > 0 {
                mixed(w - 4);
            }
        }
    }
}

/// A song on the closed notch (Settings).
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub enum Played {
    /// light over all of it
    #[default]
    Full,
    /// a small wave at its end
    Small,
    /// only its cover, and the time
    Cover,
}
impl Played {
    pub fn parse(s: &str) -> Played {
        match s {
            "small" => Played::Small,
            "none" => Played::Cover,
            _ => Played::Full,
        }
    }
}

/// One picture of the open island, for a move that Windows does (app/glide.rs).
#[derive(Clone, Copy, PartialEq)]
pub enum Part {
    Glass,
    Words,
    Shadow,
}
pub struct Scene {
    /// only this is drawn of it
    pub part: Option<Part>,
    /// a moving theme's effect while the island is open, and the picture of it
    pub fx: Option<Fx>,
    pub fx_bmp: Option<ID2D1Bitmap>,
    /// this colour in the effect's place: what lies over it is taken apart from two such pictures
    pub plate: Option<Rgba>,
    /// it opens as the bar over a browser: see-through or not
    veil: Option<bool>,
    /// the bar's tool while its card comes or goes: drawn once, then only moved
    tool_pic: Option<bar::Picture>,
    glass: Option<Pixels>,
    glass_bmp: Option<ID2D1Bitmap>,
    art: Art,
    card: Option<Card>,
    /// the cover's bitmaps on the main surface and on the one aside
    art_bmp: [Option<[ID2D1Bitmap; 4]>; 2],
    /// the alert's picture: what was copied, or the app's icon
    pic: Option<Pixels>,
    /// a long notification's words, drawn once
    /// the clubs' pictures, in the notch and larger
    crests: std::collections::HashMap<String, [Pixels; 3]>,
    /// the icons of the apps in the Alerts tab, each once
    apps: std::collections::HashMap<String, Pixels>,
    /// where a layer on its way in or out is drawn first
    aside: Option<Surface>,
}

/// A club's picture in the notch and in a row, on a small card, in the pieces and on the next match, CSS px.
const CREST: f32 = 19.0;
const CREST_MID: f32 = 28.0;
const CREST_BIG: f32 = 48.0;
const CREST_HERO: f32 = 66.0;
/// The sizes it is kept in.
const CRESTS: [f32; 3] = [CREST, CREST_MID, CREST_HERO];

/// Where the open island's parts are, for drawing and for the mouse.
pub struct Places {
    pub tabs: [Rect; TABS],
    seg: Rect,
    gear: Rect,
    keep: Rect,
    hush: Rect,
    clock: f32,
    /// how much of the time's words there is room for
    time_len: usize,
    /// None: no room for it
    temp: Option<f32>,
    art: Rect,
    title: (f32, f32),
    text_w: f32,
    eq: (f32, f32),
    pip: Option<Rect>,
    lyric_y: f32,
    progress: f32,
    pub bar: Rect,
    ctl: [Rect; 3],
    /// Ramadan's words in the Prayer tab, line by line
    ramadan: Vec<String>,
    /// the Timer tab's buttons, once it is open
    presets: Vec<(Target, Rect)>,
    /// what a button with no place of its own changes
    rest: Rect,
    /// the open island's height
    high: f32,
}

const TIME: Font = Font { size: 14.0, weight: 600, spacing: 0.0, tabular: true, mono: false };
const TITLE: Font = Font { size: 16.0, weight: 600, spacing: -0.16, tabular: false, mono: false };
const LYRIC: Font = font(13.0, 400);
const RAMADAN: Font = font(11.5, 600);
// the wave: a bar's width, the gap, the height
const BIG: (f32, f32, f32) = (3.0, 3.0, 18.0);
const SMALL: (f32, f32, f32) = (2.5, 2.0, 13.0);
const DIGITS: Font = Font { size: 12.0, weight: 500, spacing: 0.0, tabular: true, mono: false };

/// A text broken into lines no wider than width.
fn wrap(kit: &Kit, t: &str, f: Font, width: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for w in t.split(' ') {
        match lines.last_mut() {
            Some(l) if kit.measure(&format!("{l} {w}"), f) <= width => *l += &format!(" {w}"),
            _ => lines.push(w.into()),
        }
    }
    lines
}

impl Places {
    /// How far a line of the song's words pushes the buttons down, and the title up.
    pub fn lower(kit: &Kit, f: &Facts) -> f32 {
        if f.lyric.is_some() { (8.0 + kit.line(LYRIC)) / 2.0 } else { 0.0 }
    }

    pub fn new(kit: &Kit, r: Rect, f: &Facts, looks: &[TabLook; TABS]) -> Places {
        let (left, right) = (r.x + 16.0, r.x + r.w - 16.0);
        // the tabs: icons, the open one with its name
        let mut x = left + 3.0;
        let mut tabs = [Rect::new(0.0, 0.0, 0.0, 0.0); TABS];
        // the more there are, the closer they stand
        let (more, pad) = (f.matches.is_some(), 2.0 * tab_pad(f));
        for i in ROW.into_iter().filter(|i| !f.wide && (more || *i != MATCHES) && (f.inbox.is_some() || *i != ALERTS)) {
            let l = looks[i];
            let name = if l.room > 0.0 { l.room.min(kit.measure(TAB_NAMES[i], tab_font(i == f.tab))) } else { 0.0 };
            let w = if i == f.tab { 24.0 } else { pad } + 16.0 + l.gap + name;
            tabs[i] = Rect::new(x, 13.0, w, 30.0);
            x += w + 2.0;
        }
        let seg = Rect::new(left, 10.0, x - 2.0 + 3.0 - left, 36.0);
        let gear = Rect::new(right - 2.0 - 26.0, 15.0, 26.0, 26.0);
        let keep = Rect::new(gear.x - 27.0, 15.0, 26.0, 26.0);
        let hush = Rect::new(keep.x - 27.0, 15.0, 26.0, 26.0);
        // by the longest name and hour (Clipboard, 12:44 PM) there is no room for the last word
        let hour = f.time.split(' ').next().unwrap_or_default();
        let clock_at = |t: &str| hush.x - 5.0 - kit.measure(t, TIME);
        // where the row ends once the open tab has its whole name
        let end = left + 3.0 + (tabs_shown(f) - 1) as f32 * (pad + 18.0) + 47.0 + kit.measure(TAB_NAMES[f.tab], tab_font(true)) + 3.0;
        let time_len = if clock_at(&f.time) >= end + 8.0 { f.time.len() } else { hour.len() };
        let clock_x = clock_at(&f.time[..time_len]);
        let temp_x = clock_x - 12.0 - f.temp.as_deref().map_or(0.0, |t| kit.measure(t, font(13.0, 600)));
        // Media, centred in what the top row leaves
        let mid = 54.0 + (r.h - 54.0 - 16.0).max(0.0) / 2.0;
        let art = Rect::new(left, mid - 66.0, 132.0, 132.0);
        let bx = left + 132.0 + 16.0;
        let bw = right - bx;
        let lyric = 2.0 * Self::lower(kit, f);
        let top = mid - (116.875 + lyric) / 2.0;
        let head_mid = top + 38.875 / 2.0;
        let pip = (f.browser && !crate::startup::store()).then(|| Rect::new(right - 30.0, head_mid - 15.0, 30.0, 30.0));
        let eq_x = right - 27.0 - if pip.is_some() { 42.0 } else { 0.0 };
        let progress = top + 46.875 + lyric;
        let c = progress + 26.0;
        let cx = bx + bw / 2.0;
        let high = open_size(f).1;
        // (the big match's buttons are in the top row too)
        let from = if roomy(f) { 10.0 } else { 47.0 };
        Places {
            rest: Rect::new(left - 16.0, from, OPEN.0, high - from),
            high,
            presets: if f.tab == 2 { timer_parts(kit, r) } else { vec![] },
            tabs,
            seg,
            gear,
            keep,
            hush,
            clock: clock_x,
            time_len,
            temp: (temp_x >= end + 10.0).then_some(temp_x),
            art,
            title: (bx, top),
            text_w: eq_x - 12.0 - bx,
            eq: (eq_x, head_mid - 9.0),
            pip,
            lyric_y: top + 46.875,
            progress,
            ramadan: f.prayer.as_ref().filter(|_| f.tab == 1).and_then(|v| v.ramadan.as_deref()).map_or(vec![], |t| wrap(kit, t, RAMADAN, 162.0)),
            bar: Rect::new(bx + 44.0, progress, bw - 88.0, 18.0),
            ctl: [Rect::new(cx - 74.0, c + 4.0, 36.0, 36.0), Rect::new(cx - 22.0, c, 44.0, 44.0), Rect::new(cx + 38.0, c + 4.0, 36.0, 36.0)],
        }
    }

    /// Where the light box behind the open tab goes, from the row's left.
    pub fn thumb(&self, tab: usize) -> (f32, f32) {
        ((self.tabs[tab].x - self.seg.x).round(), self.tabs[tab].w.round())
    }

    /// How far Ramadan's lines push the rest up, and down.
    fn more(&self) -> f32 {
        if self.ramadan.is_empty() { 0.0 } else { self.ramadan.len() as f32 * 8.0 + 3.0 }
    }

    /// The prayer alerts' switch.
    fn bell(&self) -> Rect {
        Rect::new(self.art.x + 14.0, 191.4 + self.more(), 74.5, 24.0)
    }

    /// All that a button's light or press changes in the picture, by the button's index: its own place,
    /// or everything under the top row for the ones that have none here.
    pub fn area(&self, i: usize) -> Rect {
        let is = |t: Target| t.index() == i;
        let own = (0..TABS).find(|t| is(Target::Tab(*t))).map(|t| self.tabs[t].inset(-2.0));
        let own = own.or(is(Target::Settings).then(|| self.gear.inset(-2.0))).or(is(Target::Keep).then(|| self.keep.inset(-2.0))).or(is(Target::Hush).then(|| self.hush.inset(-2.0)));
        let own = own.or_else(|| [Target::Prev, Target::Toggle, Target::Next].into_iter().zip(self.ctl).find(|(t, _)| is(*t)).map(|(_, b)| b.inset(-26.0)));
        own.or_else(|| self.presets.iter().find(|(t, _)| is(*t)).map(|(_, b)| b.inset(-4.0))).unwrap_or(self.rest)
    }

    pub fn hit(&self, kit: &Kit, f: &Facts, x: f32, y: f32) -> Option<Target> {
        if let Some(i) = self.tabs.iter().position(|t| t.has(x, y)) {
            return Some(Target::Tab(i));
        }
        if self.gear.has(x, y) {
            return Some(Target::Settings);
        }
        if self.keep.has(x, y) {
            return Some(Target::Keep);
        }
        if self.hush.has(x, y) {
            return Some(Target::Hush);
        }
        if f.tab == MATCHES {
            let v = f.matches.as_ref()?;
            if let Some((t, ..)) = game_parts(kit, self.art.x, v).into_iter().find(|(_, b, _)| b.has(x, y)) {
                return Some(t);
            }
            if v.game.is_some() {
                return None;
            }
            if v.table.is_none() {
                let l = if roomy(f) { next_parts(kit, self.art.x, v) } else { list_parts(kit, self.art.x, v) };
                return l.into_iter().find(|(_, b)| b.has(x, y)).map(|(t, _)| t);
            }
            let hit = table_parts(kit, self.art.x, v, self.high).into_iter().find(|(_, b)| b.has(x, y)).map(|(t, _)| t);
            // one league has nothing to choose from
            return hit.filter(|t| *t != Target::Table(2) || v.table.as_ref().is_some_and(|t| t.many));
        }
        if f.tab == ALERTS {
            return inbox_hit(self.art.x, f.inbox.as_ref()?, x, y);
        }
        if f.tab == 1 {
            return (f.prayer.is_some() && self.bell().has(x, y)).then_some(Target::Bell);
        }
        if f.tab == 2 {
            let r = Rect::new(self.art.x - 16.0, 0.0, OPEN.0, OPEN.1);
            return timer_hit(kit, &self.presets, r, &f.timer, x, y);
        }
        if f.tab == 4 {
            let r = Rect::new(self.art.x - 16.0, 0.0, OPEN.0, OPEN.1);
            if boost_pill(r).has(x, y) {
                return Some(Target::Boost);
            }
            let (bx, by, w) = bright_line(r);
            return (f.sys.bright.is_some() && Rect::new(bx, by - 9.0, w, 18.0).has(x, y)).then_some(Target::Bright);
        }
        if f.tab >= 5 {
            return lists_hit(kit, self.art.x, f.tab == 6, &f.lists, x, y);
        }
        if f.tab == 3 {
            return sound_hit(Rect::new(self.art.x - 16.0, 0.0, OPEN.0, OPEN.1), &f.sound, x, y);
        }
        if !f.has {
            return None;
        }
        if self.pip.is_some_and(|p| p.has(x, y)) {
            return Some(Target::PopOut);
        }
        if f.dur > 0.0 && self.bar.has(x, y) {
            return Some(Target::Seek);
        }
        [Target::Prev, Target::Toggle, Target::Next].into_iter().zip(self.ctl).find(|(_, r)| r.has(x, y)).map(|(t, _)| t)
    }
}

/// How far a closed tab's icon is from its edges.
fn tab_pad(f: &Facts) -> f32 {
    match tabs_shown(f) {
        TABS => 5.0,
        8 => 7.0,
        _ => 9.0,
    }
}
fn tabs_shown(f: &Facts) -> usize {
    TABS - f.matches.is_none() as usize - f.inbox.is_none() as usize
}

/// Its faint words, a little lighter there too.
fn quiet() -> Rgba {
    if theme::moving() { Rgba(DIM.0, DIM.1, DIM.2, 0.68) } else { DIM }
}

/// A list's scrollbar: 6 px, cut to whole device pixels at 125%.
const BAR: f32 = 5.6;
/// The cover's colour, dark enough for white to be read on it. Grey pixels say little about it.
fn hue(art: &Pixels) -> Option<Rgba> {
    let (mut sum, mut all) = ([0.0f32; 3], 0.0);
    for p in art.px.chunks_exact(4).filter(|p| p[3] > 200) {
        let weight = 1.0 + ((p[..3].iter().max()? - p[..3].iter().min()?) as f32).powi(2);
        for i in 0..3 {
            sum[i] += p[i] as f32 * weight;
        }
        all += weight;
    }
    let [b, g, r] = sum.map(|v| v / f32::max(all, 1.0));
    let k = 78.0 / r.max(g).max(b).max(1.0);
    (all > 0.0).then_some(Rgba(r * k, g * k, b * k, 1.0))
}

/// The closed notch's room for its words, beside the mark and the dots.
/// What the song's light passes behind on the closed notch `r`, from its corner: the cover, or the cat.
fn behind(s: &Surface, r: Rect, f: &Facts) -> [f32; 4] {
    if f.face == Face::Cat { [10.0, r.h / 2.0 - 12.0, 24.0, 24.0] } else { [s.snap(10.0), r.h / 2.0 - 10.0, 20.0, 20.0] }
}
fn between(r: Rect, f: &Facts) -> Rect {
    let (left, right) = (if f.marks() > 0 { 2.0 + 22.0 * f.marks() as f32 } else { 0.0 }, if f.sys.used.iter().any(|u| !u.is_empty()) { 22.0 } else { 0.0 });
    Rect { x: r.x + left, w: r.w - left - right, ..r }
}
/// The same while a song plays: it leaves the new notifications' dot its room as that comes and goes.
fn song_room(r: Rect, f: &Facts) -> Rect {
    let r = between(r, f);
    Rect { w: r.w - closed::DOT_ROOM * f.dot, ..r }
}
/// The sound line's room, beside the cover.
fn line_room(r: Rect) -> Rect {
    Rect { x: r.x + 26.0, w: r.w - 26.0, ..r }
}
/// A list of the Notes or Clipboard tab: its box, how much longer it is, and where a row starts.
struct Rows {
    b: Rect,
    n: usize,
    /// a little more room under the pinned clips
    gap: usize,
    over: f32,
    down: f32,
}
impl Rows {
    fn new(x: f32, clips: bool, v: &lists::View) -> Rows {
        let n = if clips { v.clips.len() } else { v.notes.len() };
        let pins = if clips { v.clips.iter().filter(|c| c.pinned).count() } else { 0 };
        let gap = if pins < n { pins } else { 0 };
        let missed = clips && !v.missed.is_empty();
        let mut r = Rows { b: Rect::new(x, if missed { 128.0 } else if clips { 82.0 } else { 102.0 }, 468.0, if missed { 84.0 } else { 130.0 }), n, gap, over: 0.0, down: 0.0 };
        r.over = (r.top(n) - 8.0 - r.b.h).max(0.0);
        r.down = r.top(v.scroll[clips as usize]).min(r.over);
        r
    }
    fn top(&self, i: usize) -> f32 {
        i as f32 * 46.0 + if self.gap > 0 && i >= self.gap { 3.0 } else { 0.0 }
    }
    fn row(&self, i: usize) -> Rect {
        Rect::new(self.b.x, self.b.y + self.top(i) - self.down, self.b.w - if self.bar() { BAR } else { 0.0 }, 38.0)
    }
    /// The short list under what was missed scrolls without a bar, as in the page.
    fn bar(&self) -> bool {
        self.over > 0.0 && self.b.h > 100.0
    }
}
/// A line to write in: where its words start in the island, their room, and what an empty one says.
pub struct Line {
    x: f32,
    room: f32,
    font: Font,
    hint: &'static str,
    faint: Rgba,
}

/// A frosted card inside the island.
fn panel(kit: &Kit, s: &Surface, b: Rect, r: f32) -> Result<()> {
    s.shadow(kit, b, r, false, Shadow { y: 6.0, blur: 18.0, spread: 0.0, color: Rgba(6.0, 8.0, 24.0, 0.22) })?;
    s.linear(b, r, b, 180.0, &[(0.0, white(0.13)), (1.0, white(0.06))])?;
    s.push_clip(kit, b, r)?;
    s.ring(kit, b.inset(-4.0), r + 4.0, Rect { y: b.y + 1.0, ..b }, r, white(0.26))?;
    s.pop();
    s.ring(kit, b, r, b.inset(1.0), r - 1.0, white(0.12))
}

/// A list's scrollbar, if it is longer than its box.
fn scrollbar(s: &Surface, b: Rect, over: f32, down: f32) -> Result<()> {
    if over <= 0.0 {
        return Ok(());
    }
    let h = b.h * b.h / (b.h + over);
    s.fill(s.snap_rect(Rect::new(b.x + b.w - BAR, b.y + (b.h - h) * down / over, BAR, h)), 3.0, white(0.18))
}
/// 12345 -> "12,345"
pub fn thousands(n: usize) -> String {
    let d = n.to_string();
    d.char_indices().flat_map(|(i, c)| (i > 0 && (d.len() - i) % 3 == 0).then_some(',').into_iter().chain([c])).collect()
}

/// A slider's line, from `x` along `w` with its middle at `y`; it grows a knob under the mouse.
fn slider(kit: &Kit, s: &Surface, (x, y, w): (f32, f32, f32), v: f32, h: f32) -> Result<()> {
    let th = 5.0 + 3.0 * h;
    s.fill(s.snap_rect(Rect::new(x, y - th / 2.0, w, th)), 3.0, white(0.18))?;
    let fw = w * v.clamp(0.0, 1.0);
    if fw > 0.0 {
        s.fill(s.snap_rect(Rect::new(x, y - th / 2.0, fw, th)), 3.0, MINT)?;
    }
    if h > 0.0 {
        let knob = Rect::new(x + fw - 6.0 * h, y - 6.0 * h, 12.0 * h, 12.0 * h);
        s.shadow(kit, knob, 6.0 * h, false, Shadow { y: h, blur: 4.0 * h, spread: 0.0, color: black(0.4) })?;
        s.fill(knob, 6.0 * h, MINT)?;
    }
    Ok(())
}

/// m:ss, or h:mm:ss (renderer.js fmt)
pub fn fmt(sec: f32) -> String {
    let s = sec.max(0.0) as u32;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// cubic-bezier(x1, y1, x2, y2) at t
pub fn bezier(p: [f32; 4], t: f32) -> f32 {
    if t <= 0.0 || t >= 1.0 {
        return t.clamp(0.0, 1.0);
    }
    let f = |a: f32, b: f32, u: f32| 3.0 * a * u * (1.0 - u) * (1.0 - u) + 3.0 * b * u * u * (1.0 - u) + u * u * u;
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..22 {
        let m = (lo + hi) / 2.0;
        if f(p[0], p[2], m) < t { lo = m } else { hi = m }
    }
    f(p[1], p[3], (lo + hi) / 2.0)
}

fn about(x: f32, y: f32, sx: f32, sy: f32) -> Matrix3x2 {
    Matrix3x2 { M11: sx, M12: 0.0, M21: 0.0, M22: sy, M31: x - x * sx, M32: y - y * sy }
}

impl Scene {
    pub fn new() -> Scene {
        Scene { part: None, fx: None, fx_bmp: None, plate: None, veil: None, tool_pic: None, crests: Default::default(), apps: Default::default(), glass: None, glass_bmp: None, art: Art::default(), card: None, art_bmp: [None, None], pic: None, aside: None }
    }
    /// The picture beside the window's, at its scale.
    fn take_aside(&mut self, kit: &Kit, s: &Surface) -> Result<Surface> {
        let Some(mut a) = self.aside.take() else { return Surface::new(kit, s.w, s.h, s.k) };
        if a.k != s.k {
            a.set_k(s.k);
        }
        Ok(a)
    }
    /// What belongs to a surface that is gone is made again.
    pub fn renew(&mut self) {
        (self.glass_bmp, self.art_bmp, self.aside, self.tool_pic) = (None, [None, None], None, None);
    }
    pub fn no_glass(&self) -> bool {
        self.glass.is_none()
    }
    pub fn set_glass(&mut self, g: Option<Vec<u8>>) {
        self.set_glass_of(g, WIN_W as usize, WIN_H as usize);
    }
    pub fn take_glass(&mut self) -> Option<Vec<u8>> {
        self.glass_bmp = None;
        self.glass.take().map(|g| g.px)
    }
    /// The glass of a window that isn't the island's, in its size.
    pub fn set_glass_of(&mut self, g: Option<Vec<u8>>, w: usize, h: usize) {
        self.glass = g.map(|px| Pixels { w, h, px });
        self.glass_bmp = None;
    }
    pub fn has_crest(&self, id: &str) -> bool {
        self.crests.contains_key(id)
    }
    /// A club's picture; one that can't be read is left out.
    pub fn set_crest(&mut self, kit: &Kit, id: &str, bytes: &[u8], k: f32) {
        let at = |side: f32| kit.decode_square(bytes, (side * k).round() as u32).unwrap_or_default();
        self.crests.insert(id.into(), CRESTS.map(at));
    }
    /// A team's short name in the look the user chose, where its crest may not be shown.
    pub fn set_name(&mut self, id: &str, b: &matches::Badge, k: f32) {
        let at = |side: f32| {
            let (n, px) = names::draw(names::chosen(), &b.short, b.colors.map(|c| [c.0, c.1, c.2]), side * k);
            Pixels { w: n, h: n, px }
        };
        self.crests.insert(id.into(), CRESTS.map(at));
    }
    /// The names are drawn again, in another look.
    pub fn forget_names(&mut self) {
        self.crests.clear();
    }
    fn crest(&self, s: &Surface, id: &str, x: f32, y: f32, big: bool) -> Result<()> {
        let side = if big { CREST_BIG } else { CREST };
        self.crest_in(s, id, Rect::new(x, y, side, side))
    }
    fn crest_in(&self, s: &Surface, id: &str, Rect { x, y, w: side, .. }: Rect) -> Result<()> {
        let kept = CRESTS.iter().position(|c| side <= *c).unwrap_or(CRESTS.len() - 1);
        // a name's drawing reaches past its place
        let past = if cfg!(feature = "store") { side * (names::WIDE - 1.0) / 2.0 } else { 0.0 };
        let (x, y, side) = (x - past, y - past, side + 2.0 * past);
        match self.crests.get(id).map(|c| &c[kept]).filter(|p| !p.px.is_empty()) {
            Some(p) => {
                s.image(&s.bitmap(p)?, s.snap_rect(Rect::new(x, y, side, side)), 1.0);
                Ok(())
            }
            None => Ok(()),
        }
    }
    pub fn has_app(&self, app: &str) -> bool {
        self.apps.contains_key(app)
    }
    pub fn set_app(&mut self, app: &str, p: Pixels) {
        self.apps.insert(app.into(), p);
    }
    /// Only the icons of the apps still in the list are kept.
    pub fn keep_apps(&mut self, v: &inbox::View) {
        self.apps.retain(|a, _| v.items.iter().any(|i| i.app == *a));
    }
    pub fn set_pic(&mut self, p: Option<Pixels>) {
        self.pic = p;
    }
    pub fn set_card(&mut self, c: Option<Card>) {
        self.card = c;
    }
    pub fn take_card(&mut self) -> Option<Card> {
        self.card.take()
    }
    /// The card's words as plain text, and where they are from.
    pub fn card_text(&self) -> String {
        self.card.as_ref().map_or(String::new(), |c| if c.item.from.is_empty() { c.plain.clone() } else { format!("{}\n{}", c.plain, c.item.from) })
    }
    pub fn take_art(&mut self) -> Art {
        self.art_bmp = [None, None];
        std::mem::take(&mut self.art)
    }
    pub fn set_art(&mut self, a: Art) {
        self.art = a;
        self.art_bmp = [None, None];
    }
    /// Once nothing moves: what only a moving layer needs is given back.
    pub fn settle(&mut self, closed: bool) {
        self.aside = None;
        if closed {
            self.glass_bmp = None;
            (self.fx, self.fx_bmp) = (None, None);
        }
        self.art_bmp[1] = None;
    }

    pub fn draw(&mut self, kit: &Kit, s: &Surface, fr: &Frame, f: &Facts, t: &Touch) -> Result<()> {
        self.draw_in(kit, s, fr, f, t, None)
    }

    /// What a running timer changes in a still picture, or Claude's time.
    pub fn timer_box(&self, fr: &Frame, f: &Facts) -> Rect {
        let r = fr.room();
        if fr.compact == Layer::IN && f.ai_shown().is_some() {
            return Rect::new(r.x + 8.0, 4.0, r.w - 16.0, 22.0);
        }
        let r = if fr.open == Layer::IN { r } else { between(r, f) };
        if fr.pose.side() && fr.open != Layer::IN {
            return fr.rect();
        }
        if fr.open == Layer::IN { Rect::new(r.x + 16.0, 85.0, 129.0, 129.0) } else { Rect::new(r.x + r.w - 70.0, 4.0, 60.0, 22.0) }
    }

    /// Where the effect's picture starts: it hangs in the middle of the island, or from the screen's edge.
    pub fn fx_at(s: &Surface, fr: &Frame) -> (f32, f32) {
        let (r, wide) = (fr.rect(), OPEN.0 * fr.inner);
        let x = match fr.pose {
            Pose::Left => r.x,
            Pose::Right => r.x + r.w - wide,
            _ => r.x + (r.w - wide) / 2.0,
        };
        (s.snap(x), r.y)
    }
    /// The effect at this moment, made when there is none; false when nothing changed.
    pub fn stage(&mut self, kind: fx::Kind, k: f32, pose: Pose, n: fx::Now) -> bool {
        if !self.fx.as_ref().is_some_and(|f| f.is(kind, k)) {
            self.fx = Some(Self::first(kind, k, pose, n));
            self.fx_bmp = None;
        }
        let new = self.fx.as_mut().unwrap().draw(n);
        if new {
            self.fx_bmp = None;
        }
        new
    }

    /// The effect with its first picture.
    pub fn first(kind: fx::Kind, k: f32, pose: Pose, n: fx::Now) -> Fx {
        let b = pose.body(Rect::new(0.0, 0.0, OPEN.0, OPEN.1));
        let mut fx = Fx::new(kind, k, [b.x, b.y, b.w, b.h]);
        fx.draw(n);
        fx
    }
    /// Where a moving theme's effect is in the window's picture; None when it doesn't fit in it.
    pub fn over_box(&self, s: &Surface, fr: &Frame) -> Option<RECT> {
        let (w, h) = self.fx.as_ref().map(|f| (f.w as i32, f.h as i32))?;
        let ((ax, ay), at) = (Self::fx_at(s, fr), s.at.get());
        let (x, y) = (at.0 + (ax * s.k).round() as i32, at.1 + (ay * s.k).round() as i32);
        let r = RECT { left: x, top: y, right: (x + w).min(s.w), bottom: (y + h).min(s.h) };
        (x >= 0 && y >= 0 && r.right > x + 4 && r.bottom > y).then_some(r)
    }
    /// The picture, or a box of it, with one grey (0 .. 255) in the effect's place: from white and from
    /// black comes what lies over the effect (Over), and then only the effect is drawn.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_on(&mut self, grey: f32, kit: &Kit, s: &Surface, fr: &Frame, f: &Facts, t: &Touch, only: Option<Rect>) -> Result<()> {
        self.plate = Some(Rgba(grey, grey, grey, 1.0));
        let done = self.draw_in(kit, s, fr, f, t, only);
        self.plate = None;
        done
    }
    /// All of the picture taken apart, at once.
    pub fn lift(&mut self, kit: &Kit, s: &Surface, fr: &Frame, f: &Facts, t: &Touch) -> Result<Option<Over>> {
        let Some(at) = self.over_box(s, fr) else { return Ok(None) };
        self.draw_on(255.0, kit, s, fr, f, t, None)?;
        let white = Over::cut(s, at);
        self.draw_on(0.0, kit, s, fr, f, t, None)?;
        Ok(Some(Over::new(at, &white, Over::cut(s, at))))
    }
    /// What the seconds change in the still open island: the song's line, or the timer.
    pub fn ticking(&self, kit: &Kit, fr: &Frame, f: &Facts) -> Option<Rect> {
        match f.tab {
            0 if f.dur > 0.0 => {
                let p = Places::new(kit, fr.room(), f, &fr.tabs);
                let at = p.title.0 - 2.0;
                Some(Rect::new(at, p.progress - 1.0, p.bar.x + p.bar.w + 46.0 - at, 20.0))
            }
            2 => Some(self.timer_box(fr, f)),
            _ => None,
        }
    }

    /// The picture, or only what is in the box only of it.
    pub fn draw_in(&mut self, kit: &Kit, s: &Surface, fr: &Frame, f: &Facts, t: &Touch, only: Option<Rect>) -> Result<()> {
        kit.at(s.k);
        self.veil = f.bar.map(|b| b.clear);
        let look = theme::now();
        let fr = &Frame { r: look.as_ref().and_then(|t| t.radius).map_or(fr.r, |r| r.min(fr.r)), ..fr.clone() };
        // the island stands on a whole device pixel, and everything in it is placed from there
        let r = Rect { x: s.snap(fr.rect().x), ..fr.rect() };
        let sr = s.snap_rect(fr.rect());
        // how closed it is, for the looks that change its paint
        let closed = (fr.info.opacity + fr.compact.opacity).min(1.0) * if fr.pose.side() || fr.is_line { 0.0 } else { 1.0 };
        let shape = fr.pose.body(sr);
        match only {
            Some(b) => s.begin_in(b),
            None => s.begin(),
        }
        // (a box taken apart is inside the island: nothing around it)
        if (only.is_none() || self.plate.is_none()) && self.part.is_none_or(|p| p == Part::Shadow) {
            self.shadows(kit, s, sr, shape, fr)?;
        }
        if let Some(t) = fr.party.filter(|_| self.part.is_none_or(|p| p == Part::Shadow) && fr.peek.opacity <= 0.0 && !(f.toast.clear() && fr.toast.opacity > 0.0)) {
            self.rings(kit, s, shape, fr.r, f, fr.toast, t)?;
        }
        if fr.pose == Pose::Low && !fr.is_line && self.part.is_none_or(|p| p == Part::Shadow) && look.is_some_and(|t| t.ears) {
            for x in [sr.x + sr.w * 0.16, sr.x + sr.w * 0.84 - 16.0] {
                s.icon(kit, &["M0 24 12 0 24 24Z"], Rect::new(x, sr.y - 9.0, 16.0, 11.0), None, if theme::black_closed() { Rgba(0.0, 0.0, 0.0, 1.0).mix(Rgba(43.0, 43.0, 51.0, 1.0), fr.tint.clamp(0.0, 1.0)) } else { Rgba(43.0, 43.0, 51.0, 1.0) })?;
            }
        }
        if matches!(self.part, Some(Part::Words | Part::Shadow)) {
        } else if fr.is_line {
            // its colour comes as it gets thin: on the whole open island it covered the words
            let thin = thin(fr.w, fr.h);
            if thin < 1.0 {
                self.surface(kit, s, sr, shape, fr, (0.0, None))?;
            }
            let c = match &f.sys.used {
                [_, cam] if !cam.is_empty() => GREEN,
                [mic, _] if !mic.is_empty() => ORANGE,
                _ if f.mic_off => ALARM,
                _ => MINT.alpha(0.95),
            };
            s.fill(shape, fr.r, c.alpha(thin))?;
        } else {
            let smoke = if f.face == Face::Smoke { closed } else { 0.0 };
            // a song's own colour, while it has the closed notch
            let hue = (f.face == Face::Colour && !f.taken() && !f.timer.notch && !fr.pose.side()).then(|| hue(&self.art.small)).flatten().map(|c| (c, fr.compact.opacity.min(1.0)));
            self.surface(kit, s, sr, shape, fr, (smoke, hue))?;
        }
        if f.toast.clear() && fr.toast.opacity > 0.0 && theme::now().is_none() && !fr.pose.side() && self.part.is_none_or(|p| p == Part::Glass) {
            Self::note_glass(kit, s, sr, shape, fr.r, &f.toast, fr.toast.opacity.min(1.0))?;
        }
        if matches!(self.part, Some(Part::Glass | Part::Shadow)) {
            return s.end();
        }
        s.push_clip(kit, shape, fr.r)?;
        for (layer, which) in [(fr.info, 0), (fr.compact, 1), (fr.toast, 2), (fr.card, 3), (fr.open, 4), (fr.peek, 5)] {
            if layer.opacity <= 0.0 {
                continue;
            }
            // the open island is drawn smaller than the closed one: what is on its way in or out keeps its own size
            let q = if which == 4 { fr.inner } else { fr.outer };
            let whole = r;
            let all = which == 4 && fr.whole && !fr.pose.side();
            let (w, h) = if all { (OPEN.0, open_size(f).1) } else { (fr.w / q, fr.h / q) };
            let own = Frame { w, h, r: fr.r / q, outer: 1.0, inner: 1.0, ..fr.clone() };
            let (fr, r) = if q == 1.0 && !all { (fr, r) } else { (&own, Rect { x: s.snap(own.rect().x), ..own.rect() }) };
            let black = which < 3 && theme::black_closed() && !(which == 2 && f.toast.clear());
            if layer == Layer::IN && q == 1.0 {
                theme::on_black(black, || self.layer(kit, s, which, r, fr, f, t))?;
                continue;
            }
            // on its way: drawn aside, blurred, then faded and scaled about the island's middle
            let (w, h) = (((r.x + r.w).min(WIN_W) * s.k).ceil() as i32, ((r.y + r.h) * s.k).ceil() as i32);
            if w <= 0 || h <= 0 {
                continue;
            }
            let aside = self.take_aside(kit, s)?;
            aside.begin();
            theme::on_black(black, || self.layer(kit, &aside, which, r, fr, f, t))?;
            aside.end()?;
            let (w, h) = (w.min(s.w) as usize, h.min(s.h) as usize);
            let row = s.w as usize * 4;
            let rows = aside.pixels().chunks_exact(row).take(h).flat_map(|r| &r[..w * 4]);
            // blurred, half the pixels show the same picture at a quarter of the work
            let step = if layer.blur > 0.8 { 2 } else { 1 };
            let (mut w, mut h) = (w, h);
            let px = if step == 2 {
                let mut p;
                (p, w, h) = blur::half(aside.pixels(), row, w, h);
                blur::blur::<4>(&mut p, w, h, layer.blur * s.k / 2.0);
                p.iter().map(|v| (v + 0.5) as u8).collect()
            } else if layer.blur > 0.05 {
                let mut p: Vec<f32> = rows.map(|v| *v as f32).collect();
                blur::blur::<4>(&mut p, w, h, layer.blur * s.k);
                p.iter().map(|v| (v + 0.5) as u8).collect()
            } else {
                // (row by row: a byte at a time this was half of the frame)
                aside.pixels().chunks_exact(row).take(h).map(|r| &r[..w * 4]).collect::<Vec<_>>().concat()
            };
            let b = s.bitmap(&Pixels { w, h, px })?;
            self.aside = Some(aside);
            let ((cx, cy), (from, _), k) = (whole.center(), r.center(), layer.scale * q);
            s.transform(&Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: cx - from * k, M32: cy - cy * layer.scale });
            s.image(&b, Rect::new(0.0, 0.0, (w * step) as f32 / s.k, (h * step) as f32 / s.k), layer.opacity);
            s.transform(&Matrix3x2::identity());
        }
        if fr.mark {
            for (i, (icon, c)) in [(MIC_OFF, ALARM, f.mic_off), (BELL_OFF, SOFT, f.hush)].into_iter().filter(|m| m.2).map(|m| (m.0, m.1)).enumerate() {
                s.icon(kit, icon, Rect::new(s.snap(r.x + 11.9 + 22.0 * i as f32), s.snap(r.y + r.h / 2.0) - 7.5, 15.0, 15.0), Some(2.2), c)?;
            }
        }
        // orange: the microphone is used; green: the camera
        let (d, gap) = match fr.dots { Dots::Closed => (7.0, 4.0), Dots::Toast => (5.0, 3.0), _ => (6.0, 4.0) };
        let on: Vec<Rgba> = f.sys.used.iter().zip([ORANGE, GREEN]).filter(|(u, _)| !u.is_empty() && fr.dots != Dots::None).map(|(_, c)| c).collect();
        let run = on.len() as f32 * (d + gap) - gap;
        for (i, c) in on.into_iter().enumerate() {
            let along = i as f32 * (d + gap);
            let (x, y) = match fr.dots {
                _ if fr.pose.side() && fr.open == Layer::OUT => (r.x + (r.w - run) / 2.0 + along, r.y + 10.0),
                Dots::Closed => (r.x + r.w - 12.0 - run + along, r.y + (r.h - d) / 2.0),
                Dots::Toast => (r.x + r.w - 6.0 - d, r.y + (r.h - run) / 2.0 + along),
                // (between the weather and the buttons)
                Dots::Open if f.tall.is_some() && fr.look == Look::Open => (r.x + if fr.pose == Pose::Right { 68.0 } else { 132.0 } + along, r.y + r.h - 30.0),
                Dots::Open if f.bar.is_some() && fr.look == Look::Open => (r.x + (r.w - run) / 2.0 + along, r.y + 3.0),
                _ => (r.x + r.w - 26.0 - run + along, r.y + 12.0),
            };
            let b = Rect::new(x, y, d, d).inset(d / 2.0 * (1.0 - fr.dot));
            s.shadow(kit, b, b.w / 2.0, false, Shadow { y: 0.0, blur: 6.0, spread: 0.0, color: c })?;
            if c == GREEN && fr.dots == Dots::Closed {
                // a small camera: the green dot there is the notifications'
                s.fill(Rect { y: b.y + b.h * 0.07, h: b.h * 0.86, ..b }, b.w * 0.26, c)?;
                s.fill(Rect::new(b.x + b.w * 1.13, b.y + b.h * 0.24, b.w * 0.3, b.h * 0.52), b.w * 0.12, c)?;
                continue;
            }
            s.fill(b, b.w / 2.0, c)?;
        }
        s.pop();
        if let Some(v) = f.bar {
            self.bar_card(kit, s, fr, f, v, t)?;
        }
        if only.is_some() {
            s.pop_box();
        }
        s.end()
    }

    fn arts(&mut self, s: &Surface, moving: bool) -> Result<[ID2D1Bitmap; 4]> {
        let at = &mut self.art_bmp[moving as usize];
        if at.is_none() {
            *at = Some([s.bitmap(&self.art.big)?, s.bitmap(&self.art.small)?, s.bitmap(&self.art.glow)?, s.bitmap(&self.art.mid)?]);
        }
        Ok(at.clone().unwrap())
    }

    #[allow(clippy::too_many_arguments)]
    fn layer(&mut self, kit: &Kit, s: &Surface, which: usize, r: Rect, fr: &Frame, f: &Facts, t: &Touch) -> Result<()> {
        let side = fr.pose.side();
        let r = if which < 2 && !side { between(r, f) } else { r };
        match which {
            0 if side => {
                closed::dot(s, r.x + r.w / 2.0, r.y + r.h - 13.0, f.dot)?;
                self.side_idle(kit, s, r, f)
            }
            1 if side => self.side_compact(kit, s, r, fr, f),
            2 if matches!(f.toast.note, Note::Phone | Note::Update) => self.from_phone(kit, s, r, &f.toast),
            2 if f.toast.note == Note::Lineup => self.lineup_out(kit, s, r, &f.toast),
            2 if side => self.side_toast(kit, s, r, f),
            0 => {
                closed::dot(s, r.x + r.w - closed::DOT_IN, r.y + r.h / 2.0, f.dot)?;
                self.idle(kit, s, r, f)
            }
            1 => self.compact(kit, s, r, fr, f),
            2 if f.toast.note == Note::App => self.notification(kit, s, r, &f.toast, fr.party),
            2 => {
                if f.toast.note == Note::MeetNow {
                    s.radial(fr.pose.body(s.snap_rect(r)), fr.r, (r.x + r.w, r.y + r.h / 2.0), (r.w * 1.2, r.h * 1.4), &[(0.0, GREEN.alpha(0.32)), (0.65, GREEN.alpha(0.0))], 1.0)?;
                }
                self.toast(kit, s, r, f, bell(fr.party))
            }
            5 => self.peek(kit, s, r, fr, f),
            3 => self.reminder(kit, s, r, fr, f, t),
            _ if f.bar.is_some() => self.bar(kit, s, r, fr, f, f.bar.unwrap_or_default(), t),
            _ if f.tall.is_some() => self.tall(kit, s, r, fr, f, t),
            _ => self.open(kit, s, Rect { x: s.snap(fr.room().x), ..fr.room() }, fr, f, t),
        }
    }

    /// Words in the middle of the island on the screen's side.
    fn middle(&self, kit: &Kit, s: &Surface, r: Rect, t: &str, font: Font, y: f32, c: Rgba) -> Result<()> {
        self.to_right(kit, s, t, font, r.x + (r.w + kit.measure(t, font)) / 2.0, y, 0.0, c)
    }

    fn open(&mut self, kit: &Kit, s: &Surface, r: Rect, fr: &Frame, f: &Facts, t: &Touch) -> Result<()> {
        let p = Places::new(kit, r, f, &fr.tabs);
        if f.wide {
            // the tabs and the time are in the pieces beside it
            s.text(kit, TAB_NAMES[f.tab], font(19.0, 700), p.art.x + 4.0, 16.0, 24.0, 200.0, false, WHITE)?;
        } else {
            self.top_row(kit, s, fr, f, t, &p)?;
        }
        self.top_buttons(kit, s, fr, f, t, [p.gear, p.keep, p.hush])?;

        if fr.view == 1.0 {
            return self.tab(kit, s, r, &p, fr, f, t);
        }
        // the tab arrives: @keyframes viewin
        let (cx, cy) = (r.x + r.w / 2.0, 54.0 + (r.h - 70.0) / 2.0);
        let k = 0.98 + 0.02 * fr.view;
        s.push_opacity(Rect::new(0.0, 0.0, WIN_W, WIN_H), fr.view);
        let m = about(cx, cy, k, k);
        s.transform(&Matrix3x2 { M32: m.M32 + 8.0 * (1.0 - fr.view), ..m });
        let done = self.tab(kit, s, r, &p, fr, f, t);
        s.transform(&Matrix3x2::identity());
        s.pop();
        done
    }

    /// The tabs in a row, and the weather and the time.
    fn top_row(&self, kit: &Kit, s: &Surface, fr: &Frame, f: &Facts, t: &Touch, p: &Places) -> Result<()> {
        let seg = s.snap_rect(p.seg);
        // over a moving effect the boxes are darker, so what is on them is read at once
        let live = theme::now().filter(|t| t.live.is_some());
        s.fill(seg, 14.0, black(if live.is_some() { 0.62 } else { 0.22 }))?;
        if live.is_some() {
            let x = if f.temp.is_some() { p.temp.unwrap_or(p.clock) } else { p.clock } - 11.0;
            s.fill(s.snap_rect(Rect::new(x, 14.0, p.gear.x + p.gear.w + 3.0 - x, 28.0)), 14.0, black(0.5))?;
        }
        s.ring(kit, seg, 14.0, seg.inset(0.5), 13.5, white(0.08))?;
        // it slides (a transform), so it is not on whole pixels itself
        let th = s.snap_rect(Rect::new(p.seg.x, 13.0, fr.thumb.1, 30.0));
        let th = Rect { x: th.x + fr.thumb.0, ..th };
        s.shadow(kit, th, 11.0, false, Shadow { y: 2.0, blur: 8.0, spread: 0.0, color: black(0.25) })?;
        s.fill(th, 11.0, white(0.92))?;
        for (i, icon) in [NOTE, MOON, CLOCK, SPEAKER, PULSE, PAGE, CLIP, BALL, BELL].into_iter().enumerate().filter(|(i, _)| p.tabs[*i].w > 0.0) {
            let b = p.tabs[i];
            let l = fr.tabs[i];
            let c = SOFT.mix(WHITE, t.hover[Target::Tab(i).index()] * (1.0 - l.ink)).mix(INK, l.ink);
            let x = b.x + if i == f.tab { 11.0 } else { tab_pad(f) };
            s.icon(kit, icon, Rect::new(x, 20.0, 16.0, 16.0), S, c)?;
            if l.name > 0.0 && l.room > 0.0 {
                let f = tab_font(i == f.tab);
                let (x, h) = (x + 16.0 + l.gap, kit.line(f));
                s.push_box(Rect::new(x, 28.0 - h / 2.0, l.room.min(kit.measure(TAB_NAMES[i], f)) + 0.5, h));
                s.text(kit, TAB_NAMES[i], f, x, 28.0 - h / 2.0, 0.0, 1000.0, false, c.alpha(l.name))?;
                s.pop_box();
            }
        }
        let f13 = font(13.0, 600);
        if let Some((d, x)) = f.temp.as_ref().zip(p.temp) {
            s.text(kit, d, f13, x, 28.0 - kit.line(f13) / 2.0, 0.0, 1000.0, false, WHITE)?;
        }
        s.text(kit, &f.time[..p.time_len], TIME, p.clock, 20.3, 15.4, 1000.0, false, WHITE)
    }

    /// The gear, the pin and the bell.
    fn top_buttons(&self, kit: &Kit, s: &Surface, fr: &Frame, f: &Facts, t: &Touch, [gear, keep, hush]: [Rect; 3]) -> Result<()> {
        let g = t.hover[Target::Settings.index()];
        s.fill(gear, 13.0, FILL_1.alpha(g))?;
        let (gx, gy) = gear.center();
        s.transform(&Matrix3x2::rotation_around(60f32.to_radians() * fr.gear, Vector2 { X: gx, Y: gy }));
        s.icon(kit, GEAR, Rect::new(gear.x + 5.5, gear.y + 5.5, 15.0, 15.0), S, DIM.mix(WHITE, g))?;
        s.transform(&Matrix3x2::identity());
        let g = t.hover[Target::Keep.index()];
        s.fill(keep, 13.0, if f.kept { MINT.alpha(0.18 + 0.08 * g) } else { FILL_1.alpha(g) })?;
        s.icon(kit, PIN, Rect::new(keep.x + 5.5, keep.y + 5.5, 15.0, 15.0), S, if f.kept { MINT } else { DIM.mix(WHITE, g) })?;
        let g = t.hover[Target::Hush.index()];
        s.fill(hush, 13.0, if f.hush { ORANGE.alpha(0.18 + 0.08 * g) } else { FILL_1.alpha(g) })?;
        s.icon(kit, if f.hush { BELL_OFF } else { BELL }, Rect::new(hush.x + 5.5, hush.y + 5.5, 15.0, 15.0), S, if f.hush { ORANGE } else { DIM.mix(WHITE, g) })
    }

    #[allow(clippy::too_many_arguments)]
    fn tab(&mut self, kit: &Kit, s: &Surface, r: Rect, p: &Places, fr: &Frame, f: &Facts, t: &Touch) -> Result<()> {
        if f.tab == MATCHES {
            let high = open_size(f).1;
            return f.matches.as_ref().map_or(Ok(()), |v| if let Some(g) = &v.game { self.game(kit, s, r, v, g, t, high) } else if let Some(t_) = &v.table { self.standings(kit, s, r, v, t_, t, high) } else if roomy(f) { self.next_match(kit, s, r, v, t) } else { self.schedule(kit, s, r, v, t) });
        }
        if f.tab == 1 {
            return self.prayer(kit, s, r, p, f);
        }
        if f.tab == 2 {
            return self.timer(kit, s, r, p, &f.timer, (f.lists.typing, f.lists.caret), t);
        }
        if f.tab == 3 {
            return self.sound(kit, s, r, f, t);
        }
        if f.tab == ALERTS {
            return f.inbox.as_ref().map_or(Ok(()), |v| self.inbox(kit, s, r, v, t));
        }
        if f.tab >= 5 {
            return self.lists(kit, s, r, f.tab == 6, &f.lists, t);
        }
        if f.tab == 4 {
            return self.system(kit, s, r, &f.sys, t, fr.wave.is_some());
        }
        if !f.has {
            return self.empty(kit, s, r);
        }
        // the cover and its glow
        let [big, _, glow, _] = self.arts(s, fr.open != Layer::IN)?;
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let (ax, ay) = p.art.center();
        let gs = mix(0.8, 0.92, fr.art);
        let side = (132.0 + 2.0 * GLOW_M as f32) * gs;
        s.image(&glow, Rect::new(ax - side / 2.0, ay + mix(4.0, 8.0, fr.art) - side / 2.0, side, side), mix(0.35, 0.65, fr.art_glow));
        let k = mix(0.88, 1.0, fr.art);
        s.transform(&about(ax, ay, k, k));
        let a = s.snap_rect(p.art);
        s.ring(kit, a.inset(-0.5), 18.5, a, 18.0, white(0.16))?;
        s.image_rounded(&big, a, 18.0)?;
        s.transform(&Matrix3x2::identity());

        // the song
        let (bx, top) = p.title;
        s.text(kit, &f.title, TITLE, bx, top, 20.0, p.text_w, false, WHITE)?;
        s.text(kit, f.oops.unwrap_or(&f.artist), font(12.5, 400), bx, top + 22.0, 16.875, p.text_w, false, if f.oops.is_some() { Rgba(255.0, 69.0, 58.0, 1.0) } else { SOFT })?;
        if fr.wave.is_some() || !f.playing {
            self.eq(s, p.eq.0, p.eq.1, BIG, fr.wave.filter(|_| f.playing), 5)?;
        }
        if let Some(b) = p.pip {
            let h = t.hover[Target::PopOut.index()];
            s.fill(s.snap_rect(b), 15.0, FILL_1)?;
            s.icon(kit, POPOUT, b.inset(6.5), S, SOFT.mix(WHITE, h))?;
        }
        if let Some(l) = &f.lyric {
            s.text(kit, l, LYRIC, bx, p.lyric_y, 0.0, p.bar.w + 88.0, false, MINT)?;
        }

        // the bar
        if f.dur > 0.0 {
            let (y, b) = (p.progress, p.bar);
            let ty = y + 9.0 - kit.line(DIGITS) / 2.0;
            s.text(kit, &fmt(f.pos), DIGITS, bx, ty, 0.0, 1000.0, false, DIM)?;
            let left = format!("-{}", fmt(f.dur - f.pos));
            s.text(kit, &left, DIGITS, b.x + b.w + 44.0 - kit.measure(&left, DIGITS), ty, 0.0, 1000.0, false, DIM)?;
            slider(kit, s, (b.x, y + 9.0, b.w), f.pos / f.dur, t.hover[Target::Seek.index()])?;
        }

        // the buttons
        for (i, target) in [Target::Prev, Target::Toggle, Target::Next].into_iter().enumerate() {
            let b = p.ctl[i];
            let (x, y) = b.center();
            let k = 1.0 - 0.14 * t.press[target.index()];
            let h = t.hover[target.index()];
            s.transform(&about(x, y, k, k));
            let box_ = s.snap_rect(b);
            let live = theme::now().filter(|t| t.live.is_some());
            if let Some(v) = live.as_ref().filter(|_| i == 1) {
                s.shadow(kit, box_, 22.0, false, Shadow { y: 0.0, blur: 16.0, spread: 1.0, color: v.glow.alpha(0.7) })?;
                s.fill(box_, 22.0, v.play[0].mix(WHITE, 0.25 * h))?;
                s.icon(kit, if f.playing { PAUSE } else { PLAY }, b.inset(11.0), None, v.play[1])?;
            } else if i == 1 {
                s.shadow(kit, box_, 22.0, false, Shadow { y: 4.0, blur: 14.0, spread: 0.0, color: black(0.25) })?;
                // :hover keeps style.css's own rule (a fainter white fill) over the mint
                s.fill(box_, 22.0, MINT.mix(white(0.20), h))?;
                s.push_clip(kit, box_, 22.0)?;
                s.ring(kit, box_.inset(-4.0), 26.0, Rect::new(box_.x, box_.y + 0.5, box_.w, box_.h), 22.0, white(0.3))?;
                s.pop();
                s.icon(kit, if f.playing { PAUSE } else { PLAY }, b.inset(11.0), None, PLAY_INK)?;
            } else {
                if live.is_some() {
                    s.fill(box_, 18.0, black(0.55))?;
                }
                s.fill(box_, 18.0, FILL_1.alpha(h))?;
                s.icon(kit, if i == 0 { PREV } else { NEXT }, b.inset(8.0), None, WHITE)?;
            }
            s.transform(&Matrix3x2::identity());
        }
        Ok(())
    }

    /// Text whose right end is at `right`, whichever way it reads.
    #[allow(clippy::too_many_arguments)]
    fn to_right(&self, kit: &Kit, s: &Surface, t: &str, f: Font, right: f32, y: f32, line: f32, c: Rgba) -> Result<()> {
        let x = right - if rtl(t) { 1000.0 } else { kit.measure(t, f) };
        s.text(kit, t, f, x, y, line, 1000.0, false, c)
    }

    fn empty(&self, kit: &Kit, s: &Surface, r: Rect) -> Result<()> {
        let mid = 54.0 + (r.h - 70.0).max(0.0) / 2.0;
        let x = r.x + 16.0;
        let b = s.snap_rect(Rect::new(x + 6.0, mid - 38.0, 76.0, 76.0));
        s.linear(b, 22.0, b, 145.0, &[(0.0, white(0.14)), (1.0, white(0.04))])?;
        s.ring(kit, b, 22.0, b.inset(0.5), 21.5, white(0.15))?;
        s.icon(kit, NOTE, Rect::new(x + 29.0, mid - 15.0, 30.0, 30.0), S, DIM)?;
        s.text(kit, "Nothing playing", Font { size: 15.0, weight: 600, spacing: -0.15, tabular: false, mono: false }, x + 98.0, mid - 27.25, 18.75, 1000.0, false, WHITE)?;
        s.text(kit, "Play something in Spotify, YouTube or any player and it shows up here.", font(12.5, 400), x + 98.0, mid - 6.5, 16.875, r.w - 32.0 - 104.0, true, SOFT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wave_starts_like_the_page() {
        // the page's bars at currentTime 0 (ref/out/open-playing.json)
        let w = wave(Some(0.0));
        assert!((w[0] - 0.28).abs() < 0.001 && (w[1] - 0.9705).abs() < 0.03 && (w[4] - 0.9961).abs() < 0.02, "{w:?}");
    }

    /// The pin made the top row fuller: the widest hour stays off the tabs, whichever is open.
    #[test]
    fn a_song_shows_on_every_closed_look() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let kit = Kit::new(1.25).unwrap();
        let s = Surface::new(&kit, (WIN_W * 1.25) as i32, (WIN_H * 1.25) as i32, 1.25).unwrap();
        let fr = Frame { compact: Layer::IN, ..crate::shots::still(COMPACT) };
        for look in ["classic", "eyes", "black", "ring", "cat", "sound", "match", "smoke", "colour"] {
            let f = Facts { face: Face::parse(look), has: true, playing: true, ..Default::default() };
            let (alone, beside) = (Scene::new().wave(&kit, &s, &fr, &f, None), Scene::new().wave(&kit, &s, &fr, &Facts { dot: 1.0, ..f }, None));
            assert!(alone.w > 20.0, "{look}");
            // the dot of the new notifications is never drawn over
            assert!(beside.w > 20.0 && beside.x + beside.w <= fr.rect().x + fr.rect().w - closed::DOT_IN - 4.0, "{look}");
        }
    }
    #[test]
    fn a_song_shows_beside_a_running_timer() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let kit = Kit::new(1.25).unwrap();
        let s = Surface::new(&kit, (WIN_W * 1.25) as i32, (WIN_H * 1.25) as i32, 1.25).unwrap();
        let fr = Frame { compact: Layer::IN, ..crate::shots::still(COMPACT) };
        for look in ["classic", "eyes", "black", "ring", "cat", "sound", "match", "smoke", "colour"] {
            for played in [Played::Full, Played::Small] {
                let f = Facts { face: Face::parse(look), played, has: true, playing: true, timer: timer::View { notch: true, wave: true, left: 10_799.0, ..Default::default() }, ..Default::default() };
                let (r, w) = (fr.rect(), Scene::new().wave(&kit, &s, &fr, &f, None));
                let time = r.x + r.w - 14.0 - kit.measure(&fmt(10_799.0), Font { size: 13.5, ..TIME });
                assert!(w.w > 20.0 && w.x >= r.x + 32.0 && w.x + w.w <= time - 6.0, "{look}");
            }
        }
    }
    #[test]
    fn the_clock_has_room_beside_the_pin() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let kit = Kit::new(1.25).unwrap();
        for tab in 0..TABS {
            let f = Facts { tab, time: "12:44 PM".into(), temp: Some("-17°".into()), matches: Some(Default::default()), inbox: Some(Default::default()), ..Default::default() };
            let p = Places::new(&kit, Rect::new(0.0, 0.0, OPEN.0, OPEN.1), &f, &tab_looks(tab));
            let end = p.seg.x + p.seg.w;
            assert!(p.temp.unwrap_or(p.clock) >= end + 7.0, "{}: {} {:?} {}", TAB_NAMES[tab], end, p.temp, p.clock);
            assert!(p.keep.x + p.keep.w <= p.gear.x && p.hit(&kit, &f, p.keep.center().0, p.keep.center().1) == Some(Target::Keep));
            assert!(p.hush.x + p.hush.w <= p.keep.x && p.hit(&kit, &f, p.hush.center().0, p.hush.center().1) == Some(Target::Hush));
        }
    }

    /// Every square of the code is where a camera looks for it, sharp at every scale.
    #[test]
    fn the_code_is_drawn_sharp() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let code = qr::code("http://192.168.1.23:51234/0123456789abcdef").unwrap();
        for k in [1.0, 1.25, 1.5, 2.0] {
            let kit = Kit::new(k).unwrap();
            let s = Surface::new(&kit, (WIN_W * k) as i32, (WIN_H * k) as i32, k).unwrap();
            let f = Facts { toast: Toast { note: Note::Phone, code: Some(code), ..Default::default() }, ..Default::default() };
            let fr = Frame { toast: Layer::IN, ..crate::shots::still(CODE_CARD) };
            Scene::new().draw(&kit, &s, &fr, &f, &Touch::default()).unwrap();
            let (w, px) = (s.w as usize, s.pixels());
            let light = |x: usize, y: usize| px[(y * w + x) * 4 + 1];
            let (x0, y0) = (((WIN_W - 400.0) / 2.0 + 16.0) * k, 13.0 * k);
            // from inside the white, its first dark pixel
            let (x0, y0, room) = ((x0 + 6.0 * k) as usize, (y0 + 6.0 * k) as usize, (40.0 * k) as usize);
            let (fx, fy) = (y0..y0 + room).flat_map(|y| (x0..x0 + room).map(move |x| (x, y))).find(|(x, y)| light(*x, *y) < 100).unwrap();
            let cell = (118.0 * k / 36.0).floor() as usize;
            for (y, x) in (0..qr::N * cell).flat_map(|y| (0..qr::N * cell).map(move |x| (y, x))) {
                let dark = code[y / cell] >> (qr::N - 1 - x / cell) & 1 != 0;
                assert_eq!(light(fx + x, fy + y), if dark { 12 } else { 255 }, "{k}: {x} {y}");
            }
        }
    }
    #[test]
    fn times() {
        assert_eq!((fmt(83.9), fmt(3723.0), fmt(-1.0)), ("1:23".into(), "1:02:03".into(), "0:00".into()));
    }
}
