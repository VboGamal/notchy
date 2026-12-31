// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! Recording the screen.
use super::*;

impl App {
    /// Starts with the choice of its part, or stops.
    pub(super) fn record(&mut self, now: Instant) {
        if let Some(t) = &mut self.take {
            t.stop();
            (self.facts.rec, self.dirty) = (None, true);
            return;
        }
        let (tx, window) = (self.tx.clone(), self.hwnd.0 as isize);
        let tell = move |n| {
            let _ = tx.send(Event::Record(n));
            let _ = unsafe { PostMessageW(Some(HWND(window as *mut _)), WAKE, WPARAM(0), LPARAM(0)) };
        };
        match Take::start(tell) {
            Ok(t) => {
                // out of the video from its first picture
                grab::hide(self.hwnd, true);
                self.wings.iter().for_each(|v| v.hide());
                self.glide_stops();
                self.glide = None;
                self.take = Some(t);
            }
            Err(_) => self.recorded(now, record::News::Failed),
        }
    }
    pub(super) fn recorded(&mut self, now: Instant, n: record::News) {
        if let record::News::On = n {
            if let Some(t) = self.take.as_mut().filter(|t| !t.stopped) {
                t.since = Some(now);
            }
            return;
        }
        grab::hide(self.hwnd, false);
        (self.facts.rec, self.dirty) = (None, true);
        let file = self.take.take().map(|t| t.file);
        match (n, file) {
            (record::News::Saved, Some(f)) => {
                self.toast(now, Toast { note: Note::Video, stays: true, label: "Video saved".into(), value: "Open".into(), ..Default::default() }, 9000);
                self.act = Some(Act::Video(f));
            }
            (record::News::Failed, _) => self.toast(now, Toast { note: Note::Words, label: "Couldn't record the screen".into(), ..Default::default() }, 4000),
            _ => {}
        }
    }
    /// The cursor is on the closed island's stop button (or right beside it).
    pub(super) fn on_stop(&self, x: f32, y: f32) -> bool {
        let side = self.place.pose.side();
        self.mode == Mode::Compact && self.facts.rec.is_some() && stop_button(self.island(Instant::now()), side).inset(-6.0).has(x, y)
    }
}
