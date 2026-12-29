//! Alerts about the computer and other apps, by the page's own rules (renderer.js battery,
//! views/keyboard.js, network.js, netspeed.js, smartclip.js, screenshot.js, focus-missed.js and
//! nova-app's APP_NOTIFY_JS).
use nova_services::{netspeed, smartclip};

use super::*;

/// What a click on the alert does.
pub enum Act {
    Link(String),
    Copy(String),
    /// a recording
    Video(PathBuf),
    /// what came from the phone, together
    Phone(Vec<(PathBuf, u64)>),
    App(u32),
    Missed,
}

/// A notification on one line.
fn said(v: &Value) -> String {
    let s = |k: &str| v[k].as_str().unwrap_or("");
    let head = if s("title").is_empty() { s("app") } else { s("title") };
    if s("body").is_empty() { head.into() } else { format!("{head}: {}", s("body")) }
}

/// The picture of the app that sent it.
fn icon(kit: &Kit, v: &Value, side: f32) -> Option<Pixels> {
    let (_, b) = v["icon"].as_str()?.split_once(',')?;
    kit.decode_square(&song::unbase64(b), side.round() as u32).ok()
}

/// A message longer than the island: it moves from its start to its end, and stands while the
/// cursor is on it.
pub struct Reading {
    over: f32,
    secs: f32,
    run: f32,
    at: Instant,
}
const READ_AFTER: f32 = 1.2;
const NOTE_FOR: f32 = 6.0;

/// What was last heard about the computer.
#[derive(Default)]
pub struct Heard {
    keys: Option<i64>,
    caps: Option<bool>,
    proc: String,
    /// the low battery was said
    low: bool,
    down: Option<Instant>,
    /// slow pings in a row, and whether it was said
    slow: (u32, bool),
    pinged: Option<Instant>,
}

/// The calendar's meetings, and what was said of them (views/calendar.js).
#[derive(Default)]
pub struct Meetings {
    events: Vec<Value>,
    said: std::collections::HashSet<String>,
}
impl Meetings {
    pub fn new(v: &Value, was: &mut Meetings) -> Meetings {
        Meetings { events: v["events"].as_array().cloned().unwrap_or_default(), said: std::mem::take(&mut was.said) }
    }
    /// What is to be said at `ms`: the meeting, and the minutes left (0: it starts).
    fn due(&mut self, ms: f64) -> Option<(Value, u32)> {
        let Meetings { events, said } = self;
        events.iter().find_map(|e| {
            let left = e["start"].as_f64()? - ms;
            let min = [10, 1].into_iter().find(|m| left <= *m as f64 * 60e3 && left > (*m - 1) as f64 * 60e3).or((left <= 0.0 && left > -60e3).then_some(0))?;
            said.insert(format!("{}|{min}", e["id"])).then(|| (e.clone(), min))
        })
    }
}

/// A keyboard's language and its short name.
fn language(kl: i64) -> (String, String) {
    let (name, badge) = match kl & 0x3ff {
        0x01 => ("العربية", "ع"),
        0x09 => ("English", "EN"),
        0x0c => ("Français", "FR"),
        0x07 => ("Deutsch", "DE"),
        0x0a => ("Español", "ES"),
        0x10 => ("Italiano", "IT"),
        0x1f => ("Türkçe", "TR"),
        0x29 => ("فارسی", "فا"),
        0x20 => ("اردو", "ار"),
        0x19 => ("Русский", "RU"),
        0x16 => ("Português", "PT"),
        0x0d => ("עברית", "HE"),
        _ => return by_windows(kl as u32),
    };
    (name.into(), badge.into())
}

