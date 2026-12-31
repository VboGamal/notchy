// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! Other apps' notifications, and the alert that shows one of anything.
use super::*;

impl App {
    /// Other apps' notifications, from when they are first wanted.
    pub(super) fn listen(&mut self) {
        if let Some(n) = &self.notes {
            n.set_enabled(self.features.bool("appNotify"));
        }
        if self.notes.is_none() && !self.trial.hidden && self.features.bool("appNotify") {
            nova_sys::notify::request();
            let n = AppNotify::new(self.ctx.clone());
            n.start();
            self.notes = Some(n);
        }
    }

    /// Windows' own pop-ups for the notifications the island shows: off while it runs, and as they were
    /// after. Only for the main version (a file "main" in its folder): it is a setting of Windows'.
    pub(super) fn pop_ups(&self, running: bool) {
        // nor from the Store's package: what it writes to the registry stays its own
        if self.trial.hidden || startup::store() || !self.dir.join("main").exists() {
            return;
        }
        if running && self.features.bool("appNotify") {
            banners::hide(&banners::home());
        } else {
            banners::restore(&banners::home());
        }
    }

    /// The number on the closed notch, by what is new and what Settings says.
    pub(super) fn tell_count(&mut self, now: Instant) {
        self.news = self.count.shown(now) > 0 && self.features.bool("notifyCount") && self.features.bool("appNotify");
    }

    pub(super) fn toast(&mut self, now: Instant, t: Toast, ms: u64) {
        if self.trial.hidden {
            self.sent.push(format!("toast {} / {}", t.label, t.value));
        }
        self.party = t.matters().then_some(now);
        (self.facts.toast, self.dirty) = (t, true);
        self.toast_until = Some(now + Duration::from_millis(ms));
        self.act = None;
        // it comes with its glass
        if self.facts.toast.clear() && !self.glass_asked && !self.solid() && !self.covered && !self.away {
            self.ask_glass(now);
        }
    }

    /// What was new in the Alerts tab was seen.
    pub(super) fn leave_alerts(&mut self) {
        if let Some(v) = self.facts.inbox.as_mut().filter(|_| self.facts.tab == ALERTS && self.mode == Mode::Open) {
            v.old();
            v.at = 0;
        }
    }

    /// Other apps' notifications come without an alert, or with one again.
    pub(super) fn hush(&mut self) {
        (self.facts.hush, self.dirty) = (!self.facts.hush, true);
        self.features.set(&json!({ "notifyMuted": self.facts.hush }));
        if self.facts.hush && self.facts.toast.note == Note::App {
            self.toast_until = None;
        }
    }
}
