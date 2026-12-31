// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! "Boost": the memory of the programs behind is given back to Windows (none is closed), and old files
//! leave the user's temp folder.
use std::{
    fs,
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use windows::core::PWSTR;
use windows::Win32::{
    Foundation::{CloseHandle, HANDLE},
    System::{ProcessStatus::*, SystemInformation::*, Threading::*},
    UI::{
        Shell::{FOLDERID_LocalAppData, SHGetKnownFolderPath, KF_FLAG_DEFAULT},
        WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
    },
};

const REPARSE: u32 = 0x400;
/// What a program made today it may still want.
const KEEP: Duration = Duration::from_secs(24 * 3600);

/// The user's own temp folder, asked of Windows: a TEMP variable pointed somewhere else is not trusted
/// with deleting.
pub fn temp_folder() -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_LocalAppData, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
        Some(PathBuf::from(s?).join("Temp"))
    }
}

/// Deletes what is older than a day in the temp folder `dir`, which stays. A folder with anything in use
/// stays whole: some programs unpack themselves there and open the rest of their files later.
pub fn sweep(dir: &Path) -> u64 {
    clear(dir, true)
}

/// A program has it open, or runs from it.
fn in_use(file: &Path) -> bool {
    // to write: that is what Windows refuses for a program that runs
    let e = fs::File::options().write(true).share_mode(0).open(file).err().and_then(|e| e.raw_os_error());
    // ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION, ERROR_USER_MAPPED_FILE
    matches!(e, Some(32 | 33 | 1224))
}

/// The same of anything under a folder. Links are not followed.
fn any_in_use(dir: &Path) -> bool {
    fs::read_dir(dir).into_iter().flatten().flatten().any(|e| {
        let Ok(m) = fs::symlink_metadata(e.path()) else { return false };
        m.file_attributes() & REPARSE == 0 && if m.is_dir() { any_in_use(&e.path()) } else { in_use(&e.path()) }
    })
}

/// Links are neither followed nor removed, and what a program holds open stays. Returns the bytes freed.
fn clear(dir: &Path, top: bool) -> u64 {
    let Ok(list) = fs::read_dir(dir) else { return 0 };
    let mut freed = 0;
    for e in list.flatten() {
        let path = e.path();
        let Ok(m) = fs::symlink_metadata(&path) else { continue };
        if m.file_attributes() & REPARSE != 0 {
            continue;
        }
        // the newer of the two: an unpacked file keeps the date it had in its archive
        let made = [m.modified(), m.created()].into_iter().flatten().max();
        let old = made.is_some_and(|t| SystemTime::now().duration_since(t).is_ok_and(|a| a > KEEP));
        if m.is_dir() {
            if top && any_in_use(&path) {
                continue;
            }
            freed += clear(&path, false);
            if old {
                // only if nothing is left in it
                let _ = fs::remove_dir(&path);
            }
        } else if old && fs::remove_file(&path).is_ok() {
            freed += m.len();
        }
    }
    freed
}

/// The memory there is, and how much of it is available.
fn memory() -> (u64, u64) {
    let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    let _ = unsafe { GlobalMemoryStatusEx(&mut m) };
    (m.ullTotalPhys.max(1), m.ullAvailPhys)
}

pub fn program(p: HANDLE) -> Option<String> {
    let (mut name, mut len) = ([0u16; 1024], 1024);
    unsafe { QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut len) }.ok()?;
    Some(String::from_utf16_lossy(&name[..len as usize]))
}

fn size(bytes: u64) -> String {
    if bytes >= 1 << 30 { format!("{:.1} GB", bytes as f64 / (1u64 << 30) as f64) } else { format!("{} MB", bytes >> 20) }
}

/// Memory and files are named apart: a second press frees memory again, with no file left to delete.
fn words(memory: u64, files: u64) -> String {
    match (memory >> 20, files >> 20) {
        (0, 0) => "Nothing to free".into(),
        (0, _) => format!("{} of old files deleted", size(files)),
        (_, 0) => format!("RAM +{} · no old files", size(memory)),
        _ => format!("RAM +{} · {} of files deleted", size(memory), size(files)),
    }
}