/// Any other language: its own name and two letters, as Windows has them.
fn by_windows(kl: u32) -> (String, String) {
    use windows::Win32::Globalization::*;
    let ask = |what| {
        let mut b = [0u16; 128];
        let n = unsafe { GetLocaleInfoW(kl, what, Some(&mut b)) } as usize;
        String::from_utf16_lossy(&b[..n.saturating_sub(1)])
    };
    let (name, short) = (ask(LOCALE_SNATIVELANGUAGENAME), ask(LOCALE_SISO639LANGNAME));
    if name.is_empty() || short.is_empty() {
        return ("Keyboard".into(), "⌨".into());
    }
    // "polski" stands beside "English"
    let mut c = name.chars();
    let name = c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect());
    (name, short.to_uppercase())
}

fn ago(d: Duration) -> String {
    match (d.as_secs_f32() / 60.0).round() as u32 {
        0 => "after a few seconds".into(),
        m if m < 60 => format!("after {m} min"),
        m => format!("after {} h {} min", m / 60, m % 60),
    }
}

/// A copied picture (BGRA) as small as the alert shows it: `h` pixels high, `most` wide at most.
fn small((w, h, px): (u32, u32, Vec<u8>), to_h: usize, most: usize) -> Pixels {
    let (w, h) = (w as usize, h as usize);
    let full = ((w * to_h) as f32 / h as f32).round().max(1.0) as usize;
    let to_w = full.min(most);
    // a wide one is cut on both sides; each new pixel is the middle of the old ones under it
    let left = (full - to_w) / 2;
    let mut out = Vec::with_capacity(to_w * to_h * 4);
    let span = |i: usize, n: usize, of: usize| (i * of / n)..((i + 1) * of / n).max(i * of / n + 1).min(of);
    for y in 0..to_h {
        for x in left..left + to_w {
            let (mut sum, mut n) = ([0u64; 4], 0);
            for sy in span(y, to_h, h) {
                for sx in span(x, full, w) {
                    let p = &px[(sy * w + sx) * 4..][..4];
                    for c in 0..3 {
                        sum[c] += p[c] as u64 * p[3] as u64 / 255;
                    }
                    sum[3] += p[3] as u64;
                    n += 1;
                }
            }
            out.extend(sum.map(|s| (s / n.max(1)) as u8));
        }
    }
    Pixels { w: to_w, h: to_h, px: out }
}

impl App {
    /// Whatever the system's line says that is news.
    pub(super) fn keyboard(&mut self, now: Instant, v: &Value) {
        let proc = v["fgProc"].as_str().unwrap_or("").to_string();
        if let Some(kl) = v["kl"].as_i64().filter(|k| *k > 0) {
            // with a layout for each app, another window changes it too: only real switches count
            if self.heard.keys.replace(kl).is_some_and(|was| was != kl) && proc == self.heard.proc && self.features.bool("kbdToast") {
                let (label, value) = language(kl);
                self.toast(now, Toast { note: Note::Keys, label, value, ..Default::default() }, 1400);
            }
        }
        if let Some(on) = v["caps"].as_bool() {
            if self.heard.caps.replace(on).is_some_and(|was| was != on) && self.features.bool("capsToast") {
                let (note, value) = if on { (Note::Caps, "On") } else { (Note::CapsOff, "Off") };
                self.toast(now, Toast { note, label: "Caps Lock".into(), value: value.into(), ..Default::default() }, 1400);
            }
        }
        self.heard.proc = proc;
    }

    pub(super) fn battery(&mut self, now: Instant, was: Option<(i64, bool)>, bat: Option<(i64, bool)>) {
        let (Some(was), Some((p, ac))) = (was, bat) else { return };
        if p > 20 {
            self.heard.low = false;
        }
        if !self.features.bool("battery") {
            return;
        }
        let (note, label, ms) = if ac != was.1 {
            (if ac { Note::Charging } else if p <= 20 { Note::Low } else { Note::Battery }, if ac { "Charging" } else { "On Battery" }, 3200)
        } else if !ac && p <= 20 && p != was.0 && !std::mem::replace(&mut self.heard.low, true) {
            (Note::Low, "Low Battery", 4500)
        } else {
            return;
        };
        let level = p as f32 / 100.0;
        self.m.level = Anim::new(level);
        self.toast(now, Toast { note, label: label.into(), value: format!("{p}%"), level, ..Default::default() }, ms);
    }

