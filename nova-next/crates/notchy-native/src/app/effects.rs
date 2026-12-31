// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! A moving theme's effect.
use super::*;

impl App {
    /// Its effect as it is now, in the scene; true when that is a new picture.
    pub(super) fn stage(&mut self, now: Instant) -> bool {
        let Some(kind) = theme::now().and_then(|t| t.live).filter(|_| !self.small()) else {
            (self.over_fx, self.lifting, self.fx_first) = (None, None, None);
            (self.scene.fx, self.scene.fx_bmp) = (None, None);
            return false;
        };
        let k = self.place.k * self.open_zoom();
        let fits = |f: &fx::Fx| f.is(kind, k);
        if !self.scene.fx.as_ref().is_some_and(fits) {
            // the first picture takes as long as a few frames: made beside them, and black until then
            (self.fx.age, self.fx.rate, self.fx.at) = (0.0, 1.0, now);
            match self.fx_first.take() {
                Some(made) if made.is_finished() => self.scene.fx = made.join().ok().filter(fits),
                Some(made) => self.fx_first = Some(made),
                None => {
                    let (pose, n) = (self.spot().pose, fx::Now { t: self.fx.t, media: self.facts.tab == 0 && self.song.has, open: true, lower: Places::lower(&self.kit, &self.facts), ..Default::default() });
                    self.fx_first = std::thread::Builder::new().spawn(move || Scene::first(kind, k, pose, n)).ok();
                }
            }
            self.scene.fx_bmp = None;
            if self.scene.fx.is_none() {
                return false;
            }
        }
        let open = self.mode == Mode::Open || self.mode < Mode::Peek;
        let n = fx::Now { t: self.fx.t, hit: self.fx.beat.hit, loud: self.fx.beat.loud, age: self.fx.age, media: open && self.facts.tab == 0 && self.song.has, open, lower: Places::lower(&self.kit, &self.facts) };
        self.scene.stage(kind, k, self.spot().pose, n)
    }
    /// It moves: the island is open, and a song plays or it has just opened.
    pub(super) fn fx_runs(&self) -> bool {
        !self.small() && self.mode == Mode::Open && (self.song.playing || self.fx.age < FX_ENTRY || self.fx.rate > 0.02) && theme::now().is_some_and(|t| t.live.is_some())
    }
    pub(super) fn fx_step(&self) -> Duration {
        if self.facts.sys.bat.is_some_and(|b| !b.1) { FX_SPARING } else { FX_EVERY }
    }
    /// Its clock goes on, by the song, once a step.
    pub(super) fn fx_goes(&mut self, now: Instant) -> bool {
        if !self.fx_runs() || now - self.fx.at < self.fx_step() {
            return false;
        }
        let dt = (now - self.fx.at).as_secs_f32().min(0.1);
        self.fx.at = now;
        self.fx.beat.hear(if self.song.playing { nova_sys::audio::peak().unwrap_or(0.0) } else { 0.0 }, dt);
        let to = if self.song.playing || self.fx.age < 1.2 { 1.0 } else { 0.0 };
        self.fx.rate += (to - self.fx.rate) * (1.0 - (-dt / 0.35).exp());
        self.fx.t = (self.fx.t + dt * self.fx.rate) % 36000.0;
        self.fx.age += dt;
        self.stage(now)
    }
}
