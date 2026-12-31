// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The prayer times, what the tab shows of them, and when to call (views/prayer.js). The maths, the
//! time zones and the Hijri date are the app's own (nova-prayer).
use std::path::Path;

use nova_prayer::{calc_day, day_in, local_to_utc, next_day, Settings};
use serde_json::Value;

const KEYS: [&str; 7] = ["imsak", "fajr", "sunrise", "dhuhr", "asr", "maghrib", "isha"];
const NAMES: [&str; 7] = ["الإمساك", "الفجر", "الشروق", "الظهر", "العصر", "المغرب", "العشاء"];
const PRAYERS: [usize; 5] = [1, 3, 4, 5, 6];
const SOON: f64 = 10.0 * 60e3;

struct Day {
    /// the real moments, ms since 1970; imsak can be missing
    at: [Option<f64>; 7],
    hijri: String,
    ramadan: bool,
    method: String,
}

/// Settings' "Time format": 24 hours
pub static H24: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// "5:16 PM", or "17:16"
pub fn hour(h: u32, m: u32) -> String {
    if H24.load(std::sync::atomic::Ordering::Relaxed) {
        return format!("{h:02}:{m:02}");
    }
    format!("{}:{m:02} {}", (h + 11) % 12 + 1, if h < 12 { "AM" } else { "PM" })
}

