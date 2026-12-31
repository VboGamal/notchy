// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The Timer tab's own state: the timer, focus and its breaks, and the days counted down to.
//! The rules are the page's (renderer.js, views/timer-plus.js, views/countdown.js).
use std::{path::Path, time::{Duration, Instant}};

use serde_json::{json, Value};

use crate::{leveldb, lists::Field};

const STEP: f32 = 5.0; // minutes a press of - and +
const MAX: f32 = 180.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Focus,
    Break,
}

/// How a timer ended: after focus the break has begun by itself, with these minutes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Done {
    Focus(f32),
    Break,
    Plain,
}

/// Focus, break and long break, in minutes.
pub type Lengths = [f32; 3];

#[derive(Default)]
pub struct Timer {
    /// seconds
    pub total: f32,
    rem: f32,
    pub end: Option<Instant>,
    pub phase: Option<Phase>,
    /// focus rounds done
    pub round: u32,
}

impl Timer {
    pub fn left(&self, now: Instant) -> f32 {
        self.end.map_or(self.rem, |e| e.saturating_duration_since(now).as_secs_f32())
    }
    pub fn active(&self) -> bool {
        self.end.is_some() || self.rem > 0.0
    }
    pub fn focusing(&self) -> bool {
        self.phase == Some(Phase::Focus) && self.active()
    }
    pub fn set(&mut self, min: f32, phase: Option<Phase>) {
        *self = Timer { total: min * 60.0, rem: min * 60.0, end: None, phase, round: self.round };
    }
    fn go(&mut self, now: Instant) {
        self.end = Some(now + Duration::from_secs_f32(self.rem));
    }
    pub fn begin(&mut self, now: Instant, phase: Phase, len: Lengths) {
        let min = match phase {
            Phase::Focus => len[0],
            Phase::Break if self.round % 4 == 0 => len[2],
            Phase::Break => len[1],
        };
        self.set(min, Some(phase));
        self.go(now);
    }
    /// The Focus button: nothing while a phase is on.
    pub fn focus(&mut self, now: Instant, len: Lengths) {
        if self.phase.is_none() {
            self.round = 0;
            self.begin(now, Phase::Focus, len);
        }
    }
    pub fn toggle(&mut self, now: Instant) {
        if self.total == 0.0 {
            self.set(5.0, None);
        }
        if self.end.is_some() {
            (self.rem, self.end) = (self.left(now), None);
        } else {
            self.go(now);
        }
    }
    pub fn step(&mut self, now: Instant, up: bool) {
        let by = if up { STEP } else { -STEP };
        if self.end.is_some() {
            self.rem = (self.left(now) + by * 60.0).clamp(60.0, MAX * 60.0);
            self.total = self.total.max(self.rem);
            self.go(now);
            return;
        }
        // from a length off the steps, the next step up or down
        let at = (self.total / 60.0).round() / STEP;
        self.set(((if up { at.floor() } else { at.ceil() }) * STEP + by).clamp(1.0, MAX), self.phase);
    }
    pub fn tick(&mut self, now: Instant, len: Lengths) -> Option<Done> {
        self.end.filter(|e| now >= *e)?;
        match self.phase {
            Some(Phase::Focus) => {
                self.round += 1;
                self.begin(now, Phase::Break, len);
                Some(Done::Focus(self.total / 60.0))
            }
            Some(Phase::Break) => {
                self.set(len[0], None);
                Some(Done::Break)
            }
            None => {
                *self = Timer { round: self.round, ..Default::default() };
                Some(Done::Plain)
            }
        }
    }
}

/// What the tab and the notch show of it.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct View {
    pub total: f32,
    pub left: f32,
    /// how much of the ring is drawn, 0..1
    pub part: f32,
    pub running: bool,
    pub phase: Option<Phase>,
    pub round: u32,
    /// the notch shows the timer, not the song
    pub notch: bool,
    /// a song plays meanwhile: its wave is beside the time
    pub wave: bool,
    pub chips: Vec<Chip>,
    /// the first day in sight
    pub scroll: usize,
    pub form: Form,
}

