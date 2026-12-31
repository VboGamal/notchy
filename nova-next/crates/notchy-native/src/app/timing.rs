// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The timer and its alarm.
use super::*;

impl App {
    /// Focus, break and long break, in minutes.
    pub(super) fn lengths(&self) -> timer::Lengths {
        [("focusMin", 25.0), ("breakMin", 5.0), ("longBreakMin", 15.0)].map(|(k, d)| self.features.get()[k].as_f64().filter(|v| *v > 0.0).unwrap_or(d) as f32)
    }

    /// Something happens to the timer: its ring goes to the new place in .3s.
    pub(super) fn change<T>(&mut self, now: Instant, f: impl FnOnce(&mut Timer, timer::Lengths) -> T) -> T {
        self.take_timer(now);
        let len = self.lengths();
        self.m.ring = Anim::new(self.facts.timer.part);
        let done = f(&mut self.timer, len);
        self.m.ring.go(now, self.part(now), 0.3, 0.0, [0.0, 0.0, 1.0, 1.0]);
        self.dirty = true;
        if self.trial.hidden {
            let t = &self.timer;
            self.sent.push(format!("timer {:.0} of {:.0} running {} {:?}", t.left(now), t.total, t.end.is_some(), t.phase));
        }
        done
    }

    pub(super) fn part(&self, now: Instant) -> f32 {
        if self.timer.total > 0.0 { self.timer.left(now) / self.timer.total } else { 0.0 }
    }

    /// The timer as it is now, to what is drawn.
    pub(super) fn take_timer(&mut self, now: Instant) {
        let part = if self.m.ring.moving(now) { self.m.ring.get(now) } else { self.part(now) };
        let (v, t) = (&mut self.facts.timer, &self.timer);
        (v.total, v.left, v.part, v.running, v.phase, v.round) = (t.total, t.left(now), part, t.end.is_some(), t.phase, t.round);
    }

    /// The timer's end, and the alarm it leaves.
    /// shortcut: the page's sparkles after a focus are left out (switched off in the settings), until Settings is brought over
    pub(super) fn run_timer(&mut self, now: Instant) {
        if self.timer.end.is_some_and(|e| now >= e) {
            if let Some(done) = self.change(now, |t, len| t.tick(now, len)) {
                let (label, value, ms) = match done {
                    Done::Focus(min) => (format!("Focus {} done", self.timer.round), format!("Break {min:.0} min"), 4500),
                    Done::Break => ("Break over".into(), "Focus".into(), 30_000),
                    Done::Plain => ("Timer Done".into(), String::new(), 30_000),
                };
                self.toast(now, Toast { note: Note::Done, stays: done == Done::Break, label, value, ..Default::default() }, ms);
                self.alarm = Some(Alarm { until: now + ALARM, next: now, soft: matches!(done, Done::Focus(_)) });
            }
        }
        let Some(a) = &mut self.alarm else { return };
        if now >= a.until {
            self.stop_alarm();
        } else if now >= a.next {
            a.next = now + ALARM_EVERY;
            let soft = a.soft;
            self.shaken = Some(now);
            if self.trial.hidden {
                self.sent.push(format!("alarm {}", if soft { "soft" } else { "loud" }));
            } else if soft {
                prayer::play(&[(0.0, 784.0), (0.2, 988.0)], 0.2, 0.02, 0.6);
            } else {
                prayer::play(&[(0.0, 880.0), (0.22, 1108.0), (0.44, 1318.0)], 0.25, 0.02, 0.35);
            }
        }
    }

    /// Touched, or long enough: quiet, still, and the words that said so go too.
    pub(super) fn stop_alarm(&mut self) {
        (self.alarm, self.shaken, self.dirty) = (None, None, true);
        if self.facts.toast.note == Note::Done {
            self.toast_until = None;
        }
    }
}