/// Today and tomorrow where the place is.
pub struct Prayer {
    zone: String,
    city: String,
    today: Day,
    tomorrow: Day,
    /// when today begins and ends
    span: (f64, f64),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Past,
    Next,
    Later,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Row {
    pub name: String,
    pub iftar: bool,
    pub time: String,
    pub state: State,
}

/// The tab's words.
#[derive(Clone, PartialEq, Debug)]
pub struct View {
    pub name: &'static str,
    pub left: String,
    pub at: String,
    pub hijri: String,
    pub ramadan: Option<String>,
    pub rows: Vec<Row>,
    pub foot: String,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Call {
    Now(&'static str, String),
    Soon(&'static str, String),
}

impl Prayer {
    /// The city picked in Settings, or the place last found (nova-services system.rs keeps both).
    pub fn load(dir: &Path, now: f64, asr_hanafi: bool, hijri_adjust: i64) -> Option<Prayer> {
        let read = |n: &str| serde_json::from_slice::<Value>(&std::fs::read(dir.join(n)).ok()?).ok().filter(|v| v["lat"].is_number() && v["lon"].is_number());
        let picked = read("location.json");
        let (country, city) = if picked.is_some() { ("countryCode", "name") } else { ("country", "city") };
        let l = picked.or_else(|| read("location-cache.json"))?;
        let word = |k: &str| l[k].as_str().unwrap_or("");
        let city = format!("{}{}", word(city), if l["approx"] == true { " (approx.)" } else { "" });
        Prayer::new(now, word(country), l["lat"].as_f64()?, l["lon"].as_f64()?, word("timezone"), city, &Settings { asr_hanafi, hijri_adjust })
    }

    fn new(now: f64, country: &str, lat: f64, lon: f64, tz: &str, city: String, s: &Settings) -> Option<Prayer> {
        let zone = if tz.is_empty() { nova_prayer::icu::default_zone() } else { tz.to_string() };
        let (d1, d2) = { let d = day_in(&zone, now)?; (d, next_day(d)) };
        let start = |d: nova_prayer::Day| nova_prayer::days_from_civil(d.y as i64, d.m as i64, d.d as i64) as f64 * 86_400e3;
        let day = |d: nova_prayer::Day| -> Option<Day> {
            let v = calc_day(d, country, lat, lon, tz, &zone, s).ok()?;
            let at = KEYS.map(|k| {
                let (h, m) = v["times"][k].as_str()?.split_once(':')?;
                local_to_utc(&zone, start(d) + (h.parse::<f64>().ok()? * 60.0 + m.parse::<f64>().ok()?) * 60e3)
            });
            PRAYERS.iter().chain(&[2]).all(|i| at[*i].is_some()).then_some(Day { at, hijri: v["hijri"].as_str().unwrap_or("").into(), ramadan: v["hijriMonth"] == 9, method: v["method"].as_str().unwrap_or("").into() })
        };
        let span = (local_to_utc(&zone, start(d1))?, local_to_utc(&zone, start(d2))?);
        Some(Prayer { today: day(d1)?, tomorrow: day(d2)?, zone, city, span })
    }

    /// Whether it is still the day these times are for.
    pub fn holds(&self, now: f64) -> bool {
        now >= self.span.0 && now < self.span.1
    }

    /// "5:16 AM", the place's own time
    fn clock(&self, ms: f64) -> String {
        nova_prayer::wall(&self.zone, ms).map_or(String::new(), |f| hour(f.hour as u32, f.minute as u32))
    }

    pub fn view(&self, now: f64, ramadan_on: bool) -> View {
        let d = &self.today;
        let later = PRAYERS.iter().find(|i| d.at[**i].unwrap() > now).copied();
        let (next, when) = later.map_or((1, self.tomorrow.at[1].unwrap()), |i| (i, d.at[i].unwrap()));
        let shown = KEYS.iter().enumerate().filter(|(i, _)| *i > 0 || d.ramadan);
        let rows = shown.filter_map(|(i, _)| {
            let t = d.at[i]?;
            let state = if later == Some(i) { State::Next } else if t <= now { State::Past } else { State::Later };
            Some(Row { name: NAMES[i].into(), iftar: i == 5 && d.ramadan, time: self.clock(t), state })
        });
        // until maghrib count down to iftar, after it to the next imsak
        let ramadan = (d.ramadan && ramadan_on).then(|| {
            let (imsak, iftar) = (d.at[0]?, d.at[5]?);
            let (label, target) = if now >= imsak && now < iftar { ("الإفطار", iftar) } else { ("الإمساك", if now < imsak { imsak } else { self.tomorrow.at[0]? }) };
            Some(format!("رمضان كريم · {label} \u{2066}{}\u{2069} · بعد \u{2066}{}\u{2069}", self.clock(target), left(target - now)))
        });
        View {
            name: NAMES[next],
            left: left(when - now),
            at: format!("{} {}", if later.is_some() { "اليوم" } else { "غدًا" }, self.clock(when)),
            hijri: d.hijri.clone(),
            ramadan: ramadan.flatten(),
            rows: rows.collect(),
            foot: [self.city.as_str(), &d.method].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "),
        }
    }

    /// The call due since `last` looked: a prayer's time (within its first minute), or ten minutes before.
    pub fn call(&self, last: f64, now: f64) -> Option<Call> {
        PRAYERS.iter().find_map(|i| {
            let t = self.today.at[*i].unwrap();
            let due = |at: f64| last < at && now >= at && now - at < 60e3;
            if due(t) { Some(Call::Now(NAMES[*i], self.clock(t))) } else { due(t - SOON).then(|| Call::Soon(NAMES[*i], self.clock(t))) }
        })
    }
}

/// h:mm:ss, or m:ss under an hour
/// "7:35:53" as "7:36", under an hour "36m" (views/prayer.js shortLeft).
pub fn short(left: &str) -> String {
    let s = left.split(':').fold(0, |n, p| n * 60 + p.parse::<u32>().unwrap_or(0));
    let m = s.div_ceil(60);
    if m >= 60 { format!("{}:{:02}", m / 60, m % 60) } else { format!("{m}m") }
}

fn left(ms: f64) -> String {
    let s = (ms / 1000.0).floor().max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// The alert's soft descending bell.
pub fn chime() {
    play(&[(0.0, 784.0), (0.35, 659.0), (0.7, 523.0)], 0.18, 0.03, 1.4);
}

/// Sines that each fade out, (start, pitch) (renderer.js playTones).
pub fn play(notes: &'static [(f32, f32)], peak: f32, attack: f32, decay: f32) {
    std::thread::spawn(move || {
        use windows::Win32::Media::Audio::*;
        const RATE: f32 = 44100.0;
        let tone = |t: f32, f: f32| {
            let ramp = |a: f32, b: f32, k: f32| a * (b / a).powf(k);
            let g = if t < 0.0 || t > decay { 0.0 } else if t < attack { ramp(0.0001, peak, t / attack) } else { ramp(peak, 0.0001, (t - attack) / (decay - attack)) };
            g * (std::f32::consts::TAU * f * t).sin()
        };
        let last = notes.last().map_or(0.0, |n| n.0);
        let pcm: Vec<u8> = (0..((last + decay + 0.05) * RATE) as u32)
            .flat_map(|i| {
                let t = i as f32 / RATE;
                (notes.iter().map(|(at, f)| tone(t - at, *f)).sum::<f32>() * 32767.0).to_le_bytes_i16()
            })
            .collect();
        let mut wav = Vec::with_capacity(44 + pcm.len());
        wav.extend(b"RIFF");
        wav.extend((36 + pcm.len() as u32).to_le_bytes());
        wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        wav.extend((RATE as u32).to_le_bytes());
        wav.extend((RATE as u32 * 2).to_le_bytes());
        wav.extend(b"\x02\0\x10\0data");
        wav.extend((pcm.len() as u32).to_le_bytes());
        wav.extend(pcm);
        // it plays from this memory, so it is waited for here
        let _ = unsafe { PlaySoundW(windows::core::PCWSTR(wav.as_ptr() as *const u16), None, SND_MEMORY | SND_SYNC | SND_NODEFAULT) };
    });
}

trait Sample {
    fn to_le_bytes_i16(self) -> [u8; 2];
}
impl Sample for f32 {
    fn to_le_bytes_i16(self) -> [u8; 2] {
        (self as i16).to_le_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cairo(y: i64, m: i64, d: i64, h: f64) -> (Prayer, f64) {
        let now = local_to_utc("Africa/Cairo", nova_prayer::days_from_civil(y, m, d) as f64 * 86_400e3 + h * 3600e3).unwrap();
        (Prayer::new(now, "EG", 30.01, 31.21, "Africa/Cairo", "Giza".into(), &Settings { asr_hanafi: false, hijri_adjust: 0 }).unwrap(), now)
    }

    #[test]
    fn the_day_goes_round() {
        let (p, noon) = cairo(2026, 12, 23, 13.0);
        let v = p.view(noon, true);
        assert_eq!((v.name, v.rows.len(), v.ramadan.is_none()), ("العصر", 6, true));
        assert_eq!(v.rows.iter().map(|r| r.state).collect::<Vec<_>>(), [State::Past, State::Past, State::Past, State::Next, State::Later, State::Later]);
        // after isha: tomorrow's fajr, and nothing marked in today's list
        let night = p.view(noon + 9.0 * 3600e3, true);
        assert!(night.name == "الفجر" && night.at.starts_with("غدًا") && night.rows.iter().all(|r| r.state == State::Past), "{night:?}");
        assert!(p.holds(noon) && !p.holds(noon + 12.0 * 3600e3) && !p.holds(noon - 14.0 * 3600e3));
    }

    #[test]
    fn calls_once_each() {
        let (p, _) = cairo(2026, 12, 23, 13.0);
        // the whole day, second by second
        let calls: Vec<Call> = (1..86_400).filter_map(|s| p.call(p.span.0 + (s - 1) as f64 * 1000.0, p.span.0 + s as f64 * 1000.0)).collect();
        assert_eq!(calls.len(), 10);
        assert!(matches!(&calls[0], Call::Soon("الفجر", _)) && matches!(&calls[9], Call::Now("العشاء", _)), "{calls:?}");
        // the computer slept through it: an old call is not made up for
        let t = p.today.at[3].unwrap();
        assert_eq!(p.call(t - 5e3, t + 61e3), None);
    }

    #[test]
    fn ramadan_counts_to_iftar_then_imsak() {
        let (p, now) = cairo(2027, 2, 15, 13.0);
        let (day, night) = (p.view(now, true), p.view(now + 8.0 * 3600e3, true));
        assert_eq!((day.rows.len(), day.rows[0].name.as_str(), day.rows[5].iftar), (7, "الإمساك", true));
        assert!(day.ramadan.unwrap().contains("الإفطار") && night.ramadan.unwrap().contains("الإمساك"));
        assert_eq!(["7:35:53", "59:01", "35:00"].map(short), ["7:36", "1:00", "35m"]);
        assert_eq!(left(3_725_000.0) + " " + &left(65_999.0), "1:02:05 1:05");
    }
}
