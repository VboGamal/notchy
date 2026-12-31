// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! "Start with Windows": the app's line in the user's Run list, as Windows' own Startup apps page sees
//! it (nova-app startup.rs). Only ever written when the user turns it on or off.
//! The Microsoft Store's package may not write that list: it has a startup task of its own.
use windows::{
    core::{w, HSTRING, PCWSTR},
    ApplicationModel::{StartupTask, StartupTaskState},
    Win32::{Storage::Packaging::Appx::GetCurrentPackageFullName, System::Registry::*},
};

/// Running as the Store's package, which Windows installs, starts and updates.
pub fn store() -> bool {
    let mut len = 0;
    // 15700: no package
    unsafe { GetCurrentPackageFullName(&mut len, None) }.0 != 15700
}

/// The package's startup task, named in store\AppxManifest.xml.
fn task() -> Option<StartupTask> {
    nova_sys::media::wait(StartupTask::GetAsync(&HSTRING::from("NotchyStartup")), 3000)
}

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
/// 3 in front: turned off in Task Manager
const APPROVED: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run");
const NAME: PCWSTR = w!("Notchy");

fn exe() -> String {
    std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}

fn read(key: PCWSTR) -> Option<Vec<u8>> {
    let mut buf = vec![0u8; 2048];
    let mut size = buf.len() as u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, key, NAME, RRF_RT_ANY, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size)) }.ok().ok()?;
    buf.truncate(size as usize);
    Some(buf)
}

fn line(key: PCWSTR) -> Option<String> {
    let units: Vec<u16> = read(key)?.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).take_while(|c| *c != 0).collect();
    Some(String::from_utf16_lossy(&units))
}

pub fn on() -> bool {
    if store() {
        return task().and_then(|t| t.State().ok()).is_some_and(|s| s == StartupTaskState::Enabled || s == StartupTaskState::EnabledByPolicy);
    }
    line(RUN).is_some_and(|l| l.trim_matches('"').eq_ignore_ascii_case(&exe())) && read(APPROVED).is_none_or(|b| b.first() != Some(&3))
}

pub fn set(on: bool) {
    if store() {
        // turned off in Task Manager, it stays off: Windows lets only the user turn it back
        if let Some(t) = task() {
            if on {
                let _ = nova_sys::media::wait(t.RequestEnableAsync(), 10_000);
            } else {
                let _ = t.Disable();
            }
        }
        return;
    }
    write(RUN, on);
    if on {
        // turned on here after being turned off in Task Manager: its mark goes too
        write(APPROVED, false);
    }
}

fn write(key: PCWSTR, on: bool) {
    unsafe {
        if on {
            let v = HSTRING::from(format!("\"{}\"", exe()));
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, key, NAME, REG_SZ.0, Some(v.as_ptr() as *const _), (v.len() as u32 + 1) * 2);
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, key, NAME);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_of_its_own() {
        // a made-up key: the real list is left alone
        let key = w!(r"Software\NotchyNativeTest");
        write(key, true);
        assert_eq!(line(key), Some(format!("\"{}\"", exe())));
        write(key, false);
        assert_eq!(line(key), None);
        let _ = unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, key) };
    }
}
