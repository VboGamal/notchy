// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The app itself, beside the screen (`--hidden`): it answers through anything, and closes when told to.
//! Takes a minute and needs a desktop: `cargo test --release -p notchy-native --test live -- --ignored`
use std::{path::Path, process::{Child, Command}, thread::sleep, time::{Duration, Instant}};
use windows::{core::w, Win32::{Foundation::{HWND, LPARAM, WPARAM}, UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId, PostMessageW, SendMessageTimeoutW, SMTO_NORMAL, WM_APP, WM_CLOSE, WM_NULL}}};

/// The displays changed; and what a trial is told by hand (app.rs).
const MOVED: u32 = WM_APP + 1;
const TRY: u32 = WM_APP + 2;

struct Island(Child, HWND);
impl Drop for Island {
    fn drop(&mut self) {
        let _ = self.0.kill();
    }
}
impl Island {
    fn new(dir: &Path, spot: &str) -> Island {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("hello-2.2.0"), "").unwrap();
        std::fs::write(dir.join("features.json"), format!(r#"{{"openLook":"three","browserSpot":"{spot}"}}"#)).unwrap();
        let app = Command::new(env!("CARGO_BIN_EXE_notchy-native")).arg("--hidden").arg(dir).spawn().unwrap();
        let end = Instant::now() + Duration::from_secs(20);
        while Instant::now() < end {
            let mut h = None;
            while let Ok(next) = unsafe { FindWindowExW(None, h, w!("NotchyNative"), None) } {
                let mut pid = 0;
                unsafe { GetWindowThreadProcessId(next, Some(&mut pid)) };
                if pid == app.id() {
                    sleep(Duration::from_secs(3));
                    return Island(app, next);
                }
                h = Some(next);
            }
            sleep(Duration::from_millis(100));
        }
        panic!("no island");
    }
    fn tell(&self, msg: u32, what: usize, n: isize) {
        unsafe { PostMessageW(Some(self.1), msg, WPARAM(what), LPARAM(n)) }.unwrap();
    }
    fn answers(&mut self, after: &str) {
        assert!(self.0.try_wait().unwrap().is_none(), "it ended ({:?}) after {after}", self.0.try_wait());
        let there = unsafe { SendMessageTimeoutW(self.1, WM_NULL, WPARAM(0), LPARAM(0), SMTO_NORMAL, 1000, None) };
        assert!(there.0 != 0, "no answer in a second after {after}");
    }
}

#[test]
#[ignore = "runs the app for a minute"]
fn it_answers_through_anything() {
    let dir = std::env::temp_dir().join(format!("notchy-live-{}", std::process::id()));
    for (spot, mut seed) in [("side", 1u32), ("bottom", 2)] {
        let mut app = Island::new(&dir, spot);
        let mut any = |n: u32| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 16) % n
        };
        let mouse = [(960, 8), (960, 900), (700, 60), (1200, 100), (4, 540), (160, 425), (960, 1062)];
        let mut browser = 0;
        for _ in 0..100 {
            let (msg, what, n) = match any(17) {
                0..=7 => { let (x, y) = mouse[any(7) as usize]; (TRY, 33, x + 65536 * y) }
                8 => { browser = 1 - browser; (TRY, 32, browser) }
                9 => (TRY, 17, 0),
                10 => (TRY, 12, any(100) as isize),
                11 => (TRY, 18, any(9) as isize),
                // a made-up match with its goals, its alerts, and its tab
                12 => (TRY, 23, any(4) as isize),
                13 => (TRY, 34, any(2) as isize),
                14 => (TRY, 24, 0),
                _ => (MOVED, 0, 0),
            };
            app.tell(msg, what, n);
            sleep(Duration::from_millis(any(400) as u64));
            app.answers(&format!("{what} {n} on the {spot}"));
        }
        app.tell(WM_CLOSE, 0, 0);
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end && app.0.try_wait().unwrap().is_none() {
            sleep(Duration::from_millis(50));
        }
        assert!(app.0.try_wait().unwrap().is_some_and(|s| s.success()), "it did not close");
    }
    let _ = std::fs::remove_dir_all(dir);
}