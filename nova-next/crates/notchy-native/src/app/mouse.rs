// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! The mouse: where it is, what it is over, and when it opens or closes the island.
use super::*;

impl App {
    /// The cursor in CSS px inside the window.
    pub(super) fn cursor(&self) -> (f32, f32) {
        let mut p = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut p);
        }
        let (p, own) = (self.mouse.unwrap_or(p), self.spot());
        self.inward(p.x - own.x(), p.y - own.y())
    }
    /// A device pixel of the window in the island's own px, as its words are placed.
    pub(super) fn inward(&self, x: i32, y: i32) -> (f32, f32) {
        let now = Instant::now();
        let (at, unit) = (self.s.at.get(), self.unit(now));
        // moved by Windows, it isn't where this window's own picture is
        if let Some((left, top)) = self.glide_at(now) {
            return ((x as f32 - left) / unit + self.island(now).x, (y as f32 - top) / unit);
        }
        ((x as f32 - at.0 as f32 - WIN_W / 2.0 * self.s.k) / unit + WIN_W / 2.0, (y - at.1) as f32 / unit)
    }

    /// core.rs poll_cursor and update_line
    pub(super) fn poll(&mut self, now: Instant) {
        if self.press.is_some() {
            // let go of where this window didn't hear it
            if unsafe { GetCapture() } == self.hwnd {
                return;
            }
            self.drop(now);
        }
        self.update_line(now);
        if !self.shown {
            return;
        }
        let (x, y) = self.cursor();
        // another window took the keyboard
        let front = unsafe { GetForegroundWindow() };
        if self.facts.lists.typing && !self.trial.hidden && front != self.hwnd && self.month.as_ref().is_none_or(|m| m.0 != front) {
            self.type_here(now, false);
            self.month = None;
        }
        self.aside = self.facts.kept && !self.trial.hidden && unsafe { FindWindowW(settings::CLASS, None) }.is_ok_and(|h| h == front);
        // out of a browser's way it waits as the line does, but a press on it is meant for it
        let (docked, slow) = (self.home.is_some(), self.is_line() || self.home.is_some());
        let line = self.is_line() && !docked;
        let moved = self.pace.see(now, (x, y), if slow { STILL } else { CALM });
        let r = self.with_card(self.with_wings(self.island(now)));
        let (fx, fy) = ((r.x - x).max(x - r.x - r.w).max(0.0), (r.y - y).max(y - r.y - r.h).max(0.0));
        self.far = fx.hypot(fy) > 400.0;
        // a mouse on its way here is seen at the display's own pace; one that rests costs nothing more
        if moved && !self.active && fx.hypot(fy) < 120.0 {
            self.look = now + Duration::from_millis(16);
        }
        // the eyes look to the side the mouse is on: a new picture only when that changes
        if self.facts.face == Face::Eyes && self.mode == Mode::Idle {
            let gaze = ((x - r.x - r.w / 2.0) / 150.0).clamp(-1.0, 1.0).round() as i8;
            self.dirty |= gaze != std::mem::replace(&mut self.facts.gaze, gaze);
        }
        // an alert or a card is there to be clicked: it takes the mouse at once
        let clickable = self.mode == Mode::Card || (self.mode == Mode::Toast && self.facts.toast.stays);
        let pad = if self.active { 8.0 } else if self.is_line() { 6.0 } else { 2.0 };
        if fx > pad || fy > pad || (self.trial.hidden && self.mouse.is_none()) {
            if !self.active && self.inside.is_some() {
                self.warm(0);
            }
            (self.inside, self.leave, self.rest) = (None, false, None);
            self.set_touch(false);
            self.set_active(now, false);
        } else if self.on_stop(x, y) {
            // it is there to be pressed: the island stays shut
            self.inside = None;
            self.set_touch(true);
        } else if !self.leave {
            let arrived = self.inside.is_none();
            let since = *self.inside.get_or_insert(now);
            // what it saw at the last visit may be gone
            if arrived {
                self.glass_at = None;
            }
            // a click (or a drag) on the tab under the line: the mouse is there for that
            if line && !self.active && pressed(arrived) {
                (self.inside, self.leave) = (None, true);
                return;
            }
            // it slipped off for a moment: the island is still open, or on its way closed
            let back = !self.active && (self.out_at.is_some() || (self.closing && self.mode <= Mode::Compact && self.m.w.get(now) > 260.0));
            let resting = !clickable && self.rest.is_some_and(|t| now < t);
            let click = !line && !self.touch && unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } as u16 & 0x8000 != 0;
            self.set_touch(!line);
            let opens = self.pace.opens(since, slow);
            if let Some(t) = opens.filter(|t| !self.active && *t > now) {
                // the last stretch of the wait: the line by a browser's tabs waits longer than the notch
                if t - now <= HOVER_INTENT {
                    self.warm((t - now).as_millis() as u64 + MOVE_MS);
                }
                self.look = self.look.min(t);
            }
            if let Some(t) = self.rest.filter(|t| !self.active && *t > now) {
                self.look = self.look.min(t);
            }
            if !self.active && (back || (!resting && (clickable || click || opens.is_some_and(|t| now >= t)))) {
                self.set_active(now, true);
            }
        }
        // it answers the mouse at once (not while recording: its Stop button would move away)
        self.m.touched = self.touch && self.inside.is_some() && !self.active && self.facts.rec.is_none();
        let over = if self.active && self.mode >= Mode::Card { self.hit(x, y) } else { None };
        self.set_over(now, over);
        // shortcut: a moving theme's effect is made for one size, so the middle piece doesn't grow under it; make the effect at both sizes for that
        let on = self.wings.is_some() && self.active && !theme::moving() && self.mode == Mode::Open && self.island(now).has(x, y);
        self.m.grow.go(now, on as u8 as f32, if self.mode == Mode::Open { 0.32 } else { 0.28 }, 0.0, QUART);
        self.wing_poll(now);
        if self.inside.is_some() || self.mode == Mode::Open {
            self.hatch();
        }
        if self.inside.is_some() && self.mode <= Mode::Compact {
            self.glide_ready(now, self.mode);
        } else {
            self.glide_rests();
        }
        // the glass is taken as the cursor arrives, so it is ready when the island opens
        // (closed, only another theme lets it through: less often)
        let seen = self.clear() || self.inside.is_some();
        if (seen || (theme::now().is_some() && !theme::black_closed() && !self.is_line())) && !self.solid() && !self.glass_asked && self.glass_at.is_none_or(|t| now - t >= if seen { GLASS_EVERY } else { 3 * GLASS_EVERY }) {
            self.ask_glass(now);
        }
        // a moving theme's first picture is ready too
        if seen && self.scene.fx.is_none() {
            self.stage(now);
        }
    }

    /// On battery the processor has slowed down by the time the island is to open or close, and its
    /// frames took 30 to 60 ms instead of 4. One core kept busy for the way brings it back to speed.
    /// 0 lets it rest at once.
    pub(super) fn warm(&self, ms: u64) {
        // kept open, it goes nowhere as the mouse comes and leaves
        if ms > 0 && self.mode == Mode::Open && self.kept_open() {
            return;
        }
        static UNTIL: AtomicU64 = AtomicU64::new(0);
        let now = unsafe { GetTickCount64() };
        let to = if ms == 0 { 0 } else { now + ms };
        let was = UNTIL.swap(to, Relaxed);
        if was > now || to == 0 || !self.facts.sys.bat.is_some_and(|b| !b.1) {
            return;
        }
        // at normal priority: below it Windows keeps the core slow, as for work that can wait
        std::thread::spawn(|| {
            while unsafe { GetTickCount64() } < UNTIL.load(Relaxed) {
                std::hint::spin_loop();
            }
        });
    }

    pub(super) fn hit(&self, x: f32, y: f32) -> Option<Target> {
        let r = Rect::new((WIN_W - OPEN.0) / 2.0, 0.0, OPEN.0, OPEN.1);
        match self.mode {
            Mode::Card => Scene::card_hit(x, y),
            Mode::Open if self.facts.bar.is_some() => self.bar_hit(x, y),
            Mode::Open if self.facts.tall.is_some() => crate::scene::tall::hit(&self.kit, &self.facts, x, y),
            Mode::Open => Places::new(&self.kit, r, &self.facts, &tab_looks(self.facts.tab)).hit(&self.kit, &self.facts, x, y),
            _ => None,
        }
    }

    pub(super) fn set_active(&mut self, now: Instant, on: bool) {
        if on == self.active {
            return;
        }
        self.active = on;
        self.warm(if on { MOVE_MS } else { HOVER_OUT.as_millis() as u64 + MOVE_MS });
        self.take_mouse();
        if on {
            (self.hover, self.out_at) = (true, None);
        } else {
            self.out_at = Some(now);
            // it closes in a moment: nothing is left to draw then
            if self.mode == Mode::Open {
                self.glide_ready(now, self.mode);
            }
            self.slide = None;
            (self.seek, self.down) = (None, None);
        }
    }

    pub(super) fn set_touch(&mut self, on: bool) {
        if std::mem::replace(&mut self.touch, on) != on {
            self.take_mouse();
        }
    }
    /// The mouse to the island, or through it to what is behind.
    pub(super) fn take_mouse(&self) {
        unsafe {
            let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            let t = WS_EX_TRANSPARENT.0 as isize;
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, if self.active || self.touch { ex & !t } else { ex | t });
        }
    }

    pub(super) fn set_over(&mut self, now: Instant, over: Option<Target>) {
        // the bar stays grown while it is dragged
        let over = if self.seek.is_some() { Some(Target::Seek) } else { self.slide.or(over) };
        if over == self.over {
            return;
        }
        self.over = over;
        let on = over.map(Target::index);
        for (i, a) in self.m.hover.iter_mut().enumerate() {
            // lit at once, let go softly
            a.go(now, (on == Some(i)) as u8 as f32, if on == Some(i) { 0.08 } else { 0.15 }, 0.0, if i == Target::Seek.index() || i == Target::Volume.index() || i == Target::Bright.index() || (Target::App(0).index()..Target::Device(0).index()).contains(&i) { OUT } else { EASE });
        }
        self.m.gear.go(now, (over == Some(Target::Settings)) as u8 as f32, 0.5, 0.0, SPRING);
    }
}
