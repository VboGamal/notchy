// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! Volume, brightness, the apps' own volumes and the devices.
use super::*;

impl App {
    /// Asks Windows to do it; a trial only notes it down.
    pub(super) fn ask(&mut self, a: Ask) {
        if self.trial.hidden {
            match a {
                Ask::App(pid, v) => self.sent.push(format!("app {} {v:.2}", self.facts.sound.apps.iter().position(|a| a.pid == pid).unwrap_or(99))),
                Ask::Default(id) => self.sent.push(format!("default {}", self.facts.sound.devices.iter().flatten().position(|d| d.id == id).unwrap_or(99))),
                Ask::Mic => self.sent.push("mic".into()),
                Ask::Look => {
                    let _ = self.sound.send(a);
                }
            }
        } else {
            let _ = self.sound.send(a);
        }
    }

    /// What waits to be sent, and a new look at the apps while the tab is seen.
    pub(super) fn run_sound(&mut self, now: Instant) {
        if now - self.vol_sent >= SEND_EVERY && (self.vol_due.is_some() || self.app_due.is_some()) {
            self.send_sound(now);
        }
        if self.facts.tab == 3 && self.mode == Mode::Open && now - self.sound_at >= LOOK_EVERY {
            self.sound_at = now;
            self.ask(Ask::Look);
        }
    }

    pub(super) fn send_sound(&mut self, now: Instant) {
        self.vol_sent = now;
        if let Some(v) = self.vol_due.take() {
            self.command(format!("vol {v:.3}"));
        }
        if let Some((pid, v)) = self.app_due.take() {
            self.ask(Ask::App(pid, v));
        }
    }

    pub(super) fn told(&mut self, now: Instant, t: Told) {
        match t {
            Told::Found(devices, apps) => {
                // a held app's slider keeps its place in the list
                if matches!(self.slide, Some(Target::App(_))) {
                    return;
                }
                let was = self.facts.sound.clone();
                self.facts.sound.take(devices, apps);
                self.dirty |= was != self.facts.sound && self.facts.tab == 3 && self.mode == Mode::Open;
            }
            Told::Mic(off, key) => {
                let changed = off != self.facts.mic_off;
                (self.facts.mic_off, self.dirty) = (off, true);
                if key || (changed && self.shown) {
                    let (note, label) = if off { (Note::MicOff, "Microphone muted") } else { (Note::MicOn, "Microphone on") };
                    self.toast(now, Toast { note, label: label.into(), value: "Ctrl+Alt+K".into(), ..Default::default() }, 2200);
                }
            }
        }
    }

    /// The user's own change of the volume: shown at once, and what the system says is left aside for a moment.
    pub(super) fn set_volume(&mut self, now: Instant, v: f32) {
        (self.facts.vol, self.facts.muted, self.dirty) = ((v.clamp(0.0, 1.0) * 100.0).round() / 100.0, false, true);
        self.vol_until = now + Duration::from_millis(900);
        self.vol_due = Some(self.facts.vol);
    }

    /// The volume's bar in the notch: it goes on from where it is.
    pub(super) fn show_volume(&mut self, now: Instant) {
        let f = &self.facts;
        let (to, value) = if f.muted { (0.0, "Muted".into()) } else { (f.vol, format!("{:.0}%", f.vol * 100.0)) };
        self.m.level.go(now, to, 0.15, 0.0, OUT);
        let level = self.m.level.get(now);
        self.toast(now, Toast { note: Note::Volume, value, level, ..Default::default() }, 1600);
    }

    /// The held slider follows the mouse.
    pub(super) fn slide_to(&mut self, now: Instant, x: f32) {
        let Some(t) = self.slide else { return };
        let v = self.facts.tall.map(|_| crate::scene::tall::along(&self.facts, t, x)).or_else(|| self.bar_along(t, x)).unwrap_or_else(|| along_slider(t, &self.facts.sound, x));
        if let Target::App(i) = t {
            if let Some(a) = self.facts.sound.apps.get_mut(i) {
                (a.vol, self.dirty) = (v, true);
                self.app_due = Some((a.pid, v));
            }
        } else if t == Target::Bright {
            self.set_level(now, t, v);
        } else {
            self.set_volume(now, v);
        }
    }

    pub(super) fn along(&self, x: f32) -> f32 {
        if self.facts.tall.is_some() {
            return crate::scene::tall::along(&self.facts, Target::Seek, x);
        }
        let b = Places::new(&self.kit, Rect::new((WIN_W - OPEN.0) / 2.0, 0.0, OPEN.0, OPEN.1), &self.facts, &tab_looks(0)).bar;
        ((x - b.x) / b.w).clamp(0.0, 1.0)
    }

    /// The wheel's volume, for a moment where the clock is; what was there before.
    pub(super) fn say_volume(&mut self) -> Option<(String, Option<String>)> {
        self.vol_shown?;
        let vol = if self.facts.muted { "Muted".into() } else { format!("{:.0}%", self.facts.vol * 100.0) };
        Some((std::mem::replace(&mut self.facts.time, vol), self.facts.temp.replace("Volume".into())))
    }
}
