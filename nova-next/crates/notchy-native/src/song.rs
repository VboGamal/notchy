// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The song playing: what nova-sys says about it, as the page reads it (renderer.js onMedia,
//! views/lyrics.js).
use std::time::Instant;

use serde_json::Value;

#[derive(Clone, Default)]
pub struct Song {
    pub has: bool,
    pub title: String,
    /// the artist, or the album or the app's name when it has none
    pub artist: String,
    /// the artist as the player gave it (the lyrics are looked up with it)
    pub by: String,
    pub app: String,
    pub playing: bool,
    pub pos: f32,
    pub dur: f32,
    /// its player is the window in front: the closed notch doesn't repeat it
    pub front: bool,
}

const BROWSERS: [&str; 6] = ["chrome", "msedge", "firefox", "brave", "opera", "vivaldi"];
const APPS: [(&str, &str); 13] = [
    ("spotify", "Spotify"),
    ("chrome", "Chrome"),
    ("msedge", "Edge"),
    ("firefox", "Firefox"),
    ("opera", "Opera"),
    ("vlc", "VLC"),
    ("zunemusic", "Media Player"),
    ("microsoftmediaplayer", "Media Player"),
    ("applemusic", "Apple Music"),
    ("brave", "Brave"),
    ("telegram", "Telegram"),
    ("whatsapp", "WhatsApp"),
    ("youtube", "YouTube"),
];

pub fn app_name(id: &str) -> String {
    let raw = id.rsplit('!').next().unwrap_or("").rsplit('\\').next().unwrap_or("");
    let raw = if raw.to_ascii_lowercase().ends_with(".exe") { &raw[..raw.len() - 4] } else { raw };
    let key: String = raw.to_lowercase().chars().filter(char::is_ascii_lowercase).collect();
    APPS.iter().find(|(k, _)| key.contains(k)).map_or_else(|| raw.rsplit('.').next().unwrap_or("").to_string(), |(_, n)| n.to_string())
}