    /// A new copy: to the list, and what it is.
    pub(super) fn copied(&mut self, now: Instant) {
        let text = nova_sys::clip::read_text();
        let news = !text.is_empty() && !self.lists.is_known(&text);
        if !self.features.bool("clipboardHistory") {
            self.lists.known(text.clone());
        } else if self.lists.copied(text.clone()) {
            self.show_lists();
        }
        if news && self.features.bool("smartClipboard") && self.card.is_none() {
            if let Ok(Some(v)) = smartclip::classify(&text) {
                self.smart(now, &v);
            }
        }
        if self.features.bool("screenshotToast") {
            let (tx, hwnd, k) = (self.tx.clone(), self.hwnd.0 as isize, self.place.k);
            std::thread::spawn(move || {
                let Some(img) = nova_sys::clip::read_image().filter(|i| i.0 > 0 && i.1 > 0) else { return };
                let tall = img.1 > img.0;
                let _ = tx.send(Event::Shot(small(img, (22.0 * k).round() as usize, (40.0 * k).round() as usize), tall));
                let _ = unsafe { PostMessageW(Some(HWND(hwnd as *mut _)), WAKE, WPARAM(0), LPARAM(0)) };
            });
        }
    }

    pub(super) fn smart(&mut self, now: Instant, v: &Value) {
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let n = |k: &str| thousands(v[k].as_u64().unwrap_or(0) as usize);
        match v["type"].as_str() {
            Some("url") => {
                self.toast(now, Toast { note: Note::Link, stays: true, label: s("host"), value: "Open".into(), ..Default::default() }, 5000);
                self.act = Some(Act::Link(s("url")));
            }
            Some("color") => self.toast(now, Toast { note: Note::Color, label: s("color"), color: css_color(&s("color")), ..Default::default() }, 3000),
            Some("math") => {
                self.toast(now, Toast { note: Note::Math, stays: true, label: format!("{} =", s("expr")), value: s("result"), ..Default::default() }, 6000);
                self.act = Some(Act::Copy(s("result")));
            }
            Some("text") => self.toast(now, Toast { note: Note::Words, label: format!("{} words", n("words")), value: format!("{} chars", n("chars")), ..Default::default() }, 2600),
            _ => {}
        }
    }

    pub(super) fn shot(&mut self, now: Instant, p: Pixels, tall: bool) {
        self.scene.set_pic(Some(p));
        self.toast(now, Toast { note: Note::Shot, label: if tall { "Image copied" } else { "Screenshot copied" }.into(), ..Default::default() }, 6000);
    }

    /// What the network's and the notifications' threads tell.
    pub(super) fn service(&mut self, now: Instant, what: &str, v: &Value) {
        match what {
            "network" => self.network(now, v),
            "app-notify" => self.notified(now, v),
            "app-notify-gone" => {
                let ids: Vec<u32> = v.as_array().into_iter().flatten().filter_map(|i| i.as_u64()).map(|i| i as u32).collect();
                self.saw(now, &ids);
            }
            // the place was found, or found better
            "prayer" => self.load_prayer(),
            "calendar" => self.meetings = Meetings::new(v, &mut self.meetings),
            "mini" => {
                self.popping = false;
                if *v == true {
                    (self.hover, self.pinned) = (false, false);
                } else {
                    self.oops(now, "Couldn't find this video's YouTube link");
                }
            }
            _ => {}
        }
    }

