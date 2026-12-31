// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! When the glass is asked for a picture of what is behind it, and when it is needed.
use super::*;

impl App {
    /// No glass: a screen recorder runs, or the theme has none.
    pub(super) fn solid(&self) -> bool {
        self.recording || theme::now().is_some_and(|t| !t.glass)
    }

    /// Its glass is seen: open, or a notification.
    pub(super) fn clear(&self) -> bool {
        self.mode >= Mode::Peek || (self.mode == Mode::Toast && self.facts.toast.clear())
    }

    /// Its glass isn't there yet: it opens with it, a moment later, and is never seen black first.
    pub(super) fn glass_late(&mut self, now: Instant) -> bool {
        let through = self.bar_on() && self.features.bool("barClear");
        let missing = self.scene.no_glass() || self.wings.as_ref().is_some_and(|v| v.no_glass());
        // (or the one it has is from the mouse's last visit)
        let old = self.glass_asked && self.inside.is_some();
        if !self.three || self.solid() || through || !(missing || old) {
            self.glass_wait = None;
            return false;
        }
        if self.glass_wait.is_none() {
            self.hatch();
        }
        let since = *self.glass_wait.get_or_insert(now);
        if !self.glass_asked && self.glass_at.is_none_or(|t| t < since) {
            self.ask_glass(now);
        }
        let late = now - since < GLASS_WAIT;
        if late { self.look = self.look.min(since + GLASS_WAIT) } else { self.glass_wait = None }
        late
    }
    pub(super) fn ask_glass(&mut self, now: Instant) {
        let p = &self.spot();
        let wide = p.width as f64 / p.k as f64;
        let k = (wide / 3.0).round() / wide;
        let (w, h) = p.size();
        let r = RECT { left: p.x(), top: p.y(), right: p.x() + w, bottom: p.y() + h };
        let (small, big) = (|v: f32| (v as f64 * k).round() as i32, grown(self.open_zoom()));
        let wings = self.wing_areas().into_iter().map(|(h, r)| (h.0 as isize, r, (small(crate::scene::wings::WIN.0 * big), small(crate::scene::wings::WIN.1 * big)))).collect();
        self.glass_asked = self.glass.send(Shot { wings, seen: self.clear() || self.inside.is_some(), r, origin: (p.left, p.top), k: k / p.k as f64, size: (small(p.win.0), small(p.win.1)) }).is_ok();
        self.glass_at = Some(now);
    }
}