fn norm(s: &str) -> String {
    s.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Song {
    pub fn from(m: &Value) -> Song {
        let s = |k: &str| m[k].as_str().unwrap_or("").to_string();
        let n = |k: &str| m[k].as_f64().unwrap_or(0.0) as f32;
        let (title, app) = (s("title"), s("app"));
        let has = m["has"] == true;
        let (front_app, id) = (s("fgProc").to_lowercase(), app.to_lowercase());
        let same = has && !front_app.is_empty() && (id.contains(&front_app) || (front_app == "firefox" && id == "308046b0af4a39cb"));
        let front = same
            && (!BROWSERS.contains(&front_app.as_str()) || {
                let shown = norm(&s("fgTitle"));
                (!title.is_empty() && shown.contains(&norm(&title))) || shown.contains("youtube")
            });
        let artist = [s("artist"), s("album"), app_name(&app)].into_iter().find(|x| !x.is_empty()).unwrap_or_default();
        Song { has, title, artist, by: s("artist"), playing: m["playing"] == true, pos: n("pos"), dur: n("dur"), front, app }
    }

    pub fn key(&self) -> String {
        if self.has { format!("{}|{}|{}", self.title, self.artist, self.app) } else { String::new() }
    }
    /// "Pop out" is there for a video in a browser (not Firefox).
    pub fn in_browser(&self) -> bool {
        let a = self.app.to_lowercase();
        self.has && !a.contains("firefox") && BROWSERS.iter().any(|b| a.contains(b))
    }
    /// Where the song is now, `at` being when `pos` was read.
    pub fn now(&self, at: Instant) -> f32 {
        (self.pos + if self.playing { at.elapsed().as_secs_f32() } else { 0.0 }).min(self.dur)
    }
}

pub fn unbase64(s: &str) -> Vec<u8> {
    let (mut out, mut acc, mut bits) = (Vec::with_capacity(s.len() * 3 / 4), 0u32, 0);
    for b in s.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        acc = acc << 6 | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

pub type Lines = Vec<(f32, String)>;

/// "[mm:ss.xx] text" lines; those without a time or text are dropped.
fn timed(lrc: &str) -> Lines {
    lrc.lines()
        .filter_map(|l| {
            let (t, text) = l.strip_prefix('[')?.split_once(']')?;
            let (m, s) = t.split_once(':')?;
            let text = text.trim();
            (!text.is_empty()).then_some((m.parse::<u32>().ok()? as f32 * 60.0 + s.parse::<f32>().ok()?, text.to_string()))
        })
        .collect()
}

/// A video's "Artist - Title (Official Audio) [4K] ft. X" to the song's title and artist.
fn clean(title: &str, artist: &str) -> (String, String) {
    let one = |s: &str| {
        let (mut out, mut depth) = (String::new(), 0);
        for c in s.chars() {
            match c {
                '(' | '[' => depth += 1,
                ')' | ']' if depth > 0 => depth -= 1,
                _ if depth == 0 => out.push(c),
                _ => {}
            }
        }
        // ASCII lower case keeps every byte in its place, so the cut falls where it was found
        let low = out.to_ascii_lowercase();
        if let Some(i) = [" ft ", " ft. ", " feat ", " feat. "].iter().filter_map(|k| low.find(k)).min() {
            out.truncate(i);
        }
        let t = out.trim();
        let t = t.strip_suffix("- Topic").or(t.strip_suffix("VEVO")).unwrap_or(t);
        t.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let (t, a) = (one(title), one(artist));
    match t.split_once(" - ") {
        Some((x, y)) if a.is_empty() || t.starts_with(&a) => (y.trim().into(), x.trim().into()),
        _ => (t, a),
    }
}

/// The song's lines with their times, from LRCLIB as in the app (router.rs lyrics-get): only its
/// title, artist and length leave the PC. Empty: none found.
pub fn lyrics(title: &str, artist: &str, dur: f32) -> Lines {
    if cfg!(feature = "store") {
        return Default::default();
    }
    use nova_core::http::{encode_component as enc, get_json};
    let (title, artist) = clean(title, artist);
    let synced = |v: &Value| v["syncedLyrics"].as_str().map(timed).filter(|l| !l.is_empty());
    let len = if dur > 0.0 { format!("&duration={}", dur.round()) } else { String::new() };
    let by_name = get_json(&format!("https://lrclib.net/api/get?track_name={}&artist_name={}{len}", enc(&title), enc(&artist)), 10_000).ok();
    if let Some(l) = by_name.as_ref().and_then(synced) {
        return l;
    }
    let found = get_json(&format!("https://lrclib.net/api/search?q={}", enc(&format!("{artist} {title}"))), 10_000).ok();
    found.as_ref().and_then(Value::as_array).and_then(|a| a.iter().find_map(synced)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn songs_as_the_page_reads_them() {
        let m = |app: &str, fg: &str, shown: &str| Song::from(&json!({ "has": true, "title": "Hello", "artist": "", "album": "", "app": app, "playing": true, "fgProc": fg, "fgTitle": shown }));
        assert!(m("Spotify.exe", "Spotify", "x").front && !m("Spotify.exe", "chrome", "x").front);
        assert!(m("Chrome", "chrome", "HELLO - page").front && !m("Chrome", "chrome", "Mail").front);
        let (c, s) = (m("Chrome", "", ""), m("Spotify.exe", "", ""));
        assert_eq!((c.artist.as_str(), c.in_browser(), s.in_browser()), ("Chrome", true, false));
    }

    #[test]
    fn lyrics_lines_and_names() {
        assert_eq!(timed("[00:01.50] hi\n[01:02] yo\n[01:05]\nnope"), vec![(1.5, "hi".to_string()), (62.0, "yo".to_string())]);
        assert_eq!(clean("The Weeknd - Blinding Lights (Official Audio)", ""), ("Blinding Lights".into(), "The Weeknd".into()));
        assert_eq!(clean("Song ft. Other", "X - Topic"), ("Song".into(), "X".into()));
        assert_eq!(unbase64("aGVsbG8="), b"hello");
    }
}
