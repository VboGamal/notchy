// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The System tab: its numbers and Boost.
use super::*;

impl App {
    pub(super) fn run_numbers(&mut self, now: Instant) {
        let seen = (self.facts.tab == 4 && self.mode == Mode::Open && !self.covered, self.full, self.place.pose.side() && !self.covered && self.features.bool("slideStats"));
        if seen != self.seen_now {
            self.seen_now = seen;
            let _ = self.seen.send(seen);
        }
        if let Some(b) = self.bright_due.filter(|_| now - self.bright_sent >= BRIGHT_EVERY) {
            (self.bright_due, self.bright_sent) = (None, now);
            self.command(format!("bright {b}"));
        }
    }

    /// The System tab's bars are on their way to new numbers.
    pub(super) fn gliding(&self, now: Instant) -> bool {
        self.mode == Mode::Open && self.facts.tab == 4 && self.m.loads.iter().any(|a| a.moving(now))
    }

    pub(super) fn load(&mut self, now: Instant, i: usize, to: f32) {
        // shown as whole percents, as its number is
        self.m.loads[i].go(now, (to * 100.0).round() / 100.0, 0.8, 0.0, OUT);
    }

    pub(super) fn number(&mut self, now: Instant, n: system::Told) {
        let was = self.facts.sys.clone();
        match n {
            system::Told::Stats(s) => {
                self.load(now, 0, s.cpu);
                self.load(now, 2, s.ram);
                self.facts.sys.stats = Some(s);
                self.show_side();
            }
            system::Told::Gpu(load, temp) => {
                self.load(now, 1, load);
                self.facts.sys.gpu = Some((load, temp));
                if temp >= HOT && self.hot_at.is_none_or(|t| now - t > HOT_AGAIN) {
                    self.hot_at = Some(now);
                    self.toast(now, Toast { note: Note::Hot, label: format!("The graphics card is hot: {}°C", temp.round()), value: format!("{}%", (load * 100.0).round()), ..Default::default() }, 6000);
                }
            }
            system::Told::Used(used) => {
                let new = |i: usize| used[i].iter().filter(|a| !was.used[i].contains(a)).cloned().collect::<Vec<_>>().join(", ");
                let (mic, cam) = (new(0), new(1));
                if !cam.is_empty() {
                    self.toast(now, Toast { note: Note::CamUsed, label: format!("{cam} is using the camera"), ..Default::default() }, 3200);
                } else if !mic.is_empty() {
                    self.toast(now, Toast { note: Note::MicUsed, label: format!("{mic} is using the microphone"), ..Default::default() }, 3200);
                }
                if !mic.is_empty() || !cam.is_empty() {
                    self.m.dot = Anim::new(0.0);
                    self.m.dot.go(now, 1.0, 0.5, 0.0, SPRING);
                }
                (self.facts.sys.used, self.dirty) = (used, true);
            }
        }
        self.dirty |= was != self.facts.sys && self.mode == Mode::Open && self.facts.tab == 4;
    }

    /// The Memory card's button.
    pub(super) fn boost(&mut self) {
        if self.facts.sys.boost == system::Boost::Busy {
            return;
        }
        // a hidden trial cleans only a folder it was given, and leaves the programs alone
        let (folder, programs) = if self.trial.hidden { (std::env::var_os("NOTCHY_BOOST_DIR").map(Into::into), false) } else { (crate::boost::temp_folder(), true) };
        (self.facts.sys.boost, self.boost_until, self.dirty) = (system::Boost::Busy, None, true);
        self.in_the_back(move || Event::Boosted(crate::boost::run(folder, programs)));
    }

    pub(super) fn boosted(&mut self, now: Instant, d: crate::boost::Done) {
        if self.trial.hidden {
            self.sent.push(format!("boosted {}", d.said));
        }
        self.load(now, 2, d.ram);
        if let Some(n) = &mut self.facts.sys.stats {
            n.ram = d.ram;
        }
        (self.facts.sys.boost, self.boost_until, self.dirty) = (system::Boost::Done { was: d.was, said: d.said }, Some(now + Duration::from_secs(10)), true);
    }
}