/// What a press did: the memory in use before and after, 0..1, and the words for it.
pub struct Done {
    pub was: f32,
    pub ram: f32,
    pub said: String,
}

pub fn run(folder: Option<PathBuf>, programs: bool) -> Done {
    let (total, before) = memory();
    if programs {
        trim();
    }
    // before the files: reading a folder fills memory again
    let after = memory().1;
    let freed = folder.map_or(0, |f| sweep(&f));
    let gained = after.saturating_sub(before);
    let said = words(gained, freed);
    let used = |free: u64| total.saturating_sub(free) as f32 / total as f32;
    Done { was: used(before), ram: used(after), said }
}

/// Every program this user may ask gives back what it can, except the one in front, all its processes
/// (a game must not stutter), and the notch itself.
fn trim() {
    let mut ids = vec![0u32; 8192];
    let mut size = 0;
    unsafe {
        let mut front = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut front));
        let ahead = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, front).ok().and_then(|p| {
            let name = program(p);
            let _ = CloseHandle(p);
            name
        });
        if EnumProcesses(ids.as_mut_ptr(), (ids.len() * 4) as u32, &mut size).is_err() {
            return;
        }
        for &id in ids[..size as usize / 4].iter().filter(|&&id| id != 0 && id != front && id != std::process::id()) {
            if let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA, false, id) {
                if ahead.is_none() || program(p) != ahead {
                    let _ = EmptyWorkingSet(p);
                }
                let _ = CloseHandle(p);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::FileTimes;
    use std::os::windows::fs::FileTimesExt;

    fn aged(p: &Path, what: &str) {
        fs::write(p, what).unwrap();
        let then = SystemTime::now() - KEEP - KEEP;
        let f = fs::File::options().write(true).open(p).unwrap();
        f.set_times(FileTimes::new().set_modified(then).set_created(then)).unwrap();
    }

    #[test]
    fn says_which_was_freed() {
        assert_eq!(words(3 << 30, 0), "RAM +3.0 GB · no old files");
        assert_eq!(words(200 << 20, 300 << 20), "RAM +200 MB · 300 MB of files deleted");
        assert_eq!(words(1000, 5 << 20), "5 MB of old files deleted");
        assert_eq!(words(0, 1000), "Nothing to free");
    }

    #[test]
    fn knows_a_program_by_its_file() {
        assert!(program(unsafe { GetCurrentProcess() }).is_some_and(|n| n.ends_with(".exe")));
    }

    /// On folders made here; the real temp folder is left alone.
    #[test]
    fn only_old_files_inside_go() {
        let root = std::env::temp_dir().join(format!("notchy-boost-{}", std::process::id()));
        let (temp, outside) = (root.join("temp"), root.join("outside"));
        fs::create_dir_all(temp.join("sub")).unwrap();
        fs::create_dir_all(&outside).unwrap();
        aged(&temp.join("old"), "12345");
        aged(&temp.join("sub/old"), "123");
        fs::write(temp.join("new"), "fresh").unwrap();
        aged(&outside.join("mine"), "keep me");
        aged(&temp.join("held"), "in use");
        // a program unpacked there, with one of its files open
        fs::create_dir_all(temp.join("app/data")).unwrap();
        aged(&temp.join("app/open"), "in use");
        aged(&temp.join("app/data/later"), "not open yet");
        // a junction needs no rights, unlike a symlink
        let linked = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(temp.join("link")).arg(&outside).output().unwrap().status.success();
        // open and sharing nothing, as a program that is using it
        let held = ["held", "app/open"].map(|f| fs::File::options().read(true).share_mode(0).open(temp.join(f)).unwrap());

        assert_eq!(sweep(&temp), 8);
        assert!(linked && outside.join("mine").exists() && temp.join("link").exists(), "a link was followed or removed");
        assert!(temp.join("new").exists() && temp.join("held").exists() && temp.join("sub").exists());
        assert!(temp.join("app/data/later").exists(), "a running program lost a file");
        assert!(!temp.join("old").exists() && !temp.join("sub/old").exists());

        drop(held);
        // the link first, by itself: remove_dir takes a junction without what it points to
        let _ = fs::remove_dir(temp.join("link"));
        let _ = fs::remove_dir_all(&root);
    }
}
