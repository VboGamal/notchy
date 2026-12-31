// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! CSS transitions: a value on its way somewhere, by a cubic-bezier curve.
use std::time::Instant;

use crate::scene::bezier;

pub const SPRING: [f32; 4] = [0.3, 1.3, 0.42, 1.0];
pub const SOFT: [f32; 4] = [0.3, 1.08, 0.5, 1.0];
pub const OUT: [f32; 4] = [0.2, 0.8, 0.2, 1.0];
pub const EASE: [f32; 4] = [0.25, 0.1, 0.25, 1.0];
/// Quick, then ever slower, and never past its end: 1 - (1 - t)^4.
pub const QUART: [f32; 4] = [0.165, 0.84, 0.44, 1.0];

#[derive(Clone, Copy)]
pub struct Anim {
    from: f32,
    pub to: f32,
    at: Instant,
    delay: f32,
    dur: f32,
    curve: [f32; 4],
    // a transition turned back half way takes only the time it had taken (CSS "reversing")
    back_to: f32,
    share: f32,
}

impl Anim {
    pub fn new(v: f32) -> Anim {
        Anim { from: v, to: v, at: Instant::now(), delay: 0.0, dur: 0.0, curve: EASE, back_to: v, share: 1.0 }
    }

    fn progress(&self, now: Instant) -> f32 {
        let t = now.saturating_duration_since(self.at).as_secs_f32() - self.delay;
        if t >= self.dur { 1.0 } else if t <= 0.0 { 0.0 } else { bezier(self.curve, t / self.dur) }
    }
    pub fn get(&self, now: Instant) -> f32 {
        match self.progress(now) {
            // exactly there, so a layer that has arrived is drawn straight
            p if p == 1.0 && !self.moving(now) => self.to,
            p => self.from + (self.to - self.from) * p,
        }
    }
    pub fn moving(&self, now: Instant) -> bool {
        self.from != self.to && now.saturating_duration_since(self.at).as_secs_f32() < self.delay + self.dur
    }

    /// The transition's target changed.
    pub fn go(&mut self, now: Instant, to: f32, dur: f32, delay: f32, curve: [f32; 4]) {
        if to == self.to {
            return;
        }
        let here = self.get(now);
        let turned = self.moving(now) && to == self.back_to;
        let share = if turned { (self.progress(now) * self.share + 1.0 - self.share).abs().min(1.0) } else { 1.0 };
        *self = Anim { from: here, to, at: now, delay, dur: dur * share, curve, back_to: if turned { self.to } else { here }, share };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn goes_there_and_turns_back_from_where_it_is() {
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        let mut a = Anim::new(0.0);
        a.go(t, 100.0, 0.5, 0.1, SPRING);
        assert_eq!((a.get(at(50)), a.get(at(700)), a.moving(at(599)), a.moving(at(601))), (0.0, 100.0, true, false));
        assert!((0..60).any(|i| a.get(at(100 + i * 8)) > 100.0), "a spring goes past its end");
        let here = a.get(at(150));
        a.go(at(150), 0.0, 0.5, 0.0, OUT);
        assert!((a.get(at(150)) - here).abs() < 0.01 && a.get(at(650)) == 0.0);
        assert!(!a.moving(at(150 + (500.0 * here / 100.0) as u64 + 20)), "turning back is shorter");
    }
}