    /// Once a second: a meeting that is near, or starts.
    pub(super) fn meet(&mut self, now: Instant, ms: f64) {
        if !self.features.bool("meetings") {
            return;
        }
        let Some((e, min)) = self.meetings.due(ms) else { return };
        let label = e["title"].as_str().unwrap_or("").to_string();
        if min > 0 {
            return self.toast(now, Toast { note: Note::Meet, label, value: format!("in {min} min"), ..Default::default() }, 5000);
        }
        let link = e["link"].as_str().filter(|l| nova_services::calendar::service::is_join_link(l)).map(str::to_string);
        self.toast(now, Toast { note: Note::MeetNow, stays: true, label, value: if link.is_some() { "Join" } else { "Now" }.into(), ..Default::default() }, 12000);
        self.act = link.map(Act::Link);
        if !self.trial.hidden {
            prayer::play(&[(0.0, 660.0), (0.18, 880.0)], 0.16, 0.02, 0.5);
        }
    }

    fn network(&mut self, now: Instant, v: &Value) {
        let p = &v["prev"];
        // the first reading is no news
        if p["internet"].is_null() {
            return;
        }
        let (had, has) = (p["internet"] == true, v["internet"] == true);
        if !had && has && !self.trial.hidden {
            self.catch_up();
        }
        if !self.features.bool("netToasts") {
            return;
        }
        let (note, label, value, ms) = if had && !has {
            self.heard.down = Some(now);
            (Note::NetOff, if v["link"] == "none" { "No connection" } else { "Internet lost" }, String::new(), 4500)
        } else if !had && has {
            let gone = self.heard.down.take().map(|t| ago(now - t));
            (Note::NetOn, "Back online", gone.unwrap_or_else(|| if v["link"] == "wifi" { "Wi-Fi" } else { "Ethernet" }.into()), 3500)
        } else if has && v["link"] == "wifi" && p["link"] != "wifi" {
            (Note::NetOn, "Connected to Wi-Fi", String::new(), 3000)
        } else {
            return;
        };
        self.toast(now, Toast { note, label: label.into(), value, ..Default::default() }, ms);
    }

    /// Six slow pings in a row are said once.
    pub(super) fn slow_net(&mut self, now: Instant) {
        if self.heard.pinged.is_some_and(|t| now - t < Duration::from_secs(10)) {
            return;
        }
        self.heard.pinged = Some(now);
        let ping = netspeed::PING_MS.load(std::sync::atomic::Ordering::Relaxed);
        let (high, said) = &mut self.heard.slow;
        if ping > 200 {
            *high += 1;
        } else if (0..150).contains(&ping) {
            (*high, *said) = (0, false);
        }
        if *high >= 6 && !*said && self.features.bool("slowNetToast") {
            *said = true;
            self.toast(now, Toast { note: Note::NetOff, label: "Internet is slow".into(), value: format!("{ping} ms"), ..Default::default() }, 4500);
        }
    }

    /// These notifications were seen: the number forgets them, the list keeps them.
    fn saw(&mut self, now: Instant, ids: &[u32]) {
        self.count.read(ids);
        if let Some(l) = &mut self.facts.inbox {
            let new = l.new();
            l.read(ids);
            self.dirty |= l.new() != new;
        }
        self.tell_count(now);
    }

