//! Which parts of the island are on (features.js). Edited in the Settings window, applied live by the
//! island. Same keys, defaults, ranges and choices, in the same order, so features.json is the same file.
use serde_json::{json, Map, Value};

use crate::{json::js_round, settings::Store};

/// (key, default), in features.js order: the order features.json is written in.
pub fn defaults() -> Map<String, Value> {
    let list: &[(&str, Value)] = &[
        // expanded tabs
        ("tabMedia", json!(true)),
        ("tabApps", json!(true)),
        ("tabShelf", json!(true)),
        ("tabPrayer", json!(true)),
        ("tabTimer", json!(true)),
        ("tabSystem", json!(true)),
        // idle pill slides
        ("slideClock", json!(true)),
        ("slideStats", json!(true)),
        ("slidePrayer", json!(true)),
        ("slideNet", json!(false)), // (1.8.7) ↓ ↑ and the ping on the closed island
        // live activities
        ("mediaPill", json!(true)),
        ("mediaTitle", json!(true)),
        ("trackPeek", json!(true)),
        // notifications
        ("kbdToast", json!(true)),
        ("capsToast", json!(true)),
        ("hudVolume", json!(true)),
        ("hudBrightness", json!(true)),
        ("battery", json!(true)),
        ("prayerAlerts", json!(true)),
        ("updateCheck", json!(true)), // Notchy: ask GitHub once a day for a newer version
        ("aiStatus", json!(true)), // Notchy: what Claude Code is doing, on the closed notch
        ("gameStats", json!(true)), // Notchy: frames a second and temperatures over a full-screen game
        ("asrHanafi", json!(false)), // Asr by the Hanafi shadow rule
        ("adhanSound", json!(false)), // (1.8.7) the adhan plays with the prayer alert (off until turned on)
        ("hijriAdjust", json!(0)),   // days added to the Hijri date (local moon sighting)
        // IDM Nova
        ("downloads", json!(true)),
        ("dlToasts", json!(true)),
        ("folderDownloads", json!(true)), // browser downloads, seen in the download folders
        // window
        ("hideFullscreen", json!(true)),
        ("autoUpdate", json!(true)), // download new versions from GitHub and offer a restart on the island
        // take the right third of the browser's address bar (1.8.7: off Settings, and turned into
        // the thin line on load; the code stays until it's removed for good)
        ("addrIsland", json!(false)),
        ("browserLine", json!(true)),   // (1.8.7) a thin line over the browser's tabs (the default); off: stay in place
        ("taskbarStrip", json!(false)), // (1.8.7) the Nova strip on the taskbar (display only)
        // performance (the battery saver turns all three on while the battery is low)
        ("noBlur", json!(false)), // solid island, no screen capture at all
        ("noAnimations", json!(false)),
        ("glassFreeze", json!(false)), // capture the screen only while the island is open
        ("batterySaver", json!(false)),
        ("batterySaverAt", json!(20)), // percent
        ("news", json!(true)),         // plugins, updates and news from the Nova team (news.json on GitHub)
        ("theme", json!("liquid")),    // the island's look (themes.css; my version: Liquid)
        ("closedLook", json!("classic")), // Notchy: the look of the closed notch
        ("closedTheme", json!(false)), // Notchy: the closed notch wears the theme too (off: black under all of them)
        ("closedSong", json!("full")), // Notchy: a song on the closed notch
        ("openLook", json!("three")),  // Notchy: the open island is three pieces side by side, or one card
        ("lineAlways", json!(false)),  // Notchy: the closed notch is the thin line everywhere, not only over a browser
        ("browserSpot", json!("bottom")), // Notchy: where it goes from over a browser's tabs (browserLine)
        ("accent", json!("#7ef0c8")),  // Notchy: its colour, the brand's mint or the user's
        ("openSize", json!(100)),      // Notchy: how big the open island is, percent
        ("closedSize", json!(100)),    // Notchy: and the closed notch
        ("browserSize", json!(100)),   // Notchy: the closed notch over a browser
        ("browserOpenSize", json!(100)), // Notchy: and the open one there
        ("barClear", json!(false)),    // Notchy: the small bar over a browser lets the page through
        ("teamName", json!("slash")), // Notchy: the look of a team's short name, in the Store's package
        ("autoLocation", json!(true)), // Notchy: find the city from the internet address
        ("prefsLang", json!("en")),    // the Settings window in English or Arabic (1.8: "en" | "ar")
        ("clock24", json!(false)),     // times in 24 hours on the island and the widgets (1.8; off: 12 hours)
        // System tab
        ("clipboardHistory", json!(true)),
        // copied image / screenshot -> toast; on the Shelf by itself for a while, or "Add to Shelf"
        ("screenshotToast", json!(true)),
        ("shotAutoShelf", json!(true)),
        ("shotShelfMinutes", json!(20)),
        // mic / camera in use
        ("privacyDots", json!(true)),
        // other apps' notifications on the island (1.8; they hold messages, so off until asked)
        ("appNotify", json!(true)), // my version: on (Ahmad wants other apps' notifications on the island)
        // Notchy: how many are new, on the closed notch, and the tab that lists them
        ("notifyCount", json!(true)),
        ("notifyTab", json!(true)),
        // the bell on the open island: they wait in the list without an alert
        ("notifyMuted", json!(false)),
        // Apps tab: apps with a window open come first (1.8)
        ("appsRunningFirst", json!(true)),
        // companion
        ("netToasts", json!(true)),
        ("slowNetToast", json!(true)), // (1.8.7) "Internet is slow" when the ping stays over 200 ms for a minute
        ("welcomeBack", json!(true)),
        ("morningBrief", json!(true)),
        ("wellbeing", json!(true)),
        ("smartClipboard", json!(true)),
        ("novaEyes", json!(true)),
        ("novaPrayer", json!(true)), // Nova in her prayer cap at the adhan
        ("novaFocus", json!(true)),  // Nova with her headband at focus start / end
        ("water", json!(false)),     // the Drop reminds you to drink (off until turned on: 1.8.1)
        ("waterEvery", json!(60)),   // minutes at the computer between glasses
        ("waterGoal", json!(8)),     // glasses a day (~2 L)
        ("celebrate", json!(true)),
        // upcoming meetings (iCal link in calendar.json)
        ("meetings", json!(true)),
        // reminders: dhikr, du'a, Qur'an
        ("reminders", json!(true)),
        ("remindAyah", json!(true)),
        ("remindDhikr", json!(true)),
        ("remindDua", json!(true)),
        ("remindEvery", json!(5)), // minutes
        ("remindFor", json!(30)),  // seconds on screen
        // quiet hours for reminders (minutes after midnight; may wrap past midnight)
        ("quietHours", json!(false)),
        ("quietFrom", json!(23 * 60)),
        ("quietTo", json!(7 * 60)),
        // focus sessions (Pomodoro)
        ("focusMin", json!(25)),
        ("breakMin", json!(5)),
        ("longBreakMin", json!(15)),
    ];
    list.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
}

