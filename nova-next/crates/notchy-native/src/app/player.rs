// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The song: its lyric, skipping it and the mini player.
use super::*;

impl App {
    /// The song's words and state to what is drawn.
    pub(super) fn take_song(&mut self) {
        let now = Instant::now();
        let (f, s) = (&mut self.facts, &self.song);
        let next = Facts { app: song::app_name(&s.app), has: s.has, title: if s.title.is_empty() { "Unknown".into() } else { s.title.clone() }, artist: s.artist.clone(), playing: s.playing, dur: s.dur, browser: s.in_browser(), ..f.clone() };
        if next != *f {
            *f = next;
            self.dirty = true;
        }
        let on = s.playing as u8 as f32;
        self.m.art.go(now, on, 0.5, 0.0, SPRING);
        self.m.art_glow.go(now, on, 0.5, 0.0, EASE);
    }

    /// views/lyrics.js tick
    pub(super) fn lyric(&mut self) {
        let now = if self.lines.is_empty() {
            None
        } else {
            let p = self.song.now(self.song_at) + 0.3;
            let i = self.lines.partition_point(|l| l.0 <= p);
            Some(if i == 0 { "♪" } else { self.lines[i - 1].1.as_str() })
        };
        if now != self.facts.lyric.as_deref() {
            self.facts.lyric = now.map(String::from);
            self.dirty |= self.mode == Mode::Open && self.facts.tab == 0;
        }
    }

    /// A swipe is for the song: on the Media tab, or on the shut island at the screen's top.
    /// shortcut: on the screen's sides, and where it floats, dragging still only moves it, until that is asked for
    pub(super) fn can_swipe(&self) -> bool {
        self.song.has && self.place.pose == Pose::Top && if self.mode == Mode::Open { self.facts.tab == 0 } else { !self.facts.toast.stays || self.toast_until.is_none() }
    }
    pub(super) fn skip(&mut self, now: Instant, next: bool) {
        self.command(if next { "next" } else { "prev" }.into());
        if self.mode != Mode::Open {
            // time to see it change, and to swipe again
            self.rest = Some(now + Duration::from_millis(1200));
        }
    }

    /// The video out of its browser tab, into the mini player; the tab goes on from there when it closes.
    pub(super) fn pop_out(&mut self, now: Instant) {
        if cfg!(feature = "store") {
            return;
        }
        let app = self.song.app.clone();
        let Some(proc) = mini::browser(&app) else { return self.oops(now, "Works with YouTube in Chrome, Edge or Brave") };
        if std::mem::replace(&mut self.popping, true) {
            return;
        }
        let (at, playing, title) = (self.song.now(self.song_at).max(0.0), self.song.playing, self.song.title.clone());
        // paused first, so the tab stops where the mini player goes on
        self.command(format!("pauseapp {app}"));
        if self.trial.hidden {
            return;
        }
        let (tx, system, dir, window) = (self.tx.clone(), self.system.clone(), self.dir.clone(), self.hwnd.0 as isize);
        std::thread::spawn(move || {
            use std::io::BufRead;
            let short: String = title.chars().take(200).collect();
            let found: Value = serde_json::from_str(&nova_sys::yturl::yt_url(proc, &short)).unwrap_or_default();
            let child = mini::youtube_id(found["url"].as_str().unwrap_or("")).and_then(|id| {
                // one video at a time
                if let Ok(h) = unsafe { FindWindowW(mini::CLASS, None) } {
                    let _ = unsafe { PostMessageW(Some(h), mini::REPLACED, WPARAM(0), LPARAM(0)) };
                }
                let exe = std::env::current_exe().ok()?;
                std::process::Command::new(exe).args(["--mini", id, &at.to_string(), &title]).arg(&dir).stdout(std::process::Stdio::piped()).spawn().ok()
            });
            let _ = tx.send(Event::Service("mini".into(), json!(child.is_some())));
            let _ = unsafe { PostMessageW(Some(HWND(window as *mut _)), WAKE, WPARAM(0), LPARAM(0)) };
            // it says where it is every second; gone without a last word, the tab goes on from there
            let (mut t, mut go_on) = (at as f64, child.is_some() || playing);
            if let Some(mut c) = child {
                for line in std::io::BufReader::new(c.stdout.take().unwrap()).lines().map_while(|l| l.ok()) {
                    let mut w = line.split(' ');
                    t = w.next().and_then(|s| s.parse().ok()).unwrap_or(t);
                    go_on = w.next() != Some("stop");
                }
                let _ = c.wait();
                let _ = system.send(format!("seekapp {app} {t:.2}"));
                std::thread::sleep(Duration::from_millis(250));
            }
            if go_on {
                let _ = system.send(format!("playapp {app}"));
            }
        });
    }

    pub(super) fn command(&mut self, c: String) {
        // a press on pause ends the wait for the next song
        if ["next", "prev", "toggle"].contains(&c.as_str()) {
            self.between.skipped(Instant::now(), self.song.playing && c != "toggle");
        }
        if self.trial.hidden {
            self.sent.push(c);
        } else {
            let _ = self.system.send(c);
        }
    }
}