    /// Another app's notification; one that comes while the user focuses waits for the end.
    fn notified(&mut self, now: Instant, v: &Value) {
        let mut text = said(v);
        // the ones that came with it first
        let all: Vec<&Value> = v["others"].as_array().into_iter().flatten().chain([v]).collect();
        let focusing = self.timer.focusing();
        for v in &all {
            let app = v["app"].as_str().unwrap_or("");
            self.count.came(now, v["id"].as_u64().unwrap_or(0) as u32, app);
            if let Some(l) = &mut self.facts.inbox {
                l.add(v, now_ms());
                if !self.scene.has_app(app) {
                    if let Some(p) = icon(&self.kit, v, 24.0 * self.place.k) {
                        self.scene.set_app(app, p);
                    }
                }
                self.scene.keep_apps(l);
                self.held_back += focusing as usize;
            } else if focusing {
                self.facts.lists.missed.insert(0, (app.into(), said(v)));
            }
        }
        self.tell_count(now);
        self.dirty = true;
        if focusing {
            return;
        }
        if let Some(n) = v["more"].as_u64().filter(|n| *n > 0) {
            text += &format!(" (+{n})");
        }
        let icon = icon(&self.kit, v, 30.0 * self.place.k);
        let color = inbox::color(v);
        let mut t = Toast { note: Note::App, stays: true, label: text, value: "Open".into(), color, plain: icon.is_none(), ..Default::default() };
        self.scene.set_pic(icon);
        let words = self.kit.measure(&t.label, NOTE_TEXT);
        t.size = ((t.around(&self.kit) + words + 8.0).clamp(300.0, 600.0).round(), 52.0);
        let room = t.size.0 - t.around(&self.kit);
        self.note_h = ((self.kit.lines(&t.label, NOTE_TEXT, room) as f32 * NOTE_LINE).round() + 26.0).clamp(52.0, 200.0);
        let over = words - room;
        let secs = (over / 45.0).max(2.5);
        let long = over > 4.0;
        self.toast(now, t, (if long { READ_AFTER + secs + 2.0 } else { NOTE_FOR }.max(NOTE_FOR) * 1000.0) as u64);
        let long = long && self.scene.set_words(&self.kit, &self.facts.toast.label, self.place.k);
        self.reading = long.then_some(Reading { over, secs, run: 0.0, at: now });
        self.act = Some(Act::App(v["id"].as_u64().unwrap_or(0) as u32));
    }

    /// The notification under the cursor stands open, whole; otherwise a long one moves on.
    pub(super) fn read_note(&mut self, now: Instant) {
        // what came during a focus session is said at its end
        let focus = self.timer.focusing();
        let n = self.held_back + self.facts.lists.missed.len();
        if std::mem::replace(&mut self.focused, focus) && !focus && n > 0 {
            self.held_back = 0;
            let label = format!("{n} notification{} while you focused", if n > 1 { "s" } else { "" });
            self.toast(now, Toast { note: Note::App, stays: true, label, value: "Show".into(), plain: true, size: (440.0, 52.0), ..Default::default() }, 8000);
            (self.note_h, self.act) = (52.0, Some(Act::Missed));
        }
        if self.facts.toast.note != Note::App || self.mode != Mode::Toast {
            return;
        }
        // the mouse on it: it is being read
        if let (true, false, Some(Act::App(id))) = (self.hover, self.facts.toast.full, &self.act) {
            let id = *id;
            self.saw(now, &[id]);
        }
        let (Some(until), t) = (&mut self.toast_until, &mut self.facts.toast) else { return };
        if self.hover {
            *until = (*until).max(now + Duration::from_millis(1500));
        }
        if t.full != self.hover {
            (t.full, t.size.1, self.dirty) = (self.hover, if self.hover { self.note_h } else { 52.0 }, true);
        }
        if let Some(r) = &mut self.reading {
            let dt = (now - std::mem::replace(&mut r.at, now)).as_secs_f32();
            if !self.hover {
                r.run += dt;
            }
            let along = r.over * ((r.run - READ_AFTER) / r.secs).clamp(0.0, 1.0);
            // by whole pixels: the words are drawn once and only moved
            t.along = (along * self.place.k).round() / self.place.k;
            let moves = !self.hover && r.run >= READ_AFTER && r.run < READ_AFTER + r.secs;
            if std::mem::replace(&mut t.moves, moves) != moves {
                self.dirty = true;
            }
        }
    }

    /// When a long notification starts to move.
    pub(super) fn next_read(&self, now: Instant) -> Option<Instant> {
        let r = self.reading.as_ref().filter(|r| self.mode == Mode::Toast && !self.hover && r.run < READ_AFTER)?;
        Some(now + Duration::from_secs_f32(READ_AFTER - r.run))
    }