/// Number settings and their allowed range.
fn range(key: &str) -> Option<(f64, f64)> {
    Some(match key {
        "remindEvery" => (1.0, 240.0),
        "remindFor" => (5.0, 300.0),
        "quietFrom" | "quietTo" => (0.0, 1439.0),
        "openSize" | "closedSize" | "browserSize" | "browserOpenSize" => (70.0, 130.0),
        "focusMin" => (5.0, 180.0),
        "breakMin" => (1.0, 60.0),
        "longBreakMin" => (5.0, 60.0),
        "hijriAdjust" => (-2.0, 2.0),
        "waterEvery" => (15.0, 240.0),
        "waterGoal" => (4.0, 16.0),
        "shotShelfMinutes" => (5.0, 1440.0),
        "batterySaverAt" => (10.0, 100.0),
        _ => return None,
    })
}

/// Settings that are one of a fixed list.
/// The closed notch's looks (notchy-native closed.rs).
pub const CLOSED_LOOKS: &[&str] = &["classic", "eyes", "black", "ring", "cat", "sound", "match", "smoke", "colour"];
/// The looks of a team's short name (notchy-native names.rs).
pub const TEAM_NAMES: &[&str] = &["slash", "neon", "block", "liquid", "coin", "scarf"];
pub const THEMES: &[&str] = &["liquid", "original", "bakka", "outline", "midnight", "forest", "snow", "cat", "galaxy", "aurora", "ocean", "nody", "lava", "retro", "madar", "electric", "chrome", "blackhole", "neon", "flares", "balls"];
/// Themes without glass: no screen capture behind them.
pub const SOLID_THEMES: &[&str] = &["bakka", "midnight", "forest", "cat", "galaxy", "aurora", "ocean", "nody", "lava", "retro", "madar", "electric", "chrome", "blackhole", "neon", "flares", "balls"];
/// Themes that move with the song (notchy-native fx.rs).
pub const LIVE_THEMES: &[&str] = &["electric", "chrome", "blackhole", "neon", "flares", "balls"];
/// A song on the closed notch: over all of it, a small wave at its end, or only its cover.
pub const CLOSED_SONGS: &[&str] = &["full", "small", "none"];

