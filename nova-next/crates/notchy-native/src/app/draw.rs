// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! One picture of the island: what changed, how it is drawn and shown.
use super::*;

impl App {
    /// Draws what is due.
    pub(super) fn step(&mut self, now: Instant) -> Result<Due> {
        let hops = self.hop_on(now);
        if self.covered || self.away {
            if std::mem::take(&mut self.shown) {
                self.set_touch(false);
                self.set_active(now, false);
                (self.hover, self.pinned, self.out_at) = (false, false, None);
                // nothing is kept for its moves while a game runs
                self.glide_stops();
                self.glide = None;
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                }
            }
            return Ok(Due::Later);
        }
        self.take_timer(now);
        self.facts.toast.level = self.m.level.get(now);
        self.facts.dot = self.m.news.get(now);
        let shaken = self.shaken.map_or(0.0, |t| shake((now - t).as_secs_f32()));
        if self.shaken.is_some_and(|t| (now - t).as_secs_f32() >= SHAKE) {
            (self.shaken, self.dirty) = (None, true);
        }
        if self.party.is_some_and(|t| (now - t).as_secs_f32() >= if self.mode == Mode::Peek { CHEER } else if self.mode == Mode::Toast && self.facts.toast.clear() { COMES } else { RINGS }) {
            self.party = None;
        }
        let tool = self.bar_step(now) | self.slip_on(now);
        self.tall_step();
        if self.glides {
            return self.glide(now);
        }
        // over a browser and on a side there is only the whole picture: no part of it is put back alone
        let bar_up = (self.facts.bar.is_some() || self.facts.tall.is_some()) && self.mode == Mode::Open;
        let travels = tool || hops || self.m.moving(now) || self.fade > 0 || self.shaken.is_some();
        let pulls = self.pull_step(now);
        // Boost at work goes over a still picture, as the bars do; a moving theme or the upright panel is drawn whole
        let over = pulls && !bar_up && self.over_fx.is_none() && self.scene.fx.is_none();
        let moving = travels || self.party.is_some() || pulls && !over;
        // an alert that stands still, with only its rings or its icon on their way: sixty pictures a second show it
        if !travels && moving && self.shown && !self.dirty && self.mode != Mode::Peek && now - self.drawn_at < PARTY_EVERY {
            if self.party.is_some() {
                self.look = self.look.min(self.drawn_at + PARTY_EVERY);
            }
            return Ok(Due::Later);
        }
        // Landing is a frame of its own: the last one drawn on the move was still on its way, far from
        // the end after a stall, and would stay on the screen.
        let landed = std::mem::replace(&mut self.moved, moving) && !moving;
        // the closed island and the open one have scales of their own; one that grows is drawn at the end's
        let rest = self.open_zoom();
        let big = self.m.grow.to > 0.0 || self.m.grow.moving(now);
        let k = self.place.k * if self.mode != Mode::Open { 1.0 } else if big { grown(rest) } else { rest };
        if k != self.s.k {
            self.s.set_k(k);
            self.dirty = true;
        }
        // where in the window it is drawn
        let (x, y) = self.spot().anchor();
        let (x, y) = (x * self.place.k / k, y * self.place.k / k);
        let at = spot_in_window(&self.s, &self.frame(now, None), x, y, self.place.k / k);
        if self.s.at.replace(at) != at {
            self.dirty = true;
        }
        // the bar and its times move on their own
        self.facts.pos = match self.seek {
            Some(v) => v * self.song.dur,
            None => self.song.now(self.song_at),
        };
        let bar = if self.facts.bar.is_some() && self.mode == Mode::Open && self.facts.tab == 0 { (0, 0) } else if self.mode == Mode::Open && self.facts.tab == 0 && self.song.dur > 0.0 { (self.facts.pos as u32, (self.facts.pos / self.song.dur * 244.0 * self.s.k).round() as i32) } else if self.timer.active() && (self.mode == Mode::Compact || (self.mode == Mode::Open && self.facts.tab == 2)) {
            // its seconds, and its ring by half pixels
            let v = &self.facts.timer;
            (v.left.ceil() as u32, if self.mode == Mode::Open { (v.part * 707.0 * self.s.k) as i32 } else { 0 })
        } else if let Some(v) = self.facts.ai_shown().filter(|_| self.mode == Mode::Compact) {
            (v.secs, 0)
        } else if self.mode == Mode::Open && self.facts.tab == 4 {
            self.facts.sys.bars = self.m.loads.map(|a| a.get(now));
            if self.gliding(now) && now - self.drawn_at < BARS_EVERY {
                self.drawn_bar
            } else {
                let [a, b, c, d] = self.facts.sys.bars.map(|v| (v * 207.0 * self.s.k) as u32);
                (a << 16 | b, (c << 16 | d) as i32)
            }
        } else { (0, 0) };
        let wave = match self.mode {
            Mode::Card => !self.facts.paused,
            Mode::Peek => self.song.playing && !self.goal_shown(),
            Mode::Compact => !self.is_line() && (!self.facts.timer.notch || self.facts.timer.wave) && !self.facts.taken(),
            Mode::Open => self.song.playing && self.facts.tab == 0 && !bar_up,
            _ => false,
        };
        let meters = self.mode == Mode::Open && self.facts.tab == 4 && !bar_up;
        // where only a button's light landed, its own place is enough
        let light = landed && !pulls && self.lit_only && (self.under.is_some() || !(wave || meters));
        self.dirty |= landed && !light;
        // a moving theme goes on under all of it
        let live = self.fx_runs();
        if self.fx_first.as_ref().is_some_and(|f| f.is_finished()) && self.mode >= Mode::Peek {
            self.dirty = true;
        }
        if moving || light || self.dirty || !self.shown {
            self.lifting = None;
        } else if self.lifting.is_some() {
            if now - self.drawn_at >= WAVE_STEP {
                self.lift(now)?;
            }
            return Ok(Due::Wave);
        } else if self.over_fx.is_some() && bar != self.drawn_bar && !meters {
            self.relift(now)?;
            self.drawn_bar = bar;
            return Ok(if wave || live { Due::Wave } else { Due::Later });
        }
        if meters && pulls && !moving && self.shown && !self.dirty && now - self.drawn_at < PARTY_EVERY {
            return Ok(Due::Later);
        }
        if meters && !moving && !light && self.shown && !self.dirty && (bar != self.drawn_bar || pulls) && self.under.is_some() {
            self.draw_wave(now);
            if pulls {
                self.film(now, now.elapsed().as_secs_f32() * 1000.0, false)?;
            }
            self.drawn_bar = bar;
            return Ok(Due::Later);
        }
        if !moving && !light && self.shown && !self.dirty && bar == self.drawn_bar {
            if (wave || live) && now - self.drawn_at >= self.wave_step() {
                self.draw_wave(now);
            }
            // the bars moved less than a pixel: look again after the same wait, not at once
            if self.gliding(now) && now - self.drawn_at >= BARS_EVERY {
                self.drawn_at = now;
            }
            return Ok(if wave || live { Due::Wave } else { Due::Later });
        }
        if self.fade > 0 {
            let last = self.fade == 1;
            let mut glass = self.scene.take_glass();
            for (a, b) in glass.iter_mut().flatten().zip(&self.next_glass) {
                *a = if last { *b } else { ((*a as u16 + *b as u16 + 1) / 2) as u8 };
            }
            self.fade -= 1;
            if last {
                self.next_glass = Vec::new();
            }
            self.scene.set_glass(glass);
        }
        if self.mode == Mode::Open {
            // the light box follows the open tab while it widens
            let looks = self.m.looks(now);
            let to = Places::new(&self.kit, Rect::new(0.0, 0.0, OPEN.0, OPEN.1), &self.facts, &looks).thumb(self.facts.tab);
            self.m.thumb[0].go(now, to.0, 0.42, 0.0, SPRING);
            self.m.thumb[1].go(now, to.1, 0.42, 0.0, SPRING);
        }
        if let Some(g) = &mut self.glide {
            // its words are others now, and the pieces' when all is drawn again
            g.fresh[1] = false;
            g.wings = g.wings.map(|w| w && !self.dirty);
        }
        let fr = Frame { cx: WIN_W / 2.0 + shaken + self.m.pull.get(now), left: if moving || !wave { self.time_left() } else { None }, ..self.frame(now, if moving || bar_up { Some(self.clock(now)) } else { None }) };
        self.s.zoom.set((self.shift.2, fr.rect().center()));
        let t = Touch { hover: self.m.hover.map(|a| a.get(now)), press: self.m.press.map(|a| a.get(now)) };
        // a second of the timer in a still picture: only its own box, in the picture and on the screen
        let still = !bar_up && !moving && !light && self.over_fx.is_none() && self.shown && !self.dirty && !wave && !meters && (self.timer.active() || (self.mode == Mode::Compact && self.facts.ai_shown().is_some())) && self.facts.rec.is_none() && self.facts.face != Face::Ring;
        // a button that lights up: only its own place, the rest of the picture stays
        let button = (!bar_up && (moving || light) && self.mode == Mode::Open && self.shown && !self.dirty && bar == self.drawn_bar && self.fade == 0 && self.shaken.is_none() && self.party.is_none() && !pulls && !self.m.travels(now) && self.over_fx.is_none() && self.scene.fx.is_none()).then(|| {
            let p = Places::new(&self.kit, fr.room(), &self.facts, &fr.tabs);
            let b = self.m.lit(now).chain(self.lit_last.iter().copied()).map(|i| p.area(i)).reduce(|a, b| a.with(b))?;
            // what moves on its own over the picture is not in it: a box across that is the whole picture's
            let apart = self.under.as_ref().is_none_or(|(rc, _)| {
                let (l, t, r, b) = on_screen(b, at, self.s.k);
                r <= rc.left || l >= rc.right || b <= rc.top || t >= rc.bottom
            });
            apart.then_some(b)
        }).flatten();
        (self.lit_last, self.lit_only) = (self.m.lit(now).collect(), button.is_some());
        let fr = if button.is_some() { Frame { wave: None, ..fr } } else { fr };
        let only = button.or_else(|| still.then(|| self.scene.timer_box(&fr, &self.facts)));
        let clock = self.say_volume();
        // (while the island grows its effect stands still: nothing more to draw then)
        if self.mode >= Mode::Peek || moving {
            if fr.open == Layer::IN && fr.w >= 0.97 * OPEN.0 && fr.h >= 0.97 * OPEN.1 {
                self.fx_goes(now);
            }
            if self.mode >= Mode::Peek {
                self.stage(now);
            }
        }
        if self.facts.face != Face::Sound && self.mode == Mode::Compact && self.facts.played == Played::Full {
            self.facts.beat = self.hear_closed();
        }
        self.over_fx = None;
        let drawn = self.scene.draw_in(&self.kit, &self.s, &fr, &self.facts, &t, only);
        if !moving && only.is_none() && self.mode == Mode::Open && self.scene.over_box(&self.s, &fr).is_some() {
            self.lifting = Some(Lifting::White);
        }
        if let Some(c) = clock {
            (self.facts.time, self.facts.temp) = c;
        }
        drawn?;
        if let Some(b) = only {
            let (left, top, right, bottom) = on_screen(b, at, self.s.k);
            self.put(Some(RECT { left: left.max(0), top: top.max(0), right: right.min(self.s.w), bottom: bottom.min(self.s.h) }));
            if button.is_some() {
                if wave && self.under.is_some() && now - self.drawn_at >= self.wave_step() {
                    self.draw_wave(now);
                }
                self.film(now, now.elapsed().as_secs_f32() * 1000.0, true)?;
                return Ok(Due::Now);
            }
            (self.drawn_bar, self.drawn_at) = (bar, now);
            self.film(now, 0.0, false)?;
            return Ok(Due::Later);
        }
        self.under = None;
        if !moving {
            self.scene.settle(!self.clear() && self.inside.is_none());
            // one that is only covered, by an alert or the island opened over it, comes back with its words
            if self.card.is_none() {
                self.scene.set_card(None);
            }
            self.kit.trim();
            if wave || meters {
                let r = if meters { self.scene.bars_box(&self.s, &fr, &self.facts.sys) } else if self.mode == Mode::Card { self.scene.time_bar(&self.s, &fr, None) } else { self.scene.wave(&self.kit, &self.s, &fr, &self.facts, None) };
                let k = self.s.k;
                let (left, top) = ((at.0 + (r.x * k) as i32 - 1).clamp(0, self.s.w - 1), (at.1 + (r.y * k) as i32 - 1).clamp(0, self.s.h - 1));
                // never past the picture's edge
                let rc = RECT { left, top, right: (at.0 + ((r.x + r.w) * k) as i32 + 2).clamp(left + 1, self.s.w), bottom: (at.1 + ((r.y + r.h) * k) as i32 + 2).clamp(top + 1, self.s.h) };
                self.under = Some((rc, self.rows(rc).flat_map(|r| self.s.pixels()[r].to_vec()).collect()));
                self.tick(now, &fr);
            }
        }
        (self.dirty, self.drawn_bar, self.drawn_at) = (false, bar, now);
        // the island and its shadow, now and in the picture before: the rest is empty in both
        // (a card's shadow goes further than the island's: what it leaves unpainted stays on the screen)
        let (r, k, m) = (fr.rect(), self.s.k, 32.0 + 80.0 * fr.carded);
        let now_at = RECT { left: (at.0 + ((r.x - m) * k) as i32).max(0), top: 0, right: (at.0 + ((r.x + r.w + m) * k) as i32).min(self.s.w), bottom: (at.1 + ((r.h + m) * k) as i32).min(self.s.h) };
        let was = std::mem::replace(&mut self.reach, now_at);
        let t_draw = now.elapsed();
        self.put(self.shown.then(|| RECT { left: was.left.min(now_at.left), top: 0, right: was.right.max(now_at.right), bottom: was.bottom.max(now_at.bottom) }));
        if !self.shown {
            self.shown = true;
            if !self.trial.hidden {
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                    let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
            }
        }
        self.film(now, t_draw.as_secs_f32() * 1000.0, moving)?;
        Ok(if moving { Due::Now } else if wave || live || self.lifting.is_some() || self.fx_first.is_some() { Due::Wave } else { Due::Later })
    }
    /// The still picture, or a box of it, over one grey in the effect's place. It stays off the screen.
    pub(super) fn draw_on(&mut self, grey: f32, now: Instant, only: Option<Rect>) -> Result<()> {
        let fr = self.frame(now, None);
        let t = Touch { hover: self.m.hover.map(|a| a.get(now)), press: self.m.press.map(|a| a.get(now)) };
        let clock = self.say_volume();
        let drawn = self.scene.draw_on(grey, &self.kit, &self.s, &fr, &self.facts, &t, only);
        if let Some(c) = clock {
            (self.facts.time, self.facts.temp) = c;
        }
        drawn
    }
    /// The next part of taking the still picture apart; after the last one only the effect is drawn.
    pub(super) fn lift(&mut self, now: Instant) -> Result<()> {
        match self.lifting.take() {
            Some(Lifting::White) => {
                let Some(at) = self.scene.over_box(&self.s, &self.frame(now, None)) else { return Ok(()) };
                self.draw_on(255.0, now, None)?;
                self.lifting = Some(Lifting::Black(at, Over::cut(&self.s, at)));
                self.drawn_at = now;
            }
            Some(Lifting::Black(at, white)) => {
                self.draw_on(0.0, now, None)?;
                self.over_fx = Some(Over::new(at, &white, Over::cut(&self.s, at)));
                self.scene.fx_bmp = None;
                self.draw_wave(now);
                self.kit.trim();
            }
            None => {}
        }
        Ok(())
    }
    /// A second went by over a moving theme: only its box is taken apart again.
    pub(super) fn relift(&mut self, now: Instant) -> Result<()> {
        let (fr, k, at) = (self.frame(now, None), self.s.k, self.s.at.get());
        let Some((b, all)) = self.scene.ticking(&self.kit, &fr, &self.facts).zip(self.over_fx.as_ref().map(|o| o.at)) else {
            self.dirty = true;
            return Ok(());
        };
        // two pixels less than what is drawn, on each side: a clip's own edge is never taken
        let r = RECT {
            left: (at.0 + (b.x * k) as i32).max(all.left),
            top: (at.1 + (b.y * k) as i32).max(all.top),
            right: (at.0 + ((b.x + b.w) * k) as i32).min(all.right),
            bottom: (at.1 + ((b.y + b.h) * k) as i32).min(all.bottom),
        };
        let more = Some(b.inset(-2.0));
        self.draw_on(255.0, now, more)?;
        let white = Over::cut(&self.s, r);
        self.draw_on(0.0, now, more)?;
        let over = Over::cut(&self.s, r);
        if let Some(o) = &mut self.over_fx {
            o.patch(r, &white, &over);
        }
        self.draw_wave(now);
        Ok(())
    }

    /// A trial's frame: its times, and its picture where asked.
    pub(super) fn film(&mut self, now: Instant, drawn: f32, moving: bool) -> Result<()> {
        let Some(dir) = &self.trial.film else { return Ok(()) };
        if self.shift != ((0.0, 0.0), 1.0, 1.0) || self.hop.is_some() {
            let (p, ((dx, dy), alpha, big)) = (self.spot(), self.shift);
            self.sent.push(format!("hop {:.3} {:?} {dx:.1} {dy:.1} {alpha:.2} {big:.2} w {:.0}", (now - self.start).as_secs_f32(), p.pose, self.m.w.get(now)));
        }
        self.times.push(((now - self.start).as_secs_f32(), drawn, now.elapsed().as_secs_f32() * 1000.0));
        if std::env::var_os("NT_PICTURES").is_some_and(|v| moving || v == "all" || self.times.len() < 4) {
            let p = Pixels { w: self.s.w as usize, h: self.s.h as usize, px: self.s.pixels().to_vec() };
            self.kit.write_png(&format!("{dir}/{:07.0}.png", (now - self.start).as_secs_f32() * 1000.0), &p)?;
        }
        Ok(())
    }

    /// What moves on its own over a still picture: the wave, the System tab's bars, or the card's time.
    pub(super) fn tick(&self, now: Instant, fr: &Frame) {
        if self.mode == Mode::Card {
            self.scene.time_bar(&self.s, fr, self.time_left());
        } else if self.mode == Mode::Open && self.facts.tab == 4 {
            // (the still picture has none of it, and an error is the next whole picture's to tell)
            let _ = self.scene.bars(&self.kit, &self.s, fr, &self.facts.sys, self.m.hover[Target::Boost.index()].get(now));
        } else {
            self.scene.wave(&self.kit, &self.s, fr, &self.facts, Some(self.clock(now)));
        }
    }

    /// The card's time as the page shows it: a quarter of a second behind (its bar's transition).
    pub(super) fn time_left(&self) -> Option<f32> {
        Some(self.card.map_or(0.0, |(left, whole)| ((left + 0.25) / whole).clamp(0.0, 1.0)))
    }

    /// The wave's own clock (an hour at most: finer steps than a day's seconds have).
    pub(super) fn clock(&self, now: Instant) -> f32 {
        ((now - self.start).as_secs_f64() % 3600.0) as f32
    }

    pub(super) fn frame(&self, now: Instant, wave: Option<f32>) -> Frame {
        let m = &self.m;
        let (by, k, size) = (self.swollen(now), self.place.k / self.s.k, self.open_size());
        Frame {
            pose: self.spot().pose,
            cx: WIN_W / 2.0,
            w: near(m.w.get(now) * by * k, size.0),
            h: near(m.h.get(now) * by * k, size.1),
            r: near(m.r.get(now).max(0.0) * by * k, size.2),
            outer: near(k, 1.0),
            inner: near(self.open_zoom() * by * k, 1.0),
            whole: self.three && !self.bar_on(),
            is_line: self.is_line(),
            shadow: m.shadow.get(now),
            tint: m.tint.get(now),
            look: self.look_of(self.mode),
            carded: m.carded.get(now),
            glow: m.glow.get(now),
            info: m.info.get(now),
            compact: m.compact.get(now),
            toast: m.toast.get(now),
            card: m.card.get(now),
            open: m.open.get(now),
            peek: m.peek.get(now),
            tabs: m.looks(now),
            thumb: (m.thumb[0].get(now), m.thumb[1].get(now)),
            view: m.view.get(now),
            left: None,
            art: m.art.get(now),
            art_glow: m.art_glow.get(now),
            wave,
            gear: m.gear.get(now),
            solid: self.recording,
            dots: match self.mode {
                _ if self.is_line() => Dots::None,
                Mode::Toast => Dots::Toast,
                Mode::Open | Mode::Card | Mode::Peek => Dots::Open,
                _ => Dots::Closed,
            },
            dot: m.dot.get(now),
            party: self.party.map(|t| (now - t).as_secs_f32()),
            mark: self.facts.marks() > 0 && self.mode < Mode::Toast && !self.is_line() && !self.m.side,
        }
    }

    pub(super) fn look_of(&self, mode: Mode) -> Look {
        match mode {
            Mode::Open | Mode::Peek => Look::Open,
            Mode::Toast if self.facts.toast.clear() => Look::Note,
            Mode::Toast if self.facts.toast.lost() => Look::Lost,
            Mode::Card => Look::Card,
            Mode::Toast if self.facts.toast.note == Note::Prayer => Look::Alert,
            _ => Look::Closed,
        }
    }

    pub(super) fn rows(&self, r: RECT) -> impl Iterator<Item = std::ops::Range<usize>> {
        let w = self.s.w;
        (r.top.max(0)..r.bottom).map(move |y| ((y * w + r.left) * 4) as usize..((y * w + r.right) * 4) as usize)
    }

    /// Only the wave moves: its little box is put back and drawn again.
    /// The sound line moves half as often as the wave: it is wider.
    pub(super) fn wave_step(&self) -> Duration {
        if self.lifting.is_some() || self.fx_first.is_some() {
            return WAVE_STEP;
        }
        if self.over_fx.is_some() {
            return self.fx_step();
        }
        if self.mode == Mode::Compact && self.facts.played == Played::Full && self.facts.face.has_room() && !self.m.side && !self.facts.timer.notch {
            return WAVE_STEP * 2;
        }
        if self.facts.face == Face::Sound && self.mode == Mode::Compact && !self.facts.timer.notch { WAVE_STEP * 2 } else { WAVE_STEP }
    }

    /// How loud the song is on the closed notch: up at once, down softly.
    pub(super) fn hear_closed(&mut self) -> f32 {
        let dt = self.fx.at.elapsed().as_secs_f32().min(0.1);
        self.fx.at = Instant::now();
        self.fx.beat.hear(nova_sys::audio::peak().unwrap_or(0.0), dt);
        (0.75 * self.fx.beat.loud + 0.45 * self.fx.beat.hit).min(1.0)
    }

    pub(super) fn draw_wave(&mut self, now: Instant) {
        if self.over_fx.is_some() {
            self.fx_goes(now);
            if let Some((over, fx)) = self.over_fx.as_ref().zip(self.scene.fx.as_ref()) {
                over.lay(&self.s, fx);
            }
            if (self.facts.tab == 0 && self.song.playing) || self.facts.tab == 4 {
                self.tick(now, &self.frame(now, None));
            }
            self.put(self.over_fx.as_ref().map(|o| o.at));
            self.drawn_at = now;
            return;
        }
        if self.mode == Mode::Compact && self.facts.played == Played::Full && self.facts.face.has_room() && !self.m.side && !self.facts.timer.notch {
            self.facts.beat = self.hear_closed();
        }
        if self.facts.face == Face::Sound && self.mode == Mode::Compact && !self.facts.timer.notch {
            self.facts.beat = nova_sys::audio::peak().unwrap_or(0.0);
        }
        let Some((rc, px)) = &self.under else {
            self.dirty = true;
            return;
        };
        let line = ((rc.right - rc.left) * 4) as usize;
        for (to, from) in self.rows(*rc).zip(px.chunks_exact(line)) {
            self.s.pixels_mut()[to].copy_from_slice(from);
        }
        self.tick(now, &self.frame(now, None));
        self.put(Some(*rc));
        self.drawn_at = now;
    }

    /// The picture to the screen, or the part of it that changed.
    pub(super) fn put(&self, part: Option<RECT>) {
        let size = SIZE { cx: self.s.w, cy: self.s.h };
        let ((dx, dy), alpha, _) = self.shift;
        let px = |v: f32| (v * self.place.k).round() as i32;
        let (at, zero) = (POINT { x: self.spot().x() + px(dx), y: self.spot().y() + px(dy) }, POINT::default());
        // (while Windows moves its pictures it is only there for the mouse)
        let alpha = if self.glide.as_ref().is_some_and(|g| g.on) { 1 } else { (alpha * self.bar.alpha as f32).round() as u8 };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
        let part = part.as_ref().map_or(std::ptr::null(), |r| r as *const RECT);
        let info = UPDATELAYEREDWINDOWINFO { cbSize: std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32, pptDst: &at, psize: &size, hdcSrc: self.s.dc, pptSrc: &zero, pblend: &blend, dwFlags: ULW_ALPHA, prcDirty: part, ..Default::default() };
        unsafe {
            let _ = UpdateLayeredWindowIndirect(self.hwnd, &info);
        }
    }

    /// A trial's frame times: when, and how long each took to draw.
    pub(super) fn report(&self) -> Result<()> {
        if let Some(dir) = &self.trial.film {
            let text: String = self.times.iter().map(|(at, draw, all)| format!("{at:.3} {draw:.1} {all:.1}\n")).collect();
            std::fs::write(format!("{dir}/frames.txt"), text)?;
            std::fs::write(format!("{dir}/commands.txt"), self.sent.join("\n"))?;
        }
        Ok(())
    }
}