    pub(super) fn act(&mut self, now: Instant, a: Act) {
        match a {
            Act::Link(url) => self.open_link(&url),
            Act::Copy(text) => {
                if self.put_copy(&text) {
                    self.toast(now, Toast { note: Note::Done, label: "Copied".into(), value: text, ..Default::default() }, 1400);
                }
            }
            Act::Phone(l) if l.len() > 1 => {
                if self.trial.hidden {
                    self.sent.push("open the folder".into());
                } else {
                    nova_services::shell::open_or_reveal(&l[0].0.to_string_lossy(), true);
                }
            }
            Act::Phone(l) => {
                if let Some((f, _)) = l.into_iter().next() {
                    self.act(now, Act::Video(f));
                }
            }
            Act::Video(f) => {
                if self.trial.hidden {
                    self.sent.push("open the video".into());
                    return;
                }
                unsafe {
                    windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), &windows::core::HSTRING::from(f.as_path()), None, None, SW_SHOWNORMAL);
                }
            }
            Act::App(id) => {
                self.saw(now, &self.count.beside(id));
                self.dirty = true;
                if self.trial.hidden {
                    self.sent.push(format!("open the app of {id}"));
                }
                if let Some(n) = &self.notes {
                    n.open(id);
                }
            }
            Act::Missed => {
                self.pinned = true;
                self.select(now, if self.facts.inbox.is_some() { ALERTS } else { 6 });
            }
        }
    }

    /// nova-app's bus.rs open_web_link: only a plain web address is opened.
    fn open_link(&mut self, url: &str) {
        let l = url.to_ascii_lowercase();
        let host = l.strip_prefix("https://").or_else(|| l.strip_prefix("http://")).unwrap_or("").split(['/', '?', '#']).next().unwrap_or("");
        if host.is_empty() || host.contains('@') || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return;
        }
        if self.trial.hidden {
            self.sent.push(format!("open {url}"));
            return;
        }
        unsafe {
            windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), &windows::core::HSTRING::from(url), None, None, SW_SHOWNORMAL);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_meeting_is_said_three_times() {
        let list = json!({ "events": [{ "id": "a", "title": "Review", "start": 3600e3, "end": 5400e3, "link": null }] });
        let mut m = Meetings::new(&list, &mut Meetings::default());
        let mut said = vec![];
        for s in 0..5400 {
            // the calendar is read again in between: nothing is said twice
            if s % 300 == 0 {
                m = Meetings::new(&list, &mut m);
            }
            said.extend(m.due(s as f64 * 1000.0).map(|(_, min)| (s, min)));
        }
        assert_eq!(said, [(3000, 10), (3540, 1), (3600, 0)]);
    }

    #[test]
    fn words_and_pictures() {
        assert_eq!([5, 150, 5400].map(|s| ago(Duration::from_secs(s))), ["after a few seconds", "after 3 min", "after 1 h 30 min"]);
        assert_eq!((language(0x0c01).1.as_str(), language(0x0409).0.as_str(), language(0x0415).1.as_str()), ("ع", "English", "PL"));
        assert!(language(0x0415).0.starts_with("Polski") && !language(0x0411).0.contains("0x"));
        // left half blue, right half see-through red: made smaller, and a wide one cut to its middle
        let px: Vec<u8> = (0..8 * 4).flat_map(|i| if i % 8 < 4 { [255, 0, 0, 255] } else { [0, 0, 255, 0] }).collect();
        let p = small((8, 4, px.clone()), 2, 9);
        assert_eq!((p.w, p.h, &p.px[..4], &p.px[12..16]), (4, 2, &[255u8, 0, 0, 255][..], &[0u8, 0, 0, 0][..]));
        assert_eq!(small((8, 4, px), 2, 2).px[..8], [255, 0, 0, 255, 0, 0, 0, 0]);
    }
}
