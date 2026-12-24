//! My version: while other apps' notifications show on the island, Windows' own pop-ups (banners)
//! are turned off for every app, the way Settings › Notifications › an app › "Show notification
//! banners" does it. The notifications still reach the notification center (and so the island).
//! What each app had before is saved in banners-saved.json and put back when Nova closes or the
//! island's notifications are turned off. After a crash it is put back the next time they're off.
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};
use windows::{
    core::{HSTRING, PWSTR},
    Win32::{Foundation::ERROR_SUCCESS, System::Registry::*},
};

const SETTINGS: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";
const FILE: &str = "banners-saved.json";

fn apps() -> Vec<String> {
    let mut out = Vec::new();
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(SETTINGS), None, KEY_READ, &mut key) != ERROR_SUCCESS {
            return out;
        }
        for i in 0.. {
            let mut buf = [0u16; 512];
            let mut len = buf.len() as u32;
            if RegEnumKeyExW(key, i, Some(PWSTR(buf.as_mut_ptr())), &mut len, None, None, None, None) != ERROR_SUCCESS {
                break;
            }
            out.push(String::from_utf16_lossy(&buf[..len as usize]));
        }
        let _ = RegCloseKey(key);
    }
    out
}

/// The app's ShowBanner: Some(0/1) when set, None when it has Windows' default (on).
fn get(app: &str) -> Option<u32> {
    let mut v = 0u32;
    let mut size = 4u32;
    let path = HSTRING::from(format!(r"{SETTINGS}\{app}"));
    let ok = unsafe { RegGetValueW(HKEY_CURRENT_USER, &path, &HSTRING::from("ShowBanner"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as *mut _), Some(&mut size)) };
    (ok == ERROR_SUCCESS).then_some(v)
}

fn set(app: &str, v: Option<u32>) {
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(format!(r"{SETTINGS}\{app}")), None, KEY_SET_VALUE, &mut key) != ERROR_SUCCESS {
            return;
        }
        match v {
            Some(v) => {
                let _ = RegSetValueExW(key, &HSTRING::from("ShowBanner"), None, REG_DWORD, Some(&v.to_le_bytes()));
            }
            None => {
                let _ = RegDeleteValueW(key, &HSTRING::from("ShowBanner"));
            }
        }
        let _ = RegCloseKey(key);
    }
}

/// One place for every copy (a test copy with --data too), so what was saved is never lost.
pub fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("notchy")
}

fn saved_path(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

fn load(dir: &Path) -> Map<String, Value> {
    std::fs::read_to_string(saved_path(dir)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

/// Banners off for every app that has none saved yet (what it had is saved first, so a second
/// call, or one after a crash, never saves "off" as the original). Nova's own stay as they are.
pub fn hide(dir: &Path) {
    let mut saved = load(dir);
    let mut changed = false;
    for app in apps() {
        if saved.contains_key(&app) || app.contains("Nova") {
            continue;
        }
        saved.insert(app.clone(), get(&app).map_or(Value::Null, Value::from));
        changed = true;
    }
    let _ = std::fs::create_dir_all(dir); // the earlier app's folder: not there on a new computer
    if changed && std::fs::write(saved_path(dir), serde_json::to_string_pretty(&Value::Object(saved.clone())).unwrap_or_default()).is_err() {
        return; // not saved: change nothing, or they could never be put back
    }
    for app in saved.keys() {
        if get(app) != Some(0) {
            set(app, Some(0));
        }
    }
}

/// Every app's banners as they were, and the saved list gone.
pub fn restore(dir: &Path) {
    let saved = load(dir);
    if saved.is_empty() {
        return;
    }
    for (app, v) in &saved {
        set(app, v.as_u64().map(|v| v as u32));
    }
    let _ = std::fs::remove_file(saved_path(dir));
    nova_core::log::info(&format!("banners: {} apps put back", saved.len()));
}

#[cfg(test)]
mod tests {
    use super::*;

    // a made-up app key: hidden, then put back to "no value" (Windows' default), the file gone
    #[test]
    fn hides_and_puts_back() {
        let app = "NovaBannerTest.App";
        let full = HSTRING::from(format!(r"{SETTINGS}\{app}"));
        let mut key = HKEY::default();
        unsafe {
            assert_eq!(RegCreateKeyExW(HKEY_CURRENT_USER, &full, None, None, REG_OPTION_NON_VOLATILE, KEY_ALL_ACCESS, None, &mut key, None), ERROR_SUCCESS);
            let _ = RegCloseKey(key);
        }
        let dir = std::env::temp_dir().join("nova-banner-test");
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::remove_file(saved_path(&dir));
        // only this key: the real apps are not touched by the test
        let mut saved = Map::new();
        saved.insert(app.into(), get(app).map_or(Value::Null, Value::from));
        std::fs::write(saved_path(&dir), serde_json::to_string(&Value::Object(saved)).unwrap()).unwrap();
        for a in load(&dir).keys() {
            set(a, Some(0));
        }
        assert_eq!(get(app), Some(0));
        restore(&dir);
        assert_eq!(get(app), None);
        assert!(!saved_path(&dir).exists());
        unsafe {
            let _ = RegDeleteKeyW(HKEY_CURRENT_USER, &full);
        }
    }
}