/// The new day's form. What was written stays if the island closes before Add.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Form {
    pub open: bool,
    pub name: Field,
    /// month, day, year; 0: not yet
    pub date: [u32; 3],
    /// where the keys go: 0 the name, 1 to 3 a part of the date
    pub at: usize,
    /// digits typed into that part
    pub typed: u32,
}
const MOST: [u32; 3] = [12, 31, 9999];
impl Form {
    pub fn go(&mut self, at: usize) {
        (self.at, self.typed) = (at.min(3), 0);
    }
    /// A digit into the date, as the browser's own field takes it: a full part passes the keys on.
    pub fn digit(&mut self, d: u32) {
        let (i, more) = (self.at - 1, self.date[self.at - 1] * 10 + d);
        self.date[i] = if self.typed == 0 || more > MOST[i] { d } else { more };
        self.typed += 1;
        if i < 2 && (self.typed == 2 || self.date[i] * 10 > MOST[i]) {
            self.go(self.at + 1);
        }
    }
    /// The arrow keys: an empty part starts at its first, or at this year.
    pub fn step(&mut self, up: bool, year: u32) {
        let (v, most) = (&mut self.date[self.at - 1], MOST[self.at - 1]);
        *v = match (*v, up) {
            (0, _) if self.at == 3 => year,
            (0, false) => most,
            (v, true) => v % most + 1,
            (v, false) => if v == 1 { most } else { v - 1 },
        };
        self.typed = 0;
    }
    pub fn clear(&mut self) {
        (self.date[self.at - 1], self.typed) = (0, 0);
    }
    pub fn parts(&self) -> [String; 3] {
        let [m, d, y] = self.date;
        [if m > 0 { format!("{m:02}") } else { "mm".into() }, if d > 0 { format!("{d:02}") } else { "dd".into() }, if y > 0 { format!("{y:04}") } else { "yyyy".into() }]
    }
    /// The day, once it has a name and a real date.
    pub fn day(&self) -> Option<Day> {
        let ([m, d, y], name) = (self.date, self.name.text.trim());
        let (next, last) = if m == 12 { (1, y + 1) } else { (m + 1, y) };
        let real = m > 0 && d > 0 && y > 0 && d as i64 <= days(last as i64, next as i64, 1) - days(y as i64, m as i64, 1);
        (real && !name.is_empty()).then(|| (name.into(), format!("{y:04}-{m:02}-{d:02}")))
    }
}

/// A day counted down to; `own`: which of the user's own (Ramadan is there by itself).
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Chip {
    pub name: String,
    pub before: &'static str,
    pub big: String,
    pub after: &'static str,
    pub own: Option<usize>,
}

/// name, "YYYY-MM-DD"
pub type Day = (String, String);

// the first day of Ramadan, by the astronomical calendar (a local moon sighting can move it a day)
// shortcut: dates written out until 1452 AH (2030), add more then
const RAMADAN: [&str; 5] = ["2027-02-08", "2028-01-28", "2029-01-16", "2030-01-05", "2030-12-26"];

/// Days since 1970-01-01 (H. Hinnant's algorithm).
pub fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = y - (m <= 2) as i64;
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}

fn parse(date: &str) -> Option<i64> {
    let p: Vec<i64> = date.split('-').map(|v| v.parse().ok()).collect::<Option<_>>()?;
    matches!(p[..], [_, 1..=12, 1..=31]).then(|| days(p[0], p[1], p[2]))
}

pub fn chips(mine: &[Day], today: i64) -> Vec<Chip> {
    let to = |d: &str| parse(d).map(|d| d - today);
    // during Ramadan it stays, as "Day n"
    let ramadan = RAMADAN.iter().find_map(|d| to(d).filter(|n| *n >= -29)).map(|n| ("Ramadan", n, None));
    let own = mine.iter().enumerate().filter_map(|(i, (name, d))| Some((name.as_str(), to(d)?, Some(i))));
    ramadan.into_iter().chain(own).map(|(name, n, own)| {
        let (before, big, after) = match n {
            2.. => ("", n.to_string(), " days"),
            1 => ("", "Tomorrow".into(), ""),
            0 => ("", "Today".into(), ""),
            _ if own.is_none() => ("Day ", (1 - n).to_string(), ""),
            _ => ("", (-n).to_string(), " days ago"),
        };
        Chip { name: name.into(), before, big, after, own }
    }).collect()
}