/// Keeps only known keys with values of the right type (numbers rounded and clamped to their range).
pub fn pick(obj: &Value, defaults: &Map<String, Value>) -> Map<String, Value> {
    let mut out = Map::new();
    let Some(obj) = obj.as_object() else { return out };
    for k in crate::json::js_key_order(obj) {
        let v = &obj[k];
        if !defaults.contains_key(k) {
            continue;
        }
        if k == "theme" {
            if v.as_str().is_some_and(|s| THEMES.contains(&s)) {
                out.insert(k.clone(), v.clone());
            }
        } else if k == "closedLook" {
            if v.as_str().is_some_and(|s| CLOSED_LOOKS.contains(&s)) {
                out.insert(k.clone(), v.clone());
            }
        } else if k == "teamName" {
            if v.as_str().is_some_and(|s| TEAM_NAMES.contains(&s)) {
                out.insert(k.clone(), v.clone());
            }
        } else if k == "openLook" {
            if v.as_str().is_some_and(|s| ["three", "card"].contains(&s)) {
                out.insert(k.clone(), v.clone());
            }
        } else if k == "browserSpot" {
            if v.as_str().is_some_and(|s| ["bottom", "side", "line"].contains(&s)) {
                out.insert(k.clone(), v.clone());
            }
        } else if k == "accent" {
            if v.as_str().is_some_and(|s| s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|c| c.is_ascii_hexdigit())) {
                out.insert(k.clone(), v.clone());
            }
        } else if k == "closedSong" {
            if v.as_str().is_some_and(|s| CLOSED_SONGS.contains(&s)) {
                out.insert(k.clone(), v.clone());
            }
        } else if k == "prefsLang" {
            if v.as_str().is_some_and(|s| s == "en" || s == "ar") {
                out.insert(k.clone(), v.clone());
            }
        } else if let Some((lo, hi)) = range(k) {
            if let Some(n) = v.as_f64().filter(|n| n.is_finite()) {
                out.insert(k.clone(), json!(js_round(n).max(lo).min(hi)));
            }
        } else if v.is_boolean() {
            out.insert(k.clone(), v.clone());
        }
    }
    out
}

/// (1.8.7) The companion's features: no longer in Settings, always on.
pub const FIXED_ON: &[&str] = &["netToasts", "smartClipboard"];
/// My version: removed features (downloads, shelf, apps, other apps' notifications, the Nova
/// character and her reminders), off whatever was saved.
pub const FIXED_OFF: &[&str] = &[
    "tabApps", "tabShelf", "downloads", "dlToasts", "folderDownloads", "shotAutoShelf",
    "welcomeBack", "morningBrief", "wellbeing", "novaEyes", "novaPrayer", "novaFocus", "celebrate", "water",
    "news", "autoUpdate", // Notchy: nothing from Nova's servers
];

/// What 1.8.7 settles whatever was saved: the companion on, the taskbar strip off (coming soon), and
/// Address bar (off Settings) as the thin line.
fn settle(values: &mut Map<String, Value>) {
    for k in FIXED_ON {
        values.insert(k.to_string(), json!(true));
    }
    for k in FIXED_OFF {
        values.insert(k.to_string(), json!(false));
    }
    // the taskbar strip: "Coming soon" in Settings, off until it ships
    values.insert("taskbarStrip".into(), json!(false));
    if values.get("addrIsland") == Some(&json!(true)) {
        values.insert("addrIsland".into(), json!(false));
        values.insert("browserLine".into(), json!(true));
    }
}

pub struct Features {
    store: Store,
    defaults: Map<String, Value>,
    values: Map<String, Value>,
}

impl Features {
    /// Defaults with features.json on top (only what pick() keeps).
    pub fn load(store: Store) -> Features {
        let defaults = defaults();
        let mut values = defaults.clone();
        let saved = store.load("features.json").unwrap_or(json!({}));
        for (k, v) in pick(&saved, &defaults) {
            values.insert(k, v);
        }
        // one size was for both over a browser: it stays the open one's until that has its own
        if saved.get("browserOpenSize").is_none() {
            values.insert("browserOpenSize".into(), values["browserSize"].clone());
        }
        settle(&mut values);
        Features { store, defaults, values }
    }

    pub fn get(&self) -> Value {
        Value::Object(self.values.clone())
    }

    pub fn bool(&self, key: &str) -> bool {
        self.values.get(key).and_then(Value::as_bool).unwrap_or(false)
    }

    /// Applies a patch; saves and returns true when anything valid was in it.
    pub fn set(&mut self, patch: &Value) -> bool {
        let clean = pick(patch, &self.defaults);
        if clean.is_empty() {
            return false;
        }
        for (k, v) in clean {
            self.values.insert(k, v);
        }
        settle(&mut self.values);
        let _ = self.store.save("features.json", &Value::Object(self.values.clone()));
        true
    }

    pub fn reset(&mut self) {
        self.values = self.defaults.clone();
        settle(&mut self.values);
        let _ = self.store.save("features.json", &Value::Object(self.values.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_looks_places_and_colours_are_kept() {
        let d = defaults();
        assert_eq!(pick(&json!({ "openLook": "card", "browserSpot": "side", "accent": "#ff9ec7" }), &d).len(), 3);
        assert_eq!(pick(&json!({ "openLook": "four", "browserSpot": "top", "accent": "red" }), &d).len(), 0);
        assert_eq!(pick(&json!({ "accent": "#12345é" }), &d).len(), 0);
        assert_eq!(pick(&json!({ "openSize": 400, "closedSize": 5, "browserSize": 90 }), &d), *json!({ "openSize": 130.0, "closedSize": 70.0, "browserSize": 90.0 }).as_object().unwrap());
        // the open one over a browser has the size both had, until it has its own
        let dir = std::env::temp_dir().join(format!("nova-sizes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let size = |text: &str| {
            std::fs::write(dir.join("features.json"), text).unwrap();
            Features::load(Store::new(dir.clone())).get()["browserOpenSize"].as_f64()
        };
        assert_eq!((size(r#"{"browserSize":90}"#), size(r#"{"browserSize":90,"browserOpenSize":110}"#)), (Some(90.0), Some(110.0)));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
