// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! What Claude Code is doing: it keeps a small file for each of its sessions with a word for its state.
//! Only that word and its time are taken; the conversations and the keys beside it are never opened.
//! shortcut: Claude Code alone says its state this way; another tool is added when it has one too
use std::{collections::HashMap, path::{Path, PathBuf}, time::SystemTime};

use serde_json::Value;
use windows::Win32::{Foundation::*, System::Threading::*};

/// How long "Done" is said, and the shortest work it is said of.
const DONE_FOR: f64 = 8e3;
const WORTH: f64 = 10e3;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Working,
    /// it asks its user something
    Waiting,
    Done,
}
/// `secs`: how long it has worked, or did.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct View {
    pub state: State,
    pub secs: u32,
}

struct Session {
    /// its file as it was last read
    at: Option<SystemTime>,
    state: Option<State>,
    began: f64,
}

pub struct Ai {
    dir: PathBuf,
    sessions: HashMap<u32, Session>,
    /// when one was done, and after how long
    done: Option<(f64, f64)>,
}

/// The state's word and when it was said.
fn read(file: &Path) -> Option<(Option<State>, f64)> {
    let v: Value = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
    let state = match v["status"].as_str()? {
        "busy" => Some(State::Working),
        "waiting" => Some(State::Waiting),
        _ => None,
    };
    Some((state, v["statusUpdatedAt"].as_f64().or(v["updatedAt"].as_f64())?))
}

/// A session that crashed leaves its file.
fn runs(pid: u32) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return false };
        let on = WaitForSingleObject(p, 0) == WAIT_TIMEOUT;
        let _ = CloseHandle(p);
        on
    }
}

impl Ai {
    pub fn new() -> Ai {
        Ai::of(PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join(".claude").join("sessions"))
    }
    fn of(dir: PathBuf) -> Ai {
        Ai { dir, sessions: HashMap::new(), done: None }
    }

    /// Looks at the files that changed (`runs`: whether that process is there).
    fn look_with(&mut self, now: f64, runs: impl Fn(u32) -> bool) {
        let mut there = Vec::new();
        for f in std::fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let name = f.file_name();
            let Some(pid) = name.to_str().and_then(|n| n.strip_suffix(".json")?.parse::<u32>().ok()) else { continue };
            there.push(pid);
            let (at, new) = (f.metadata().and_then(|m| m.modified()).ok(), !self.sessions.contains_key(&pid));
            let s = self.sessions.entry(pid).or_insert(Session { at: None, state: None, began: now });
            if s.at == at && !new {
                continue;
            }
            // half written: again at the next look
            let Some((state, since)) = read(&f.path()) else { continue };
            s.at = at;
            if s.state.is_none() {
                s.began = since;
            } else if state.is_none() && since - s.began >= WORTH {
                self.done = Some((now, since - s.began));
            }
            s.state = state;
        }
        self.sessions.retain(|pid, s| there.contains(pid) && (s.state.is_none() || runs(*pid)));
    }
    pub fn look(&mut self, now: f64) {
        self.look_with(now, runs);
    }

    /// One that waits comes first, then one just done, then the longest at work.
    pub fn view(&self, now: f64) -> Option<View> {
        let began = |state| self.sessions.values().filter(|s| s.state == Some(state)).map(|s| s.began).min_by(f64::total_cmp);
        let view = |state, ms: f64| Some(View { state, secs: (ms / 1e3).max(0.0) as u32 });
        if began(State::Waiting).is_some() {
            return view(State::Waiting, 0.0);
        }
        if let Some((_, ms)) = self.done.filter(|d| now - d.0 < DONE_FOR) {
            return view(State::Done, ms);
        }
        view(State::Working, now - began(State::Working)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_sessions() {
        let dir = std::env::temp_dir().join(format!("notchy-ai-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let say = |pid: u32, state: &str, at: u32| {
            let f = dir.join(format!("{pid}.json"));
            std::fs::write(&f, format!("{{\"status\":\"{state}\",\"statusUpdatedAt\":{at}}}")).unwrap();
            // each its own time, however fast the disk
            std::fs::File::options().write(true).open(&f).unwrap().set_modified(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(at as u64)).unwrap();
        };
        let mut ai = Ai::of(dir.clone());
        let mut at = |now: f64| {
            ai.look_with(now, |pid| pid != 9);
            ai.view(now).map(|v| (v.state, v.secs))
        };
        std::fs::write(dir.join("1.abc.key"), "not ours").unwrap();
        assert_eq!(at(1e3), None);
        say(1, "idle", 1000);
        say(9, "busy", 1000); // its process is gone
        assert_eq!(at(2e3), None);
        say(1, "busy", 3000);
        assert_eq!(at(65e3), Some((State::Working, 62)));
        say(1, "waiting", 70_000);
        assert_eq!(at(71e3), Some((State::Waiting, 0)));
        // the answer doesn't start its time over
        say(1, "busy", 80_000);
        assert_eq!(at(83e3), Some((State::Working, 80)));
        say(1, "idle", 103_000);
        assert_eq!(at(104e3), Some((State::Done, 100)));
        assert_eq!(at(113e3), None);
        // too short to be told of
        say(1, "busy", 120_000);
        at(121e3);
        say(1, "idle", 125_000);
        assert_eq!(at(126e3), None);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