fn list(v: &[u8]) -> Option<Vec<Day>> {
    let v: Value = serde_json::from_slice(v).ok()?;
    let mut l: Vec<Day> = v.as_array()?.iter().filter_map(|c| Some((c["name"].as_str()?.into(), c["date"].as_str()?.into()))).collect();
    l.sort_by(|a, b| a.1.cmp(&b.1));
    Some(l)
}

pub fn save(dir: &Path, mine: &[Day]) {
    let v: Vec<Value> = mine.iter().map(|(name, date)| json!({ "name": name, "date": date })).collect();
    // whole or not at all, if the power goes
    let _ = nova_core::settings::Store::new(dir.into()).save("countdowns.json", &Value::from(v));
}

/// The user's own days; until this app has a list, the current Notchy's (only read).
pub fn load(dir: &Path) -> Vec<Day> {
    if let Ok(b) = std::fs::read(dir.join("countdowns.json")) {
        return list(&b).unwrap_or_default();
    }
    let found = theirs("my-countdowns").and_then(|t| list(t.as_bytes())).unwrap_or_default();
    if !found.is_empty() {
        save(dir, &found);
    }
    found
}

/// Its page keeps them in the browser's storage, a LevelDB: the last value written is in the log, or
/// packed away in a table since.
pub fn theirs(key: &str) -> Option<String> {
    let dir = Path::new(&std::env::var_os("LOCALAPPDATA")?).join(r"notchy\EBWebView\EBWebView\Default\Local Storage\leveldb");
    let files: Vec<_> = std::fs::read_dir(dir).ok()?.flatten().map(|f| f.path()).collect();
    let of = |kind: &'static str| files.iter().filter(move |p| p.extension().is_some_and(|e| e == kind));
    let log = of("log").max().and_then(|p| from_log(&std::fs::read(p).ok()?, key));
    log.or_else(|| {
        let (_, v) = of("ldb").filter_map(|p| leveldb::find(&std::fs::read(p).ok()?, key)).max_by_key(|f| f.0)?;
        text(&v)
    })
}

/// How a text is written: 1 Latin-1, 0 UTF-16, then its letters.
fn text(v: &[u8]) -> Option<String> {
    let (kind, t) = v.split_first()?;
    Some(if *kind == 1 { t.iter().map(|c| *c as char).collect() } else { String::from_utf16_lossy(&t.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) })
}

fn from_log(b: &[u8], key: &str) -> Option<String> {
    let mut rest = &b[b.windows(key.len()).rposition(|w| w == key.as_bytes())? + key.len()..];
    // the length, 7 bits a byte, then the text
    let (mut len, mut shift) = (0usize, 0);
    while shift < 28 {
        let c = *rest.first()?;
        rest = &rest[1..];
        len |= ((c & 127) as usize) << shift;
        shift += 7;
        if c < 128 {
            break;
        }
    }
    text(rest.get(..len)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    const LEN: Lengths = [25.0, 5.0, 15.0];
    fn s(v: f32) -> Duration {
        Duration::from_secs_f32(v)
    }

    #[test]
    fn steps_and_pause() {
        let (mut t, now) = (Timer::default(), Instant::now());
        t.step(now, true);
        assert_eq!(t.total, 300.0);
        t.step(now, false);
        assert_eq!(t.total, 60.0); // a minute at least
        t.step(now, true);
        assert_eq!(t.total, 300.0); // from 1, the next step
        t.toggle(now);
        t.step(now + s(200.0), false);
        assert_eq!(t.left(now + s(200.0)).round(), 60.0);
        t.step(now + s(200.0), true);
        assert_eq!((t.left(now + s(200.0)).round(), t.total.round()), (360.0, 360.0));
        t.toggle(now + s(210.0));
        assert_eq!((t.left(now + s(900.0)).round(), t.active()), (350.0, true));
        for _ in 0..50 {
            t.step(now, true);
        }
        assert_eq!(t.total, 180.0 * 60.0);
        t = Timer::default();
        t.toggle(now);
        assert_eq!((t.total, t.tick(now + s(299.0), LEN), t.tick(now + s(300.1), LEN), t.active()), (300.0, None, Some(Done::Plain), false));
    }

    #[test]
    fn focus_and_breaks() {
        let (mut t, mut now) = (Timer::default(), Instant::now());
        t.focus(now, LEN);
        for round in 1..=4 {
            now += s(25.0 * 60.0 + 0.1);
            let brk = if round == 4 { 15.0 } else { 5.0 };
            assert_eq!((t.tick(now, LEN), t.round, t.phase), (Some(Done::Focus(brk)), round, Some(Phase::Break)));
            now += s(brk * 60.0 + 0.1);
            assert_eq!((t.tick(now, LEN), t.phase, t.end, t.total), (Some(Done::Break), None, None, 1500.0));
            t.begin(now, Phase::Focus, LEN);
            assert!(t.focusing());
        }
    }

    #[test]
    fn days_like_the_page() {
        assert_eq!((days(1970, 1, 1), days(2027, 1, 2) - days(2027, 1, 1), days(2028, 3, 1) - days(2028, 2, 28)), (0, 1, 2));
        let mine = vec![("a".into(), "2027-02-07".into()), ("b".into(), "2027-02-11".into()), ("bad".into(), "x".into())];
        let show = |today| chips(&mine, today).iter().map(|c| format!("{} {}{}{}", c.name, c.before, c.big, c.after)).collect::<Vec<_>>().join(", ");
        assert_eq!(show(days(2027, 2, 6)), "Ramadan 2 days, a Tomorrow, b 5 days");
        assert_eq!(show(days(2027, 2, 10)), "Ramadan Day 3, a 3 days ago, b Tomorrow");
        assert_eq!(chips(&[], days(2027, 3, 11))[0].big, "323"); // the 31st day: the next one
    }

    #[test]
    fn a_new_day() {
        let mut f = Form { name: Field { text: " Exam ".into(), ..Default::default() }, ..Default::default() };
        f.go(1);
        for d in [2, 2, 9, 2, 0, 2, 7] {
            f.digit(d); // 2 is a whole month, 29 a whole day
        }
        assert_eq!((f.parts().join("/").as_str(), f.at, f.day()), ("02/29/2027", 3, None));
        f.step(true, 2026);
        assert_eq!(f.day(), Some(("Exam".into(), "2028-02-29".into())));
        f.go(1);
        f.digit(1);
        f.digit(2);
        assert_eq!((f.date[0], f.at), (12, 2));
        f.clear();
        assert_eq!((f.parts()[1].as_str(), f.day()), ("dd", None));
        f.step(false, 2026);
        assert_eq!(f.day(), Some(("Exam".into(), "2028-12-31".into())));
        f.go(1);
        f.step(true, 2026);
        assert_eq!(f.date[0], 1);
    }

    #[test]
    fn the_current_notchys_list() {
        let days = |b: &[u8]| from_log(b, "my-countdowns").and_then(|t| list(t.as_bytes()));
        let v = r#"[{"name":"b","date":"2027-02-02"},{"name":"a","date":"2027-01-01"}]"#;
        let mut b = b"my-countdowns\x03\x01[]_my-countdowns".to_vec();
        b.extend([(v.len() + 1) as u8, 1]);
        b.extend(v.bytes());
        b.extend(b"more");
        assert_eq!(days(&b).unwrap(), [("a".into(), "2027-01-01".into()), ("b".into(), "2027-02-02".into())]);
        let v = "[{\"name\":\"امتحان\",\"date\":\"2027-01-01\"}]";
        let w: Vec<u8> = v.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let mut b = b"my-countdowns".to_vec();
        b.extend([(w.len() + 1) as u8, 0]);
        b.extend(w);
        assert_eq!(days(&b).unwrap()[0].0, "امتحان");
        assert_eq!(days(b"my-countdowns\xff"), None);
    }
}
